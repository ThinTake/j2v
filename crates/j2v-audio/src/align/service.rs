//! Alignment orchestration: auto-detect gate, sidecar cache, HTTP aligner,
//! and narrator `offset`/`playbackRate` handling.
//!
//! Two entry points with identical output semantics:
//!
//! - [`ensure_word_timings`] — full path for `render` and commands where network is allowed.
//! - [`inject_cached_words`] — offline path for cached sidecar lookups.
//!
//! Words are stored on each narrator node in **narrator-local seconds**
//! (offset/rate already applied), so the timeline resolver and frame baker
//! consume them without any audio-domain knowledge.

use std::path::{Path, PathBuf};

use j2v_timeline::{estimate_narrator_duration, parse_time_value, project_uses_word_refs};
use j2v_types::{AlignMode, Node, Project, WordTiming};

use super::http::{merge_with_transcript, HttpAligner};
use super::sidecar::{self, WordsSidecar};
use super::AlignError;
use crate::tts::cache::resolve_tts_cache_dir_for_project;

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
        .unwrap_or(120);

    let model_id = cfg
        .as_ref()
        .and_then(|c| c.model_id.clone())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "aligner-default".to_string());

    let local_requested = provider_str == "local";
    let use_http = match provider_str.as_str() {
        "http" => true,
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
    pub cache_hits: usize,
    pub warnings: Vec<String>,
    /// True when full alignment (not `estimate`/`none`) inspected all narrators.
    pub sidecars_verified: bool,
    /// Sidecar files read or written during this run (for render-time pruning).
    pub active_sidecars: Vec<PathBuf>,
}

/// Full pipeline for word alignment (network allowed when cache is missing).
pub fn ensure_word_timings(
    project: &mut Project,
    base_dir: &Path,
    overrides: &AlignOverrides,
) -> Result<AlignReport, AlignError> {
    run_pipeline(project, base_dir, overrides, true)
}

/// Offline path: sidecar cache hits only. Never touches the network.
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

    if !project_uses_word_refs(project) && eff.mode != AlignMode::Forced {
        if allow_network && eff.mode != AlignMode::Estimate && eff.mode != AlignMode::None {
            report.sidecars_verified = true;
        }
        return Ok(report);
    }
    report.used_word_refs = true;

    if eff.mode == AlignMode::None {
        return Err(AlignError::Disabled(
            "project uses word-level timing (@word:) but alignment mode is \"none\"".to_string(),
        ));
    }
    if eff.mode == AlignMode::Estimate {
        estimate_all_words(project, project.meta.fps.max(1), &mut report);
        return Ok(report);
    }
    let mut eff = eff;
    if !eff.use_http || eff.endpoint.is_none() {
        // If word alignment is required but no endpoint was explicitly configured,
        // auto-detect if the standard local J2V MMS aligner service is running on 127.0.0.1:7799.
        if allow_network {
            if let Ok(stream) = std::net::TcpStream::connect_timeout(
                &std::net::SocketAddr::from(([127, 0, 0, 1], 7799)),
                std::time::Duration::from_millis(50),
            ) {
                drop(stream);
                eff.use_http = true;
                eff.endpoint = Some("http://127.0.0.1:7799/align".to_string());
            }
        }
    }
    if !eff.use_http || eff.endpoint.is_none() {
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: "word-level alignment is required but aligner service is not enabled (set tts.align.endpoint or J2V_ALIGN_ENDPOINT; for offline pre-flight validation use tts.align.mode \"estimate\" or --align-mode estimate)".to_string(),
        });
    }
    if eff.local_requested {
        return Err(AlignError::Provider {
            provider: "local".to_string(),
            reason: "tts.align.provider \"local\" (ONNX) is not implemented yet; configure an HTTP aligner endpoint".to_string(),
        });
    }

    let fps = project.meta.fps.max(1);
    let cache_dir = resolve_tts_cache_dir_for_project(
        project,
        base_dir,
        overrides.config_path.as_deref(),
    );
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

    let mut all_narrators_verified = true;
    for ptr in nodes {
        // SAFETY: disjoint narrator subtrees; collected once, no reallocation
        // of `project` while iterating.
        let node = unsafe { &mut *ptr };
        if !align_one_narrator(
            node,
            fps,
            base_dir,
            &cache_dir,
            &eff,
            http.as_ref(),
            allow_network,
            &mut report,
        )? {
            all_narrators_verified = false;
        }
    }
    if allow_network
        && eff.mode != AlignMode::Estimate
        && eff.mode != AlignMode::None
        && all_narrators_verified
    {
        report.sidecars_verified = true;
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

/// Fills `words` for every narrator that has none yet by distributing the
/// narrator's effective duration across transcript tokens (weighted by token
/// length plus punctuation pauses). Used by [`AlignMode::Estimate`] so `@word:`
/// refs resolve deterministically with no TTS audio, aligner service, or cache.
fn estimate_all_words(project: &mut Project, fps: u32, report: &mut AlignReport) {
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
        if !node.words.is_empty() {
            continue;
        }
        let raw_text = narrator_text(node);
        let text = narrator_spoken_text(node);
        if text.is_empty() {
            continue;
        }
        let pace = narrator_pace(node);
        let duration = narrator_effective_duration(node, &raw_text, pace, fps);
        let words = estimate_word_spans(&text, duration);
        if words.is_empty() {
            continue;
        }
        node.words = words;
        report.narrators_aligned += 1;
    }
    if report.narrators_aligned > 0 {
        report.warnings.push(format!(
            "alignment mode is \"estimate\": synthesized word timings for {} narrator(s) from \
             transcript length (previews only — render with the aligner for exact word sync)",
            report.narrators_aligned
        ));
    }
}

/// Distributes `duration` seconds across `text`'s whitespace tokens. Longer
/// tokens take proportionally longer; trailing punctuation adds a read pause.
fn estimate_word_spans(text: &str, duration: f64) -> Vec<WordTiming> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() || !duration.is_finite() || duration <= 0.0 {
        return Vec::new();
    }

    let weights: Vec<f64> = tokens
        .iter()
        .map(|t| {
            let chars = t.chars().filter(|c| c.is_alphanumeric()).count().max(1) as f64;
            let pause = t
                .chars()
                .next_back()
                .map(|c| match c {
                    ',' | ';' | ':' => 0.9,
                    '.' | '!' | '?' | '…' => 1.6,
                    _ => 0.0,
                })
                .unwrap_or(0.0);
            chars + pause
        })
        .collect();
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(tokens.len());
    let mut cursor = 0.0f64;
    for (token, weight) in tokens.iter().zip(weights.iter()) {
        let start = cursor;
        let end = (cursor + duration * (weight / total)).min(duration);
        out.push(WordTiming {
            text: (*token).to_string(),
            start: round3(start),
            end: round3(end.max(start)),
            score: 0.0,
            estimated: true,
        });
        cursor = end;
    }
    if let Some(last) = out.last_mut() {
        last.end = round3(duration.max(last.start));
    }
    out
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

/// Returns narrator text with inline speech audio tags (e.g. `[laugh]`)
/// stripped and literal `\[...\]` unescaped, for forced alignment, word-span
/// estimation, `@word:` anchors, and auto-generated `<captions>` subtitles.
pub fn narrator_spoken_text(node: &Node) -> String {
    j2v_types::strip_speech_tags(&narrator_text(node))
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
/// `speechDuration` attr → pace estimation. Mirrors the resolver's `resolve_end`
/// narrator branch so sidecar keys and clamping agree with resolution.
fn narrator_effective_duration(node: &Node, text: &str, pace: f64, fps: u32) -> f64 {
    if let Some(d) = node.attrs.get("_tts_duration").and_then(|v| v.as_f64()) {
        if d > 0.0 {
            return d;
        }
    }
    if let Some(d) = node.attrs.get("speechDuration") {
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

/// Cache directory shared with TTS synthesis (WAVs + `align/` sidecars live
/// side by side). Resolution matches `TtsManager` exactly: env
/// `J2V_TTS_CACHE_DIR` > merged `tts.cacheDir` (global/local/project) >
/// OS cache dir. Kept as a wrapper over the shared resolver.
pub fn tts_cache_dir(project: &Project, base_dir: &Path) -> PathBuf {
    resolve_tts_cache_dir_for_project(project, base_dir, None)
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

/// Aligns a single narrator node. Returns `Ok(false)` when it returns early
/// because `node.words` was already populated without verifying/recording its
/// sidecar path, so callers keep `sidecars_verified = false`.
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
) -> Result<bool, AlignError> {
    let raw_text = narrator_text(node);
    let text = narrator_spoken_text(node);
    if text.is_empty() {
        return Ok(true);
    }
    if !node.words.is_empty() {
        return Ok(false);
    }
    let lang = narrator_lang(node);
    let pace = narrator_pace(node);
    let duration = narrator_effective_duration(node, &raw_text, pace, fps);
    let offset = narrator_offset_secs(node, fps);
    let rate = narrator_rate(node);
    let audio = narrator_audio_bytes(node, base_dir);

    let aligner_id = eff
        .endpoint
        .as_ref()
        .map(|ep| format!("http:{}", ep))
        .unwrap_or_else(|| "aligner-default".to_string());

    let Some(bytes) = &audio else {
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: format!(
                "word-level alignment is required for narrator '{}' but narrator audio is unavailable (TTS speech synthesis previously failed; check TTS provider connection and logs. For offline pre-flight validation without TTS audio, use tts.align.mode \"estimate\" or --align-mode estimate)",
                node.id.as_deref().unwrap_or("narrator")
            ),
        });
    };

    let key = sidecar::key_for_audio(&aligner_id, &lang, &text, bytes);
    let path = sidecar::sidecar_path(cache_dir, &key);

    // 1. Sidecar hit.
    if let Some(sc) = sidecar::read_sidecar(&path, &text) {
        if !sc.words.is_empty() {
            node.words = apply_narrator_transform(&sc.words, offset, rate, duration, &text);
            report.cache_hits += 1;
            report.narrators_aligned += 1;
            report.active_sidecars.push(path);
            return Ok(true);
        }
    }

    // 2. HTTP aligner (audio and network required).
    if !eff.use_http || eff.endpoint.is_none() {
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: "word-level alignment is required but aligner service is not enabled (set tts.align.endpoint or J2V_ALIGN_ENDPOINT; for offline pre-flight validation use tts.align.mode \"estimate\" or --align-mode estimate)".to_string(),
        });
    }

    if !allow_network {
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: format!(
                "word-level alignment is required for narrator '{}' but no cached alignment was found and network is disabled (for offline pre-flight validation use tts.align.mode \"estimate\" or --align-mode estimate)",
                node.id.as_deref().unwrap_or("narrator")
            ),
        });
    }

    let Some(h) = http else {
        return Err(AlignError::Provider {
            provider: "http".to_string(),
            reason: "word-level alignment is required but HTTP aligner client could not be initialized".to_string(),
        });
    };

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
            if merged.is_empty() {
                return Err(AlignError::Provider {
                    provider: "http".to_string(),
                    reason: format!(
                        "aligner returned no word alignments for narrator '{}'",
                        node.id.as_deref().unwrap_or("narrator")
                    ),
                });
            }
            let sc = WordsSidecar {
                version: sidecar::SIDECAR_VERSION,
                aligner: aligner_id,
                lang,
                text: text.clone(),
                words: merged.clone(),
            };
            if let Err(e) = sidecar::write_sidecar(&path, &sc) {
                report.warnings.push(format!(
                    "could not write word-timings sidecar {}: {}",
                    path.display(),
                    e
                ));
            } else {
                report.active_sidecars.push(path);
            }
            node.words = apply_narrator_transform(&merged, offset, rate, duration, &text);
            report.narrators_aligned += 1;
            Ok(true)
        }
        Err(e) => {
            // Service is offline or failed -> return error immediately
            Err(e)
        }
    }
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
                        mode: Some("forced".to_string()),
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
        assert_eq!(eff.mode, AlignMode::Forced);
        assert!(eff.use_http);
        assert_eq!(eff.endpoint.as_deref(), Some("http://cfg:8000/align"));

        // CLI override wins.
        let eff = resolve_effective_config(
            &project,
            &AlignOverrides {
                mode: Some("none".to_string()),
                endpoint: None,
                timeout_secs: None,
                config_path: None,
            },
        );
        assert_eq!(eff.mode, AlignMode::None);
    }

    #[test]
    fn default_config_is_auto_without_network() {
        std::env::set_var("J2V_CONFIG", "nonexistent_test_config.json");
        let project = Project::default();
        let eff = resolve_effective_config(&project, &AlignOverrides::none());
        std::env::remove_var("J2V_CONFIG");
        assert_eq!(eff.mode, AlignMode::Auto);
        assert!(!eff.use_http);
    }

    #[test]
    fn estimate_mode_is_parsed_and_resolved() {
        assert_eq!(AlignMode::parse("estimate"), AlignMode::Estimate);
        assert_eq!(AlignMode::parse("offline"), AlignMode::Estimate);
        assert_eq!(AlignMode::parse("none"), AlignMode::None);

        let project = Project {
            version: "1.0".to_string(),
            meta: j2v_types::ProjectMeta {
                tts: Some(j2v_types::TtsConfig {
                    align: Some(j2v_types::AlignConfig {
                        mode: Some("estimate".to_string()),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            },
            ..Default::default()
        };
        let eff = resolve_effective_config(&project, &AlignOverrides::none());
        assert_eq!(eff.mode, AlignMode::Estimate);
    }

    #[test]
    fn estimated_word_spans_cover_transcript_monotonically() {
        let words = estimate_word_spans("Ninety percent. In half a millisecond!", 3.0);
        assert_eq!(words.len(), 6);
        assert!(words.iter().all(|w| w.estimated));
        assert!((words[0].start - 0.0).abs() < 1e-6);
        assert!((words.last().unwrap().end - 3.0).abs() < 1e-6);
        for pair in words.windows(2) {
            assert!(
                pair[0].end <= pair[1].start + 1e-6,
                "spans must be monotonic: {:?} -> {:?}",
                pair[0],
                pair[1]
            );
        }
        // Punctuation should earn the token extra dwell time.
        let percent = &words[1];
        let in_word = &words[3];
        assert!(
            (percent.end - percent.start) > (in_word.end - in_word.start),
            "sentence-final token should hold longer: {:?} vs {:?}",
            percent,
            in_word
        );
    }

    #[test]
    fn estimated_word_spans_are_empty_for_bad_input() {
        assert!(estimate_word_spans("", 2.0).is_empty());
        assert!(estimate_word_spans("hello", 0.0).is_empty());
        assert!(estimate_word_spans("hello", f64::NAN).is_empty());
    }

    #[test]
    fn estimate_all_words_strips_speech_audio_tags() {
        let mut proj: Project = serde_json::from_value(serde_json::json!({
            "version": "1.0",
            "meta": { "title": "t", "width": 1920, "height": 1080, "fps": 30 },
            "scenes": [{
                "id": "s1",
                "duration": "4s",
                "nodes": [
                    {
                        "id": "vo",
                        "tag": "narrator",
                        "attrs": { "text": "[excited] Welcome [clears throat] to [laugh] J2V!" }
                    },
                    {
                        "id": "card",
                        "tag": "div",
                        "start": "vo@word:J2V"
                    }
                ]
            }]
        }))
        .unwrap();
        let overrides = AlignOverrides {
            mode: Some("estimate".to_string()),
            ..Default::default()
        };
        let report = ensure_word_timings(&mut proj, Path::new("."), &overrides).unwrap();
        assert_eq!(report.narrators_aligned, 1);
        let words: Vec<&str> = proj.scenes[0].nodes[0]
            .words
            .iter()
            .map(|w| w.text.as_str())
            .collect();
        assert_eq!(words, vec!["Welcome", "to", "J2V!"]);
    }

    #[test]
    fn prepopulated_node_words_sets_sidecars_verified_false() {
        let base = std::env::temp_dir().join(format!(
            "j2v_test_align_sidecars_verified_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("mkdir");
        let wav_path = base.join("vo.wav");
        let audio_bytes = b"RIFFmockwavbytes".to_vec();
        std::fs::write(&wav_path, &audio_bytes).expect("write wav");

        let cache_dir = base.join("assets").join("tts");
        let endpoint = "http://127.0.0.1:9/align";
        let aligner_id = format!("http:{}", endpoint);
        let key = sidecar::key_for_audio(&aligner_id, "en", "Hello world", &audio_bytes);
        let sc_path = sidecar::sidecar_path(&cache_dir, &key);
        sidecar::write_sidecar(
            &sc_path,
            &WordsSidecar {
                version: sidecar::SIDECAR_VERSION,
                aligner: aligner_id,
                lang: "en".to_string(),
                text: "Hello world".to_string(),
                words: vec![
                    WordTiming {
                        text: "Hello".to_string(),
                        start: 0.0,
                        end: 0.4,
                        score: 0.9,
                        estimated: false,
                    },
                    WordTiming {
                        text: "world".to_string(),
                        start: 0.4,
                        end: 0.8,
                        score: 0.9,
                        estimated: false,
                    },
                ],
            },
        )
        .expect("write sidecar");

        let mut proj: Project = serde_json::from_value(serde_json::json!({
            "version": "1.0",
            "meta": { "title": "t", "width": 1920, "height": 1080, "fps": 30 },
            "tts": { "cacheDir": cache_dir.to_string_lossy() },
            "scenes": [{
                "id": "s1",
                "duration": "3s",
                "nodes": [
                    {
                        "id": "vo",
                        "tag": "narrator",
                        "attrs": { "text": "Hello world", "src": "vo.wav" }
                    },
                    {
                        "id": "card",
                        "tag": "div",
                        "start": "vo@word:world"
                    }
                ]
            }]
        }))
        .unwrap();

        let overrides = AlignOverrides {
            mode: Some("auto".to_string()),
            endpoint: Some(endpoint.to_string()),
            timeout_secs: Some(1),
            config_path: None,
        };

        // First run reads the sidecar, records it, and marks sidecars_verified = true.
        let first = ensure_word_timings(&mut proj, &base, &overrides).expect("first align");
        assert!(first.sidecars_verified);
        assert_eq!(first.active_sidecars, vec![sc_path.clone()]);

        // Second run on the same project hits early `!node.words.is_empty()` return
        // without pushing `active_sidecars`, so `sidecars_verified` must be false.
        let second = ensure_word_timings(&mut proj, &base, &overrides).expect("second align");
        assert!(!second.sidecars_verified);
        assert!(second.active_sidecars.is_empty());

        let _ = std::fs::remove_dir_all(&base);
    }
}
