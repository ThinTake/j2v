//! Alignment orchestration: auto-detect gate, sidecar cache, HTTP aligner,
//! estimator fallback, and narrator `offset`/`playbackRate` handling.
//!
//! Two entry points with identical output semantics:
//!
//! - [`ensure_word_timings`] — full path for `render` (network allowed).
//! - [`inject_cached_words`] — offline path for `frame`/`strip`/`duration`/
//!   `inspect` (sidecar hits + estimator only, never HTTP).
//!
//! Words are stored on each narrator node in **narrator-local seconds**
//! (offset/rate already applied), so the timeline resolver and frame baker
//! consume them without any audio-domain knowledge.

use std::path::{Path, PathBuf};

use j2v_timeline::{estimate_narrator_duration, parse_time_value, project_uses_word_refs};
use j2v_types::{AlignMode, Node, Project, WordTiming};

use super::estimator::estimate_word_timings;
use super::http::{merge_with_transcript, HttpAligner};
use super::sidecar::{self, WordsSidecar};
use super::AlignError;

/// CLI/env overrides layered over the project `align` config.
/// Precedence: explicit fields > `J2V_*` env > project config > defaults.
#[derive(Debug, Clone, Default)]
pub struct AlignOverrides {
    pub mode: Option<String>,
    pub endpoint: Option<String>,
    pub timeout_secs: Option<u64>,
    pub config_path: Option<PathBuf>,
}

impl AlignOverrides {
    pub fn none() -> Self {
        Self::default()
    }

    /// Picks up `J2V_ALIGN_MODE` / `J2V_ALIGN_ENDPOINT` / `J2V_ALIGN_TIMEOUT` / `J2V_CONFIG`
    /// so offline commands honor the environment without new CLI plumbing.
    pub fn from_env() -> Self {
        Self {
            mode: std::env::var("J2V_ALIGN_MODE").ok().filter(|s| !s.trim().is_empty()),
            endpoint: std::env::var("J2V_ALIGN_ENDPOINT").ok().filter(|s| !s.trim().is_empty()),
            timeout_secs: std::env::var("J2V_ALIGN_TIMEOUT")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok()),
            config_path: std::env::var("J2V_CONFIG").ok().map(PathBuf::from),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EffectiveAlignConfig {
    pub mode: AlignMode,
    /// `true` when the configured provider can reach the network
    /// (an endpoint is available and the provider isn't `estimate`).
    pub use_http: bool,
    pub endpoint: Option<String>,
    pub api_key: Option<String>,
    pub timeout_secs: u64,
    pub model_id: String,
    /// `true` when the user asked for the (not yet implemented) local ONNX
    /// provider — falls back to the estimator with a warning for now.
    pub local_requested: bool,
}

/// Resolves mode/provider/endpoint from overrides → env → project config → file config.
pub fn resolve_effective_config(project: &Project, overrides: &AlignOverrides) -> EffectiveAlignConfig {
    let file_cfg = j2v_types::J2vConfig::load_resolved(None, overrides.config_path.as_deref());
    let mut align_cfg = file_cfg.get_align_config().cloned();

    if let Some(proj_align) = project.get_tts_config().and_then(|c| c.align.as_ref()) {
        let base_cfg = align_cfg.unwrap_or_default();
        let mut tmp_j2v = j2v_types::J2vConfig {
            align: Some(base_cfg),
            ..Default::default()
        };
        tmp_j2v.merge_align(proj_align);
        align_cfg = tmp_j2v.align;
    }

    let cfg = align_cfg;

    let mode_str = overrides
        .mode
        .clone()
        .or_else(|| std::env::var("J2V_ALIGN_MODE").ok().filter(|s| !s.trim().is_empty()))
        .or_else(|| cfg.as_ref().and_then(|c| c.mode.clone()))
        .unwrap_or_else(|| "auto".to_string());

    let provider_str = std::env::var("J2V_ALIGN_PROVIDER")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| cfg.as_ref().and_then(|c| c.provider.clone()))
        .unwrap_or_else(|| "auto".to_string())
        .trim()
        .to_ascii_lowercase();

    let endpoint = overrides
        .endpoint
        .clone()
        .or_else(|| std::env::var("J2V_ALIGN_ENDPOINT").ok().filter(|s| !s.trim().is_empty()))
        .or_else(|| cfg.as_ref().and_then(|c| c.endpoint.clone()))
        .filter(|s| !s.trim().is_empty());

    let api_key = std::env::var("J2V_ALIGN_API_KEY")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| cfg.as_ref().and_then(|c| c.api_key.clone()));

    let timeout_secs = overrides
        .timeout_secs
        .or_else(|| {
            std::env::var("J2V_ALIGN_TIMEOUT")
                .ok()
                .and_then(|s| s.trim().parse::<u64>().ok())
        })
        .or_else(|| cfg.as_ref().and_then(|c| c.timeout_secs))
        .unwrap_or(60);

    let model_id = cfg
        .as_ref()
        .and_then(|c| c.model_id.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "aligner-default".to_string());

    let local_requested = provider_str == "local";
    let use_http = match provider_str.as_str() {
        "http" => true,
        "estimate" | "estimator" => false,
        "local" => false,
        _ => endpoint.is_some(), // "auto"
    };

    EffectiveAlignConfig {
        mode: AlignMode::parse(&mode_str),
        use_http,
        endpoint,
        api_key,
        timeout_secs,
        model_id,
        local_requested,
    }
}

#[derive(Debug, Clone, Default)]
pub struct AlignReport {
    /// Whether the project uses `@word:` references at all.
    pub used_word_refs: bool,
    pub narrators_aligned: usize,
    pub narrators_estimated: usize,
    pub cache_hits: usize,
    pub warnings: Vec<String>,
}

/// Full pipeline for `render`: sidecar → HTTP aligner → estimator.
pub fn ensure_word_timings(
    project: &mut Project,
    base_dir: &Path,
    overrides: &AlignOverrides,
) -> Result<AlignReport, AlignError> {
    run_pipeline(project, base_dir, overrides, true)
}

/// Offline path: sidecar hits + estimator only. Never touches the network,
/// so `frame`/`strip`/`duration`/`inspect` stay fast and hermetic.
pub fn inject_cached_words(
    project: &mut Project,
    base_dir: &Path,
    overrides: &AlignOverrides,
) -> Result<AlignReport, AlignError> {
    run_pipeline(project, base_dir, overrides, false)
}

fn run_pipeline(
    project: &mut Project,
    base_dir: &Path,
    overrides: &AlignOverrides,
    allow_network: bool,
) -> Result<AlignReport, AlignError> {
    let eff = resolve_effective_config(project, overrides);
    let mut report = AlignReport::default();

    if !project_uses_word_refs(project) {
        return Ok(report);
    }
    report.used_word_refs = true;

    if eff.mode == AlignMode::Off {
        return Err(AlignError::Disabled(
            "project uses word-level timing (@word:) but alignment mode is \"off\"".to_string(),
        ));
    }
    if eff.mode == AlignMode::Required && allow_network && eff.use_http && eff.endpoint.is_none() {
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: "mode is \"required\" but no align endpoint is configured (set tts.align.endpoint or J2V_ALIGN_ENDPOINT)".to_string(),
        });
    }
    if eff.local_requested {
        report.warnings.push(
            "tts.align.provider \"local\" (ONNX) is not implemented yet; using the estimator until the local provider lands. Track the plan file for status.".to_string(),
        );
    }

    let fps = project.meta.fps.max(1);
    let cache_dir = tts_cache_dir(project, base_dir);
    let http = if allow_network && eff.use_http {
        eff.endpoint.clone().map(|endpoint| HttpAligner {
            endpoint,
            api_key: eff.api_key.clone(),
            timeout_secs: eff.timeout_secs,
            model_id: eff.model_id.clone(),
        })
    } else {
        None
    };

    let mut nodes: Vec<*mut Node> = Vec::new();
    for scene in project.scenes.iter_mut() {
        for node in scene.nodes.iter_mut() {
            collect_narrators(node, &mut nodes);
        }
    }
    for node in project.overlays.iter_mut() {
        collect_narrators(node, &mut nodes);
    }

    for ptr in nodes {
        // SAFETY: disjoint narrator subtrees; collected once, no reallocation
        // of `project` while iterating.
        let node = unsafe { &mut *ptr };
        align_one_narrator(
            node,
            fps,
            base_dir,
            &cache_dir,
            &eff,
            http.as_ref(),
            allow_network,
            &mut report,
        )?;
    }
    Ok(report)
}

fn collect_narrators<'a>(node: &'a mut Node, out: &mut Vec<*mut Node>) {
    if node.tag == "narrator" {
        out.push(node as *mut Node);
    }
    for child in node.children.iter_mut() {
        collect_narrators(child, out);
    }
}

pub fn narrator_text(node: &Node) -> String {
    node.attrs
        .get("text")
        .and_then(|v| v.as_str())
        .or_else(|| node.content.as_deref())
        .unwrap_or("")
        .trim()
        .to_string()
}

pub fn narrator_lang(node: &Node) -> String {
    node.attrs
        .get("lang")
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "en".to_string())
}

fn narrator_pace(node: &Node) -> f64 {
    node.attrs
        .get("pace")
        .or_else(|| node.attrs.get("speed"))
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
}

fn narrator_offset_secs(node: &Node, fps: u32) -> f64 {
    match node.attrs.get("offset") {
        None => 0.0,
        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0).max(0.0),
        Some(serde_json::Value::String(s)) => match parse_time_value(s) {
            Ok(j2v_timeline::TimeValue::Absolute { value, unit }) => {
                unit.to_seconds(value, fps).max(0.0)
            }
            Ok(j2v_timeline::TimeValue::Relative { offset, offset_unit, .. }) => {
                offset_unit.to_seconds(offset, fps).max(0.0)
            }
            Err(_) => s.parse::<f64>().unwrap_or(0.0).max(0.0),
        },
        _ => 0.0,
    }
}

fn narrator_rate(node: &Node) -> f64 {
    node.attrs
        .get("playbackRate")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(0.1, 10.0)
}

/// Narrator length in timeline seconds: exact TTS duration → explicit
/// `duration` attr → pace estimation. Mirrors the resolver's `resolve_end`
/// narrator branch so sidecar keys and clamping agree with resolution.
fn narrator_effective_duration(node: &Node, text: &str, pace: f64, fps: u32) -> f64 {
    if let Some(d) = node.attrs.get("_tts_duration").and_then(|v| v.as_f64()) {
        if d > 0.0 {
            return d;
        }
    }
    if let Some(d) = node.attrs.get("duration") {
        if let Some(n) = d.as_f64() {
            if n > 0.0 {
                return n;
            }
        } else if let Some(s) = d.as_str() {
            if let Ok(tv) = parse_time_value(s) {
                match tv {
                    j2v_timeline::TimeValue::Absolute { value, unit } => {
                        let secs = unit.to_seconds(value, fps);
                        if secs > 0.0 {
                            return secs;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    estimate_narrator_duration(text, pace).max(0.001)
}

fn narrator_audio_bytes(node: &Node, base_dir: &Path) -> Option<Vec<u8>> {
    let src = node.attrs.get("src")?.as_str()?;
    if src.trim().is_empty() {
        return None;
    }
    let path = PathBuf::from(src);
    if path.is_file() {
        return std::fs::read(&path).ok().filter(|b| !b.is_empty());
    }
    let candidate = base_dir.join(&path);
    if candidate.is_file() {
        return std::fs::read(&candidate).ok().filter(|b| !b.is_empty());
    }
    None
}

pub fn tts_cache_dir(project: &Project, base_dir: &Path) -> PathBuf {
    project
        .get_tts_config()
        .and_then(|c| c.cache_dir.as_deref())
        .map(PathBuf::from)
        .unwrap_or_else(|| base_dir.join(".j2v/cache/tts"))
}

/// Raw source-audio spans → narrator-local seconds via
/// `local = (raw − offset) / rate`, clamped to `[0, duration]`.
fn apply_narrator_transform(
    raw: &[WordTiming],
    offset: f64,
    rate: f64,
    duration: f64,
    text: &str,
) -> Vec<WordTiming> {
    // Cheap sanity: aligner word count can legitimately differ from the
    // transcript (dropped tokens), but a wildly different count signals a
    // text/audio mismatch — keep the spans, the resolver clamps anyway.
    let _ = text;
    raw.iter()
        .map(|w| {
            let start = ((w.start - offset) / rate).clamp(0.0, duration);
            let end = ((w.end - offset) / rate).clamp(0.0, duration).max(start);
            WordTiming {
                text: w.text.clone(),
                start: round3(start),
                end: round3(end),
                score: w.score,
                estimated: w.estimated,
            }
        })
        .collect()
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[allow(clippy::too_many_arguments)]
fn align_one_narrator(
    node: &mut Node,
    fps: u32,
    base_dir: &Path,
    cache_dir: &Path,
    eff: &EffectiveAlignConfig,
    http: Option<&HttpAligner>,
    allow_network: bool,
    report: &mut AlignReport,
) -> Result<(), AlignError> {
    let text = narrator_text(node);
    if text.is_empty() {
        return Ok(());
    }
    if !node.words.is_empty() {
        return Ok(());
    }
    let lang = narrator_lang(node);
    let pace = narrator_pace(node);
    let duration = narrator_effective_duration(node, &text, pace, fps);
    let offset = narrator_offset_secs(node, fps);
    let rate = narrator_rate(node);
    let audio = narrator_audio_bytes(node, base_dir);

    let aligner_id = if eff.use_http {
        eff.endpoint
            .as_ref()
            .map(|ep| format!("http:{}", ep))
            .unwrap_or_else(|| "estimator-v1".to_string())
    } else {
        "estimator-v1".to_string()
    };
    let key = match &audio {
        Some(bytes) => sidecar::key_for_audio(&aligner_id, &lang, &text, bytes),
        None => sidecar::key_for_estimate(&lang, &text, duration),
    };
    let path = sidecar::sidecar_path(cache_dir, &key);

    // 1. Sidecar hit.
    if let Some(sc) = sidecar::read_sidecar(&path, &text) {
        node.words = apply_narrator_transform(&sc.words, offset, rate, duration, &text);
        report.cache_hits += 1;
        if sc.aligner.starts_with("http:") {
            report.narrators_aligned += 1;
        } else {
            report.narrators_estimated += 1;
        }
        return Ok(());
    }

    // 2. HTTP aligner (render path only, audio required).
    let mut http_failed = false;
    if let (Some(h), Some(bytes)) = (http, &audio) {
        match h.align(bytes, &text, &lang) {
            Ok(raw) => {
                let raw_timings: Vec<WordTiming> = raw
                    .into_iter()
                    .map(|w| WordTiming {
                        text: w.text,
                        start: w.start,
                        end: w.end,
                        score: w.score,
                        estimated: false,
                    })
                    .collect();
                let merged = merge_with_transcript_raw(&raw_timings, &text, duration);
                let sc = WordsSidecar {
                    version: sidecar::SIDECAR_VERSION,
                    aligner: aligner_id.clone(),
                    lang: lang.clone(),
                    text: text.clone(),
                    words: merged.clone(),
                };
                if let Err(e) = sidecar::write_sidecar(&path, &sc) {
                    report.warnings.push(format!(
                        "could not write word-timings sidecar {}: {}",
                        path.display(),
                        e
                    ));
                }
                node.words = apply_narrator_transform(&merged, offset, rate, duration, &text);
                report.narrators_aligned += 1;
                return Ok(());
            }
            Err(e) => {
                if eff.mode == AlignMode::Required {
                    return Err(e);
                }
                http_failed = true;
                report.warnings.push(format!(
                    "aligner failed ({}); falling back to estimated word timings",
                    e
                ));
            }
        }
    } else if eff.mode == AlignMode::Required && allow_network && eff.use_http {
        // Required mode with an endpoint but no decodable audio on disk.
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: "mode is \"required\" but narrator audio is unavailable for alignment".to_string(),
        });
    }

    // 3. Deterministic estimator fallback (also the entire offline path).
    let estimated = estimate_word_timings(&text, duration);
    // Persist only when the result cannot shadow a future aligner run:
    // a failed HTTP attempt leaves no sidecar, so the next `render`
    // retries alignment instead of reusing heuristic spans.
    if !http_failed {
        let sc = WordsSidecar {
            version: sidecar::SIDECAR_VERSION,
            aligner: "estimator-v1".to_string(),
            lang: lang.clone(),
            text: text.clone(),
            words: estimated.clone(),
        };
        if let Err(e) = sidecar::write_sidecar(&path, &sc) {
            report.warnings.push(format!(
                "could not write word-timings sidecar {}: {}",
                path.display(),
                e
            ));
        }
    }
    node.words = apply_narrator_transform(&estimated, offset, rate, duration, &text);
    report.narrators_estimated += 1;
    Ok(())
}

/// Merge raw HTTP spans against the transcript. `raw` is already clamped to
/// source-audio time; transcript interpolation happens in the same space.
fn merge_with_transcript_raw(
    raw: &[WordTiming],
    text: &str,
    duration: f64,
) -> Vec<WordTiming> {
    let converted: Vec<super::http::RawWord> = raw
        .iter()
        .map(|w| super::http::RawWord {
            text: w.text.clone(),
            start: w.start,
            end: w.end,
            score: w.score,
        })
        .collect();
    merge_with_transcript(&converted, text, duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_resolution_prefers_overrides_then_env() {
        let project = Project {
            version: "1.0".to_string(),
            meta: j2v_types::ProjectMeta {
                tts: Some(j2v_types::TtsConfig {
                    align: Some(j2v_types::AlignConfig {
                        mode: Some("estimate".to_string()),
                        endpoint: Some("http://cfg:8000/align".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        // Config alone.
        let eff = resolve_effective_config(&project, &AlignOverrides::none());
        assert_eq!(eff.mode, AlignMode::Estimate);
        assert!(eff.use_http);
        assert_eq!(eff.endpoint.as_deref(), Some("http://cfg:8000/align"));

        // CLI override wins.
        let eff = resolve_effective_config(
            &project,
            &AlignOverrides {
                mode: Some("off".to_string()),
                endpoint: None,
                timeout_secs: None,
                config_path: None,
            },
        );
        assert_eq!(eff.mode, AlignMode::Off);
    }

    #[test]
    fn default_config_is_auto_without_network() {
        let project = Project::default();
        let eff = resolve_effective_config(&project, &AlignOverrides::none());
        assert_eq!(eff.mode, AlignMode::Auto);
        assert!(!eff.use_http);
    }
}
