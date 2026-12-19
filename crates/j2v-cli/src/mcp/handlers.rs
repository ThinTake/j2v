use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use image::{imageops::FilterType, ImageBuffer, ImageFormat, Rgba};
use j2v_audio::{collect_audio_segments, collect_auto_sfx_events, mix_segments_with_auto_sfx, write_stereo_f32_wav, AudioCache};
use j2v_encoder::{plan_video_encoder, VideoEncodeRequest, VideoEncoderKind};
use j2v_render::{
    compose_contact_sheet, default_strip_columns, render_frames_parallel, render_project_frame,
    FontRegistry, FramePixelFormat, HwAccelMode, ImageCache, LottieCache, MathCache,
    ParallelRenderOptions, QrMatrixCache, RenderContext, RenderResources, SharedFontRegistry,
    StripFrameItem, StripOptions, SvgCache, VideoCache, VideoDecodeOptions,
};
use j2v_timeline::resolve_project;
use j2v_types::{
    parse_image_project_json_with_base_dir, parse_project_json_with_base_dir,
    validate_project_value, ImageOutputFormat, LoweredImageJob, Project,
};
use json_patch::{patch, Patch};
use rmcp::model::{CallToolResult, ContentBlock};

use crate::mcp::types::*;
use crate::time_selector::{parse_time_selector, resolve_strip_times};


struct ThreeDCacheGuard;
impl Drop for ThreeDCacheGuard {
    fn drop(&mut self) {
        j2v_render::clear_three_d_cache();
    }
}

pub struct ResolvedProjectInput {
    pub raw_value: serde_json::Value,
    pub project: Project,
    pub base_dir: PathBuf,
    pub source_file: Option<PathBuf>,
    pub align_report: j2v_audio::AlignReport,
    pub tts_synthesis_ok: bool,
    pub config_path: Option<PathBuf>,
}

fn tool_error(message: impl Into<String>) -> CallToolResult {
    let msg = message.into();
    CallToolResult::error(vec![ContentBlock::text(
        serde_json::to_string_pretty(&serde_json::json!({ "error": msg })).unwrap(),
    )])
}

fn tool_validation_error(message: impl Into<String>, validation: &serde_json::Value) -> CallToolResult {
    let msg = message.into();
    CallToolResult::error(vec![ContentBlock::text(
        serde_json::to_string_pretty(&serde_json::json!({
            "error": msg,
            "validation": validation,
        }))
        .unwrap(),
    )])
}

fn tool_success(value: &serde_json::Value) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(
        serde_json::to_string_pretty(value).unwrap(),
    )])
}

/// Helper to obtain raw serde_json::Value and base directory
pub fn resolve_raw_value_and_dir(
    project: Option<&serde_json::Value>,
    project_path: Option<&str>,
) -> Result<(serde_json::Value, PathBuf, Option<PathBuf>), String> {
    if let Some(path_str) = project_path {
        let path = PathBuf::from(path_str);
        if !path.exists() {
            return Err(format!("Project file not found: {:?}", path));
        }
        let raw = fs::read_to_string(&path)
            .map_err(|e| format!("Failed to read project file {:?}: {}", path, e))?;
        let val: serde_json::Value = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid JSON in project file {:?}: {}", path, e))?;
        let base_dir = j2v_types::project_base_dir(&path).to_path_buf();
        return Ok((val, base_dir, Some(path)));
    }

    if let Some(val) = project {
        let base_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        if let Some(s) = val.as_str() {
            let parsed: serde_json::Value = serde_json::from_str(s)
                .map_err(|e| format!("Invalid JSON string in 'project': {}", e))?;
            return Ok((parsed, base_dir, None));
        }
        if val.is_object() {
            return Ok((val.clone(), base_dir, None));
        }
        return Err("'project' must be a valid JSON object or JSON string".to_string());
    }

    Err("Provide either 'project' (inline JSON) or 'project_path' (file path)".to_string())
}

/// Resolves the timeline and pre-bakes template frame dynamics.
fn resolve_and_bake(input: &ResolvedProjectInput) -> Result<j2v_timeline::ResolvedProject, String> {
    let mut resolved =
        resolve_project(&input.project).map_err(|e| format!("Timeline resolution error: {}", e))?;
    let audio_cache = AudioCache::with_base_dir(&input.base_dir);
    if j2v_render::project_needs_layout_for_bake(&resolved) {
        let mut fonts = j2v_render::FontRegistry::new();
        fonts.load_project_fonts(&input.project, &input.base_dir);
        let svgs = j2v_render::SvgCache::with_base_dir(&input.base_dir);
        j2v_render::bake_resolved_project_with_layout(&mut resolved, &audio_cache, &fonts, &svgs)
    } else {
        j2v_template::bake_resolved_project(&mut resolved, &audio_cache, None)
    }
    .map_err(|e| e.to_string())?;
    Ok(resolved)
}

/// Helper to resolve full parsed Project structure (template-aware:
/// custom tags are expanded before typed parsing).
pub fn resolve_project_input(
    project: Option<&serde_json::Value>,
    project_path: Option<&str>,
) -> Result<ResolvedProjectInput, String> {
    resolve_project_input_with_align(project, project_path, None)
}

pub fn resolve_project_input_with_align(
    project: Option<&serde_json::Value>,
    project_path: Option<&str>,
    align_mode: Option<&str>,
) -> Result<ResolvedProjectInput, String> {
    resolve_project_input_inner(project, project_path, align_mode, false)
}

fn resolve_project_input_for_render(
    project: Option<&serde_json::Value>,
    project_path: Option<&str>,
) -> Result<ResolvedProjectInput, String> {
    resolve_project_input_inner(project, project_path, None, true)
}

fn resolve_project_input_inner(
    project: Option<&serde_json::Value>,
    project_path: Option<&str>,
    align_mode: Option<&str>,
    full_tts_synthesis: bool,
) -> Result<ResolvedProjectInput, String> {
    let (raw_value, base_dir, source_file) = resolve_raw_value_and_dir(project, project_path)?;
    // Bundle external scene refs, then expand reusable node templates.
    let bundled = j2v_types::bundle_project_value(&raw_value, &base_dir)
        .map_err(|e| format!("Project bundling error: {}", e))?;
    let expanded_str = expand_value_with_templates(&bundled, &base_dir)?;
    let mut parsed_project = parse_project_json_with_base_dir(&expanded_str, &base_dir)
        .map_err(|e| format!("Project resolution error: {}", e))?;
    // Apply sheets to the typed tree (idempotent with `resolve_project`'s
    // own application) so downstream font collection sees sheet-provided
    // `fontFamily` values.
    let _ = j2v_css::apply_project_stylesheets(&mut parsed_project);

    // Warm-TTS-cache injection & word timing alignment
    let mut align = j2v_audio::AlignOverrides::from_env();
    if let Some(m) = align_mode {
        align.mode = Some(crate::project_load::normalize_align_mode(m)?);
    }
    let mut tts = j2v_audio::TtsManager::with_config(
        &parsed_project,
        &base_dir,
        align.config_path.as_deref(),
    );
    if source_file.is_none() {
        let mut app_config = j2v_types::J2vConfig::load_resolved(
            Some(&base_dir),
            align.config_path.as_deref(),
        );
        if let Some(proj_tts) = parsed_project.get_tts_config() {
            app_config.merge_tts(proj_tts);
        }
        let unscoped_cache_dir = j2v_audio::resolve_tts_cache_dir_unscoped(
            app_config
                .get_tts_config()
                .and_then(|c| c.cache_dir.as_deref()),
            &base_dir,
        );
        tts.cache = j2v_audio::TtsCache::new(&unscoped_cache_dir);
        let target_tts = if let Some(t) = parsed_project.tts.as_mut() {
            t
        } else if let Some(t) = parsed_project.meta.tts.as_mut() {
            t
        } else {
            parsed_project.tts.get_or_insert_with(Default::default)
        };
        if target_tts
            .cache_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .is_none()
        {
            target_tts.cache_dir = Some(unscoped_cache_dir.to_string_lossy().into_owned());
        }
    }
    let offline_align = matches!(
        align.mode.as_deref().map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("estimate" | "off" | "none")
    );
    let mut tts_synthesis_ok = true;
    if full_tts_synthesis {
        // Synthesize before inject_cached_durations so renamed cache hits
        // materialize on disk via `ensure_node_path` before `src` is injected.
        if let Err(e) = tts.synthesize_project(&mut parsed_project) {
            eprintln!(
                "[j2v-mcp] Warning: TTS synthesis encountered an issue: {}; proceeding with estimated narrator durations.",
                e
            );
            tts_synthesis_ok = false;
            tts.inject_cached_durations(&mut parsed_project);
        }
    } else {
        tts.inject_cached_durations(&mut parsed_project);
        if !offline_align
            && (j2v_timeline::project_uses_word_refs(&parsed_project)
                || matches!(align.mode.as_deref(), Some("forced" | "required")))
        {
            if tts.synthesize_project(&mut parsed_project).is_err() {
                tts_synthesis_ok = false;
            }
        }
    }
    let align_report = j2v_audio::ensure_word_timings(&mut parsed_project, &base_dir, &align)
        .map_err(|e| format!("Word-timing alignment error: {}", e))?;

    Ok(ResolvedProjectInput {
        raw_value,
        project: parsed_project,
        base_dir,
        source_file,
        align_report,
        tts_synthesis_ok,
        config_path: align.config_path,
    })
}

/// Expands template tags in a bundled project value, returning the expanded
/// JSON string. Passes values without templates through unchanged.
fn expand_value_with_templates(
    bundled: &serde_json::Value,
    base_dir: &std::path::Path,
) -> Result<String, String> {
    let (expanded, _stats) = j2v_template::expand_project_value_full(bundled.clone(), base_dir)
        .map_err(|e| e.to_string())?;
    serde_json::to_string(&expanded)
        .map_err(|e| format!("Failed to serialize expanded project: {}", e))
}

// ---------------------------------------------------------------------------
// Tool Handlers
// ---------------------------------------------------------------------------

pub fn handle_validate_project(params: ValidateProjectParams) -> CallToolResult {
    let (val, base_dir, source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };
    let main_file = source_file
        .as_ref()
        .and_then(|p| crate::project_load::main_file_label(p));

    let (report, _) = match crate::project_load::validate_project_value_with_options(
        &val,
        &base_dir,
        main_file.as_deref(),
        params.align_mode.as_deref(),
        params.scenes.as_deref(),
        None,
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let val_json = serde_json::to_value(&report).unwrap();
    if report.success {
        tool_success(&val_json)
    } else {
        CallToolResult::error(vec![ContentBlock::text(
            serde_json::to_string_pretty(&val_json).unwrap(),
        )])
    }
}

pub fn handle_inspect_timeline(params: InspectTimelineParams) -> CallToolResult {
    let (raw_val, _base_dir, _source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&raw_val);
    if !validation.success {
        return tool_validation_error("Project validation failed", &serde_json::to_value(&validation).unwrap());
    }

    let resolved_input = match resolve_project_input(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let show_frames = params.frames.unwrap_or(true);
    let total_frames = ((resolved.total_duration * resolved.fps as f64).round() as u64).max(1);

    let scenes_json = resolved
        .scenes
        .iter()
        .map(|s| {
            let mut scene_obj = serde_json::json!({
                "id": s.id,
                "start": s.start_time,
                "duration": s.duration,
                "nodesCount": s.nodes.len(),
                "transition": s.transition.as_ref().map(|t| serde_json::json!({
                    "preset": serde_json::to_value(&t.preset).unwrap(),
                    "duration": t.duration,
                    "overlapStart": s.start_time,
                })),
            });
            if show_frames {
                let frames = ((s.duration * resolved.fps as f64).round() as u64).max(1);
                scene_obj["frames"] = serde_json::json!(frames);
            }

            let narrators: Vec<serde_json::Value> = s.nodes.iter().filter_map(|rn| {
                if rn.tag == "narrator" {
                    let text = rn.node.attrs.get("text").and_then(|v| v.as_str())
                        .or_else(|| rn.node.content.as_deref());
                    let mut obj = serde_json::json!({
                        "id": rn.id.as_deref().unwrap_or("narrator"),
                        "start": rn.resolved_start,
                        "duration": rn.resolved_end - rn.resolved_start,
                        "text": text,
                    });
                    if !rn.node.words.is_empty() {
                        obj["words"] = serde_json::to_value(&rn.node.words).unwrap_or(serde_json::Value::Null);
                    }
                    Some(obj)
                } else {
                    None
                }
            }).collect();
            if !narrators.is_empty() {
                scene_obj["narrators"] = serde_json::json!(narrators);
            }

            scene_obj
        })
        .collect::<Vec<_>>();

    let mut payload = serde_json::json!({
        "success": true,
        "width": resolved.width,
        "height": resolved.height,
        "fps": resolved.fps,
        "totalDuration": resolved.total_duration,
        "scenes": scenes_json,
        "outro": resolved.outro.as_ref().map(|t| serde_json::json!({
            "preset": serde_json::to_value(&t.preset).unwrap(),
            "duration": t.duration,
        })),
    });

    if show_frames {
        payload["totalFrames"] = serde_json::json!(total_frames);
    }

    if let Some(ref scene_filter) = params.scene {
        let found = if let Ok(idx) = scene_filter.parse::<usize>() {
            resolved.scenes.get(idx)
        } else {
            resolved.scenes.iter().find(|s| s.id.eq_ignore_ascii_case(scene_filter))
        };

        if let Some(s) = found {
            let mut sel = serde_json::json!({
                "id": s.id,
                "start": s.start_time,
                "duration": s.duration,
                "nodesCount": s.nodes.len(),
                "transition": s.transition.as_ref().map(|t| serde_json::json!({
                    "preset": serde_json::to_value(&t.preset).unwrap(),
                    "duration": t.duration,
                    "overlapStart": s.start_time,
                })),
            });
            if show_frames {
                sel["frames"] = serde_json::json!(((s.duration * resolved.fps as f64).round() as u64).max(1));
            }
            payload["selectedScene"] = sel;
        } else {
            let known = resolved.scenes.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ");
            return tool_error(format!("Scene '{}' not found. Known scenes: {}", scene_filter, known));
        }
    }

    payload["warnings"] = serde_json::to_value(&resolved.warnings).unwrap();

    tool_success(&payload)
}

pub fn handle_inspect_narrator_tokens(params: InspectNarratorTokensParams) -> CallToolResult {
    let (raw_val, base_dir, _source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&raw_val);
    if !validation.success {
        return tool_validation_error("Project validation failed", &serde_json::to_value(&validation).unwrap());
    }

    let mut resolved_input = match resolve_project_input(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    // Ensure word timings are synthesized or loaded from sidecars
    let mut align = j2v_audio::AlignOverrides::from_env();
    if align.mode.is_none() {
        align.mode = Some("estimate".to_string());
    }
    let _ = j2v_audio::inject_cached_words(&mut resolved_input.project, &base_dir, &align);
    let _ = j2v_audio::ensure_word_timings(&mut resolved_input.project, &base_dir, &align);

    let resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let mut narrators_out = Vec::new();
    for scene in &resolved.scenes {
        if let Some(ref filter_scene) = params.scene {
            let matches_scene = if let Ok(idx) = filter_scene.parse::<usize>() {
                resolved.scenes.get(idx).map(|s| s.id == scene.id).unwrap_or(false)
            } else {
                scene.id.eq_ignore_ascii_case(filter_scene)
            };
            if !matches_scene {
                continue;
            }
        }
        for rn in &scene.nodes {
            if rn.tag != "narrator" {
                continue;
            }
            let nid = rn.id.as_deref().unwrap_or("narrator");
            if let Some(ref filter_nid) = params.narrator_id {
                if !nid.eq_ignore_ascii_case(filter_nid) {
                    continue;
                }
            }

            let text = rn.node.attrs.get("text").and_then(|v| v.as_str())
                .or_else(|| rn.node.content.as_deref())
                .unwrap_or("");
            let spoken_text = j2v_types::strip_speech_tags(text);
            let audio_tags = j2v_types::extract_speech_tags(text);

            let tokens: Vec<serde_json::Value> = if !rn.node.words.is_empty() {
                let items: Vec<(&str, f64, f64, bool)> = rn
                    .node
                    .words
                    .iter()
                    .map(|w| (w.text.as_str(), w.start, w.end, w.estimated))
                    .collect();
                build_narrator_token_entries(nid, &items)
            } else if !spoken_text.is_empty() {
                let words: Vec<&str> = spoken_text.split_whitespace().collect();
                let dur = (rn.resolved_end - rn.resolved_start).max(0.1);
                let per_word = dur / (words.len().max(1) as f64);
                let items: Vec<(&str, f64, f64, bool)> = words
                    .iter()
                    .enumerate()
                    .map(|(idx, &w)| {
                        let s = (idx as f64 * per_word * 1000.0).round() / 1000.0;
                        let e = ((idx + 1) as f64 * per_word * 1000.0).round() / 1000.0;
                        (w, s, e, true)
                    })
                    .collect();
                build_narrator_token_entries(nid, &items)
            } else {
                Vec::new()
            };

            let mut entry = serde_json::json!({
                "id": nid,
                "sceneId": scene.id,
                "start": rn.resolved_start,
                "duration": rn.resolved_end - rn.resolved_start,
                "text": text,
                "tokensCount": tokens.len(),
                "tokens": tokens,
            });
            if !audio_tags.is_empty() {
                entry["spokenText"] = serde_json::json!(spoken_text);
                entry["audioTags"] = serde_json::json!(
                    audio_tags.iter().map(|t| format!("[{}]", t.tag)).collect::<Vec<_>>()
                );
            }
            narrators_out.push(entry);
        }
    }

    let payload = serde_json::json!({
        "success": true,
        "narrators": narrators_out,
    });

    tool_success(&payload)
}

/// Builds token entries for `inspect_narrator_tokens` using `j2v_timeline::words::token_key`
/// and adding `#<occurrence>` disambiguation when a normalized token repeats.
fn build_narrator_token_entries(
    narrator_id: &str,
    items: &[(&str, f64, f64, bool)],
) -> Vec<serde_json::Value> {
    use std::collections::HashMap;
    let cleans: Vec<String> = items
        .iter()
        .map(|(w, _, _, _)| j2v_timeline::words::token_key(w))
        .collect();
    let mut totals: HashMap<&str, usize> = HashMap::new();
    for c in &cleans {
        if !c.is_empty() {
            *totals.entry(c.as_str()).or_insert(0) += 1;
        }
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    items
        .iter()
        .enumerate()
        .map(|(idx, (word, start, end, estimated))| {
            let clean = &cleans[idx];
            let selector = if clean.is_empty() {
                format!("{}", idx + 1)
            } else {
                let occ = seen.entry(clean.as_str()).or_insert(0);
                *occ += 1;
                if totals.get(clean.as_str()).copied().unwrap_or(0) > 1 {
                    format!("{}#{}", clean, *occ)
                } else {
                    clean.clone()
                }
            };
            serde_json::json!({
                "index": idx + 1,
                "word": word,
                "clean": clean,
                "start": start,
                "end": end,
                "estimated": estimated,
                "anchorStart": format!("{}@word:{}", narrator_id, selector),
                "anchorEnd": format!("{}@word:{}~end", narrator_id, selector),
            })
        })
        .collect()
}

pub fn handle_inspect_layout(params: InspectLayoutParams) -> CallToolResult {
    let resolved_input = match resolve_project_input(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&resolved_input.raw_value);
    if !validation.success {
        return tool_validation_error(
            "Project validation failed",
            &serde_json::to_value(&validation).unwrap(),
        );
    }

    let resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    if resolved.scenes.is_empty() {
        return tool_error("Project contains no scenes to audit");
    }

    // Default to scene@75% when `time` is omitted (spec §Phase 5).
    let time_str = if let Some(ref t) = params.time {
        t.clone()
    } else if let Some(ref s) = params.scene {
        format!("{s}@75%")
    } else {
        format!("{}@75%", resolved.scenes[0].id)
    };

    let resolved_time =
        match crate::time_selector::parse_time_selector(&time_str, &resolved, params.scene.as_deref())
        {
            Ok(t) => t,
            Err(e) => return tool_error(format!("Invalid time selector: {}", e)),
        };

    let scene_idx = resolved_time.scene_index.unwrap_or(0);
    if scene_idx >= resolved.scenes.len() {
        return tool_error(format!(
            "Scene index {} out of range ({} scenes)",
            scene_idx,
            resolved.scenes.len()
        ));
    }

    let shader_diags = j2v_render::validate_project_shaders(&resolved_input.project, &resolved_input.base_dir);
    if !shader_diags.is_empty() {
        return tool_error(format!(
            "Shader compilation failed: {}",
            shader_diags.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; ")
        ));
    }

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&resolved_input.project, &resolved_input.base_dir);
    let layout_cache = j2v_render::SceneLayoutCache::new();
    let report = j2v_render::layout_audit::audit_scene_layout(
        &resolved,
        scene_idx,
        resolved_time.seconds,
        &font_reg,
        &layout_cache,
    );
    tool_success(&serde_json::to_value(&report).unwrap())
}

pub fn handle_get_duration(params: GetDurationParams) -> CallToolResult {
    let (raw_val, _base_dir, _source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&raw_val);
    if !validation.success {
        return tool_validation_error("Project validation failed", &serde_json::to_value(&validation).unwrap());
    }

    let resolved_input = match resolve_project_input(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let fps = params.fps.unwrap_or(resolved.fps);
    let total_frames = ((resolved.total_duration * fps as f64).round() as u64).max(1);

    let format_duration = |secs: f64| -> String {
        let total_secs = secs.floor() as u64;
        let ms = ((secs - total_secs as f64) * 1000.0).round() as u64;
        let hours = total_secs / 3600;
        let mins = (total_secs % 3600) / 60;
        let rem_secs = total_secs % 60;
        if hours > 0 {
            format!("{:02}:{:02}:{:02}.{:03}", hours, mins, rem_secs, ms)
        } else {
            format!("{:02}:{:02}.{:03}", mins, rem_secs, ms)
        }
    };

    let scenes_json = resolved
        .scenes
        .iter()
        .map(|s| {
            let frames = ((s.duration * fps as f64).round() as u64).max(1);
            serde_json::json!({
                "id": s.id,
                "start": s.start_time,
                "duration": s.duration,
                "formattedDuration": format_duration(s.duration),
                "frames": frames,
                "nodesCount": s.nodes.len(),
            })
        })
        .collect::<Vec<_>>();

    let mut payload = serde_json::json!({
        "success": true,
        "totalDuration": resolved.total_duration,
        "formattedDuration": format_duration(resolved.total_duration),
        "fps": fps,
        "totalFrames": total_frames,
        "scenes": scenes_json,
    });

    if let Some(ref scene_filter) = params.scene {
        let found = if let Ok(idx) = scene_filter.parse::<usize>() {
            resolved.scenes.get(idx)
        } else {
            resolved.scenes.iter().find(|s| s.id.eq_ignore_ascii_case(scene_filter))
        };

        if let Some(s) = found {
            let frames = ((s.duration * fps as f64).round() as u64).max(1);
            payload["selectedScene"] = serde_json::json!({
                "id": s.id,
                "start": s.start_time,
                "duration": s.duration,
                "formattedDuration": format_duration(s.duration),
                "frames": frames,
                "nodesCount": s.nodes.len(),
            });
        } else {
            let known = resolved.scenes.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ");
            return tool_error(format!("Scene '{}' not found. Known scenes: {}", scene_filter, known));
        }
    }

    payload["warnings"] = serde_json::to_value(&resolved.warnings).unwrap();

    tool_success(&payload)
}

pub fn handle_capture_frame(params: CaptureFrameParams) -> CallToolResult {
    let _three_d_guard = ThreeDCacheGuard;
    let resolved_input = match resolve_project_input(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&resolved_input.raw_value);
    if !validation.success {
        return tool_validation_error("Project validation failed", &serde_json::to_value(&validation).unwrap());
    }

    let resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let time_str = params.time.as_deref().unwrap_or("0s");
    let resolved_time = match parse_time_selector(time_str, &resolved, params.scene.as_deref()) {
        Ok(t) => t,
        Err(e) => return tool_error(format!("Invalid time selector: {}", e)),
    };

    let target_time = resolved_time.seconds;
    let format_req = params.format.as_deref().unwrap_or("png");
    let ext = match format_req.to_lowercase().as_str() {
        "jpg" | "jpeg" => "jpeg",
        "webp" => "webp",
        _ => "png",
    };

    let title = if resolved_input.project.meta.title.is_empty() {
        "j2v"
    } else {
        &resolved_input.project.meta.title
    };
    let sanitized_title = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect::<String>();

    let default_output = PathBuf::from(format!("{}-f{:.2}s.{}", sanitized_title, target_time, ext));
    let final_output = params
        .output_path
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or(default_output);

    let mut ctx = match RenderContext::new(resolved.width as i32, resolved.height as i32) {
        Ok(c) => c,
        Err(e) => return tool_error(format!("Failed to initialize render context: {}", e)),
    };

    let base_dir = &resolved_input.base_dir;
    let shader_diags = j2v_render::validate_project_shaders(&resolved_input.project, &resolved_input.base_dir);
    if !shader_diags.is_empty() {
        return tool_error(format!(
            "Shader compilation failed: {}",
            shader_diags.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; ")
        ));
    }

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&resolved_input.project, base_dir);
    let image_cache = ImageCache::with_base_dir(base_dir);
    let video_cache = VideoCache::with_base_dir(base_dir);
    let lottie_cache = LottieCache::with_base_dir(base_dir);
    let svg_cache = SvgCache::with_base_dir(base_dir);
    let qr_cache = QrMatrixCache::new();
    let audio_cache = AudioCache::with_base_dir(base_dir);
    let math_cache = MathCache::new();

    render_project_frame(
        &resolved,
        target_time,
        &mut ctx,
        &font_reg,
        &image_cache,
        &video_cache,
        &lottie_cache,
        &svg_cache,
        &qr_cache,
        &audio_cache,
        &math_cache,
    );

    let runtime_shader_errors = ctx.take_shader_errors();
    if !runtime_shader_errors.is_empty() {
        return tool_error(runtime_shader_errors.join("; "));
    }

    let buffer_size = (resolved.width * resolved.height * 4) as usize;
    let mut rgba_buffer = vec![0u8; buffer_size];
    if let Err(e) = ctx.extract_pixels(&mut rgba_buffer) {
        return tool_error(format!("Failed to extract surface pixels: {}", e));
    }

    let mut img_buf: ImageBuffer<Rgba<u8>, Vec<u8>> = match ImageBuffer::from_raw(
        resolved.width,
        resolved.height,
        rgba_buffer,
    ) {
        Some(b) => b,
        None => return tool_error("Failed to construct ImageBuffer from pixel bytes"),
    };

    let (final_w, final_h) = if let Some(target_w) = params.width {
        if target_w != resolved.width && target_w > 0 {
            let target_h = (target_w as f64 * (resolved.height as f64) / (resolved.width as f64)).round() as u32;
            img_buf = image::imageops::resize(&img_buf, target_w, target_h, FilterType::Lanczos3);
            (target_w, target_h)
        } else {
            (resolved.width, resolved.height)
        }
    } else {
        (resolved.width, resolved.height)
    };

    if let Some(parent) = final_output.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    let save_res = match ext {
        "jpeg" => {
            let rgb = image::DynamicImage::ImageRgba8(img_buf).to_rgb8();
            rgb.save_with_format(&final_output, ImageFormat::Jpeg)
        }
        "webp" => img_buf.save_with_format(&final_output, ImageFormat::WebP),
        _ => img_buf.save_with_format(&final_output, ImageFormat::Png),
    };

    if let Err(e) = save_res {
        return tool_error(format!("Failed to save captured frame to {:?}: {}", final_output, e));
    }

    let file_size = fs::metadata(&final_output).map(|m| m.len() as usize).unwrap_or(0);

    let overflow_warnings = j2v_render::check_project_overflows(&resolved, &font_reg, &ctx.layout_cache);

    let mut payload = serde_json::json!({
        "success": true,
        "outputPath": final_output.to_string_lossy(),
        "time": target_time,
        "frame": resolved_time.frame,
        "width": final_w,
        "height": final_h,
        "format": ext,
        "bytes": file_size,
    });
    if !overflow_warnings.is_empty() {
        payload["warnings"] = serde_json::to_value(&overflow_warnings).unwrap();
    }

    let mut blocks = vec![ContentBlock::text(
        serde_json::to_string_pretty(&payload).unwrap(),
    )];

    if params.return_image.unwrap_or(true) {
        if let Ok(bytes) = fs::read(&final_output) {
            use base64::Engine;
            let mime_type = match ext {
                "jpeg" | "jpg" => "image/jpeg",
                "webp" => "image/webp",
                _ => "image/png",
            };
            let b64 = base64::prelude::BASE64_STANDARD.encode(&bytes);
            blocks.push(ContentBlock::image(b64, mime_type));
        }
    }

    CallToolResult::success(blocks)
}

const MAX_MCP_PREVIEW_WIDTH: u32 = 1280;

fn image_preview_block(bytes: &[u8], format: ImageOutputFormat) -> ContentBlock {
    use base64::Engine;
    if let Ok(img) = image::load_from_memory(bytes) {
        if img.width() > MAX_MCP_PREVIEW_WIDTH {
            let target_h = ((MAX_MCP_PREVIEW_WIDTH as f64) * (img.height() as f64)
                / (img.width() as f64))
                .round()
                .max(1.0) as u32;
            let resized = img.resize(MAX_MCP_PREVIEW_WIDTH, target_h, FilterType::Lanczos3);
            let mut png = Vec::new();
            let mut cursor = std::io::Cursor::new(&mut png);
            if resized.write_to(&mut cursor, ImageFormat::Png).is_ok() {
                return ContentBlock::image(
                    base64::prelude::BASE64_STANDARD.encode(&png),
                    "image/png",
                );
            }
        }
    }
    ContentBlock::image(
        base64::prelude::BASE64_STANDARD.encode(bytes),
        format.mime_type(),
    )
}

pub fn handle_render_images(params: RenderImagesParams) -> CallToolResult {
    let _three_d_guard = ThreeDCacheGuard;
    match (params.project_path.as_deref(), params.project_json.as_ref()) {
        (Some(_), Some(_)) => {
            return tool_error("Provide either 'projectPath' or 'projectJson', not both.");
        }
        (None, None) => {
            return tool_error(
                "Provide either 'projectPath' (JSON file path) or 'projectJson' (inline JSON).",
            );
        }
        _ => {}
    }

    let (raw_val, base_dir, source_file) = match resolve_raw_value_and_dir(
        params.project_json.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };
    if raw_val.get("images").is_none() {
        return tool_error(
            "Project is not an image project: missing top-level 'images' array. Use render_video for video projects.",
        );
    }

    let main_file = source_file
        .as_ref()
        .and_then(|p| crate::project_load::main_file_label(p));
    let (report, tree) = match crate::project_load::validate_project_value_with_options(
        &raw_val,
        &base_dir,
        main_file.as_deref(),
        None,
        None,
        None,
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };
    if !report.success {
        let validation = serde_json::to_value(&report).unwrap_or(serde_json::Value::Null);
        return tool_validation_error("Project validation failed", &validation);
    }
    let warnings_value =
        serde_json::to_value(&report.warnings).unwrap_or_else(|_| serde_json::json!([]));

    let target_json = match serde_json::to_string(&tree.target) {
        Ok(s) => s,
        Err(e) => return tool_error(format!("Failed to serialize expanded project: {}", e)),
    };
    let image_project = match parse_image_project_json_with_base_dir(&target_json, &base_dir) {
        Ok(p) => p,
        Err(e) => return tool_error(format!("Image project parse error: {}", e)),
    };
    let all_jobs = image_project.into_single_frame_projects();
    if all_jobs.is_empty() {
        return tool_error("Image project contains no images to render");
    }

    let selected_indices = match params.only.as_deref() {
        Some(only) => {
            if only.iter().all(|s| s.trim().is_empty()) {
                return tool_error("'only' filter cannot be empty");
            }
            let ids: Vec<Option<&str>> = all_jobs.iter().map(|j| Some(j.id.as_str())).collect();
            match crate::project_load::resolve_scene_selection(&ids, only) {
                Ok(indices) => indices,
                Err(e) => return tool_error(format!("Image selection error: {}", e)),
            }
        }
        None => (0..all_jobs.len()).collect(),
    };

    let mut slots: Vec<Option<LoweredImageJob>> = all_jobs.into_iter().map(Some).collect();
    let mut selected = Vec::with_capacity(selected_indices.len());
    for idx in selected_indices {
        if let Some(job) = slots.get_mut(idx).and_then(Option::take) {
            selected.push(job);
        }
    }
    if selected.is_empty() {
        return tool_error("No images selected to render");
    }

    let explicit_format = match params.format.as_deref() {
        Some(raw) => match crate::commands::images::parse_image_format_arg(raw) {
            Ok(f) => Some(f),
            Err(e) => return tool_error(e),
        },
        None => None,
    };
    let single_ext_format = if selected.len() == 1 {
        params
            .output
            .as_deref()
            .map(Path::new)
            .and_then(crate::commands::images::infer_format_from_extension)
    } else {
        None
    };
    let format_override = explicit_format.or(single_ext_format);

    if matches!(params.width, Some(0)) {
        return tool_error("'width' must be greater than zero");
    }
    if let Some(q) = params.quality {
        if !(1..=100).contains(&q) {
            return tool_error("'quality' must be between 1 and 100");
        }
    }
    if let Some(s) = params.scale {
        if !s.is_finite() || !(0.1..=4.0).contains(&s) {
            return tool_error("'scale' must be between 0.1 and 4.0");
        }
    }

    let inputs: Vec<crate::commands::images::ImageOutputInput> = selected
        .iter()
        .map(|job| crate::commands::images::ImageOutputInput {
            id: job.id.clone(),
            index: job.index,
            format: format_override.unwrap_or(job.format),
            output_override: job.output_override.clone(),
        })
        .collect();
    let output_arg = params.output.as_deref().map(Path::new);
    let plan =
        match crate::commands::images::plan_image_outputs(&inputs, output_arg, format_override) {
            Ok(p) => p,
            Err(e) => return tool_error(e),
        };

    let shader_diags = j2v_render::validate_image_jobs_shaders(&selected, &base_dir);
    if !shader_diags.is_empty() {
        return tool_error(format!(
            "Shader compilation failed: {}",
            shader_diags.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; ")
        ));
    }

    let options = j2v_render::ImageRenderOptions {
        format_override,
        quality_override: params.quality,
        scale_override: params.scale,
        width_override: params.width,
        inspect_overlay: params.inspect_overlay.unwrap_or(false),
    };
    let started = Instant::now();
    let rendered = match j2v_render::render_image_jobs(selected, &options, &base_dir) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };
    let runtime_shader_errors: Vec<String> = {
        let mut seen = std::collections::HashSet::new();
        rendered
            .iter()
            .flat_map(|o| o.shader_errors.iter().cloned())
            .filter(|e| seen.insert(e.clone()))
            .collect()
    };
    if !runtime_shader_errors.is_empty() {
        return tool_error(runtime_shader_errors.join("; "));
    }
    if rendered.len() != plan.files.len() {
        return tool_error(
            "Internal error: rendered image count does not match planned output paths",
        );
    }

    for (output, planned) in rendered.iter().zip(plan.files.iter()) {
        if let Some(parent) = planned.path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = fs::create_dir_all(parent) {
                    return tool_error(format!(
                        "Failed to create output directory '{}': {}",
                        parent.display(),
                        e
                    ));
                }
            }
        }
        if let Err(e) = fs::write(&planned.path, &output.bytes) {
            return tool_error(format!(
                "Failed to write '{}': {}",
                planned.path.display(),
                e
            ));
        }
    }
    let total_render_time_ms = started.elapsed().as_secs_f64() * 1000.0;

    let images_json: Vec<serde_json::Value> = rendered
        .iter()
        .zip(plan.files.iter())
        .map(|(output, planned)| {
            let mut item = serde_json::json!({
                "id": output.id,
                "index": output.index,
                "outputPath": planned.path.to_string_lossy(),
                "width": output.width,
                "height": output.height,
                "logicalWidth": output.logical_width,
                "logicalHeight": output.logical_height,
                "scale": output.scale,
                "format": serde_json::to_value(output.format).unwrap_or(serde_json::Value::Null),
                "bytes": output.bytes.len(),
                "renderTimeMs": output.render_time_ms,
            });
            if let Some(inspect) = &output.inspect {
                if let Ok(iv) = serde_json::to_value(inspect) {
                    item["inspect"] = iv;
                }
            }
            item
        })
        .collect();

    let payload = serde_json::json!({
        "success": true,
        "count": rendered.len(),
        "outputDir": plan.output_dir.to_string_lossy(),
        "images": images_json,
        "warnings": warnings_value,
        "totalRenderTimeMs": total_render_time_ms,
    });
    let mut blocks = vec![ContentBlock::text(
        serde_json::to_string_pretty(&payload)
            .unwrap_or_else(|_| "{\"success\":true}".to_string()),
    )];
    let include_images = params.include_images.unwrap_or(rendered.len() <= 4);
    if include_images {
        for output in &rendered {
            blocks.push(image_preview_block(&output.bytes, output.format));
        }
    }
    CallToolResult::success(blocks)
}

pub fn handle_preview_svg(params: PreviewSvgParams) -> CallToolResult {
    let svg_data = match (params.svg.as_deref(), params.svg_path.as_deref()) {
        (Some(_), Some(_)) => {
            return tool_error("Provide exactly one of 'svg' or 'svgPath', not both.".to_string());
        }
        (None, None) => {
            return tool_error("Provide either 'svg' markup or an 'svgPath' file.".to_string());
        }
        (Some(svg), None) => svg.as_bytes().to_vec(),
        (None, Some(path)) => match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) => {
                return tool_error(format!("Failed to read SVG file '{}': {}", path, e));
            }
        },
    };

    let output = params
        .output_path
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".j2v/svg-preview.png"));
    let result = match crate::commands::svg::preview_svg_bytes(
        &svg_data,
        &output,
        j2v_render::SvgPngOptions {
            width: params.width,
            height: params.height,
            background: params.background.clone().unwrap_or_else(|| "transparent".to_string()),
            time: params.time,
        },
    ) {
        Ok(result) => result,
        Err(e) => return tool_error(e.to_string()),
    };

    let payload = serde_json::json!({
        "success": true,
        "outputPath": result.output_path,
        "width": result.width,
        "height": result.height,
        "bytes": result.bytes,
        "renderTimeMs": result.render_time_ms,
    });
    let mut blocks = vec![ContentBlock::text(
        serde_json::to_string_pretty(&payload)
            .unwrap_or_else(|_| "{\"success\":true}".to_string()),
    )];
    if params.return_image.unwrap_or(true) {
        use base64::Engine;
        let b64 = base64::prelude::BASE64_STANDARD.encode(&result.png);
        blocks.push(ContentBlock::image(b64, "image/png"));
    }
    CallToolResult::success(blocks)
}

pub fn handle_capture_strip(params: CaptureStripParams) -> CallToolResult {
    let _three_d_guard = ThreeDCacheGuard;
    let resolved_input = match resolve_project_input_with_align(
        params.project.as_ref(),
        params.project_path.as_deref(),
        params.align_mode.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&resolved_input.raw_value);
    if !validation.success {
        return tool_validation_error("Project validation failed", &serde_json::to_value(&validation).unwrap());
    }

    let resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let title = if resolved_input.project.meta.title.is_empty() {
        "j2v"
    } else {
        &resolved_input.project.meta.title
    };
    let sanitized_title = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect::<String>();

    let default_output = PathBuf::from(format!("{}-strip.png", sanitized_title));
    let final_output = params
        .output_path
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or(default_output);

    let default_thumb_w = if resolved.width >= resolved.height { 720 } else { 420 };
    let thumb_w = params.thumb_width.unwrap_or(default_thumb_w);
    let label_style = crate::commands::strip::parse_label_style(
        params.label_style.as_deref().unwrap_or("bar"),
    );

    let shader_diags = j2v_render::validate_project_shaders(&resolved_input.project, &resolved_input.base_dir);
    if !shader_diags.is_empty() {
        return tool_error(format!(
            "Shader compilation failed: {}",
            shader_diags.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; ")
        ));
    }

    if params.scenes.is_some()
        || params.frames_per_scene.is_some()
        || params.scenes_per_sheet.is_some()
    {
        let scene_specs: Vec<String> = match params.scenes.as_ref() {
            Some(serde_json::Value::Array(arr)) => arr
                .iter()
                .filter_map(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .collect(),
            Some(serde_json::Value::String(s)) => {
                crate::project_load::expand_scene_specs(&[s.clone()])
            }
            Some(_) => {
                return tool_error("Invalid 'scenes' parameter: expected array of strings/indices or comma-separated string");
            }
            None => vec!["all".to_string()],
        };
        let fps_count = params.frames_per_scene.unwrap_or(3);
        let scene_groups = match crate::time_selector::resolve_scene_strip_times(
            &resolved,
            &scene_specs,
            fps_count,
        ) {
            Ok(g) => g,
            Err(e) => return tool_error(format!("Invalid batched strip configuration: {}", e)),
        };

        let start = Instant::now();
        let sheets = match crate::commands::strip::execute_batched_scene_strips(
            &resolved,
            &resolved_input.project,
            &resolved_input.base_dir,
            &scene_groups,
            params.columns,
            thumb_w,
            params.gap.unwrap_or(12),
            params.pad.unwrap_or(20),
            label_style,
            params.scenes_per_sheet,
            &final_output,
        ) {
            Ok(s) => s,
            Err(e) => return tool_error(e),
        };
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let total_frames: usize = sheets.iter().map(|s| s.frame_count).sum();
        let sheets_json: Vec<serde_json::Value> = sheets
            .iter()
            .map(|s| {
                serde_json::json!({
                    "sheetIndex": s.sheet_index,
                    "outputPath": s.output_path.to_string_lossy(),
                    "scenes": s.scenes,
                    "frameCount": s.frame_count,
                    "columns": s.columns,
                    "rows": s.rows,
                    "bytes": s.bytes,
                })
            })
            .collect();

        let font_reg = FontRegistry::new();
        let layout_cache = j2v_render::SceneLayoutCache::new();
        let overflow_warnings = j2v_render::check_project_overflows(&resolved, &font_reg, &layout_cache);

        let mut payload = serde_json::json!({
            "success": true,
            "batched": true,
            "outputPath": sheets[0].output_path.to_string_lossy(),
            "sheetCount": sheets.len(),
            "sceneCount": scene_groups.len(),
            "totalFrames": total_frames,
            "thumbWidth": thumb_w,
            "sheets": sheets_json,
            "renderTimeMs": elapsed,
        });
        if !overflow_warnings.is_empty() {
            payload["warnings"] = serde_json::to_value(&overflow_warnings).unwrap();
        }
        let mut blocks = vec![ContentBlock::text(
            serde_json::to_string_pretty(&payload).unwrap(),
        )];
        if params.return_image.unwrap_or(true) {
            use base64::Engine;
            for sheet in sheets.iter().take(10) {
                let b64 = base64::prelude::BASE64_STANDARD.encode(&sheet.png_bytes);
                blocks.push(ContentBlock::image(b64, "image/png"));
            }
        }
        return CallToolResult::success(blocks);
    }

    let times_str_holder: Option<String> = match params.times {
        Some(serde_json::Value::Array(arr)) => {
            let strs = arr
                .iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join(",");
            Some(strs)
        }
        Some(serde_json::Value::String(s)) => Some(s),
        _ => None,
    };

    let sample_times = match resolve_strip_times(
        &resolved,
        times_str_holder.as_deref(),
        params.every.as_deref(),
        params.count,
        params.from.as_deref(),
        params.to.as_deref(),
        params.scene.as_deref(),
    ) {
        Ok(t) => t,
        Err(e) => return tool_error(format!("Invalid strip sampling configuration: {}", e)),
    };

    let start = Instant::now();

    let mut ctx = match RenderContext::new(resolved.width as i32, resolved.height as i32) {
        Ok(c) => c,
        Err(e) => return tool_error(format!("Failed to initialize render context: {}", e)),
    };

    let base_dir = &resolved_input.base_dir;

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&resolved_input.project, base_dir);
    let image_cache = ImageCache::with_base_dir(base_dir);
    let video_cache = VideoCache::with_base_dir(base_dir);
    let lottie_cache = LottieCache::with_base_dir(base_dir);
    let svg_cache = SvgCache::with_base_dir(base_dir);
    let qr_cache = QrMatrixCache::new();
    let audio_cache = AudioCache::with_base_dir(base_dir);
    let math_cache = MathCache::new();

    let mut frame_items = Vec::with_capacity(sample_times.len());

    for (idx, st) in sample_times.iter().enumerate() {
        render_project_frame(
            &resolved,
            st.seconds,
            &mut ctx,
            &font_reg,
            &image_cache,
            &video_cache,
            &lottie_cache,
            &svg_cache,
            &qr_cache,
            &audio_cache,
            &math_cache,
        );

        let buffer_size = (resolved.width * resolved.height * 4) as usize;
        let mut rgba_buffer = vec![0u8; buffer_size];
        if let Err(e) = ctx.extract_pixels(&mut rgba_buffer) {
            return tool_error(format!("Failed to extract surface pixels for frame {}: {}", idx, e));
        }

        frame_items.push(StripFrameItem {
            rgba_bytes: rgba_buffer,
            width: resolved.width,
            height: resolved.height,
            seconds: st.seconds,
            frame: st.frame,
            index: idx,
            scene_id: st.scene_id.clone(),
        });
    }

    let runtime_shader_errors = ctx.take_shader_errors();
    if !runtime_shader_errors.is_empty() {
        return tool_error(runtime_shader_errors.join("; "));
    }

    let cols = params.columns.unwrap_or_else(|| {
        default_strip_columns(frame_items.len())
    });

    let opts = StripOptions {
        columns: cols,
        thumb_width: thumb_w,
        gap: params.gap.unwrap_or(12),
        pad: params.pad.unwrap_or(20),
        label_style,
    };

    let png_bytes = match compose_contact_sheet(&frame_items, &opts) {
        Ok(b) => b,
        Err(e) => return tool_error(format!("Failed to compose contact sheet: {}", e)),
    };

    if let Some(parent) = final_output.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    if let Err(e) = fs::write(&final_output, &png_bytes) {
        return tool_error(format!("Failed to write contact sheet to {:?}: {}", final_output, e));
    }

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let file_size = png_bytes.len();
    let rows = (frame_items.len() + cols - 1) / cols;

    let overflow_warnings = j2v_render::check_project_overflows(&resolved, &font_reg, &ctx.layout_cache);

    let mut payload = serde_json::json!({
        "success": true,
        "outputPath": final_output.to_string_lossy(),
        "frameCount": frame_items.len(),
        "columns": cols,
        "rows": rows,
        "thumbWidth": opts.thumb_width,
        "bytes": file_size,
        "times": sample_times.iter().map(|s| s.seconds).collect::<Vec<_>>(),
        "renderTimeMs": elapsed,
    });
    if !overflow_warnings.is_empty() {
        payload["warnings"] = serde_json::to_value(&overflow_warnings).unwrap();
    }

    let mut blocks = vec![ContentBlock::text(
        serde_json::to_string_pretty(&payload).unwrap(),
    )];

    if params.return_image.unwrap_or(true) {
        use base64::Engine;
        let b64 = base64::prelude::BASE64_STANDARD.encode(&png_bytes);
        blocks.push(ContentBlock::image(b64, "image/png"));
    }

    CallToolResult::success(blocks)
}

pub fn handle_patch_project(params: PatchProjectParams) -> CallToolResult {
    let (mut project_val, _base_dir, source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    let patch_ops: Patch = match serde_json::from_value(params.patch.clone()) {
        Ok(p) => p,
        Err(e) => {
            // Also attempt to parse from string if patch is a JSON string
            if let Some(s) = params.patch.as_str() {
                match serde_json::from_str(s) {
                    Ok(p) => p,
                    Err(e2) => return tool_error(format!("Invalid RFC 6902 patch JSON: {}", e2)),
                }
            } else {
                return tool_error(format!("Invalid RFC 6902 patch JSON: {}", e));
            }
        }
    };

    let op_count = patch_ops.len();

    if let Err(e) = patch(&mut project_val, &patch_ops) {
        return tool_error(format!("Failed to apply RFC 6902 patch: {}", e));
    }

    let validation = validate_project_value(&project_val);
    let dry_run = params.dry_run.unwrap_or(false);
    let mut saved_to: Option<String> = None;

    if !dry_run {
        let destination_file = params
            .output_path
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| source_file.clone());

        if let Some(ref dest) = destination_file {
            let formatted = serde_json::to_string_pretty(&project_val).unwrap() + "\n";
            if let Err(e) = fs::write(dest, formatted) {
                return tool_error(format!("Failed to save patched project to {:?}: {}", dest, e));
            }
            saved_to = Some(dest.to_string_lossy().to_string());
        }
    }

    let payload = serde_json::json!({
        "success": validation.success,
        "dryRun": dry_run,
        "savedTo": saved_to,
        "operationsApplied": op_count,
        "errors": validation.errors,
        "warnings": validation.warnings,
        "project": project_val,
    });

    if validation.success {
        tool_success(&payload)
    } else {
        CallToolResult::error(vec![ContentBlock::text(
            serde_json::to_string_pretty(&payload).unwrap(),
        )])
    }
}

pub fn handle_render_video(params: RenderVideoParams) -> CallToolResult {
    let _three_d_guard = ThreeDCacheGuard;
    let (raw_val, _, _) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    let validation = validate_project_value(&raw_val);
    if !validation.success {
        return tool_validation_error("Project validation failed", &serde_json::to_value(&validation).unwrap());
    }

    let resolved_input = match resolve_project_input_for_render(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let mut resolved = match resolve_and_bake(&resolved_input) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    if let Some(custom_fps) = params.fps {
        resolved.fps = custom_fps;
    }

    let total_frames = ((resolved.total_duration * resolved.fps as f64).round() as u64).max(1);
    let width = resolved.width;
    let height = resolved.height;
    let alpha = params.alpha.unwrap_or(false);

    if alpha && (!width.is_multiple_of(2) || !height.is_multiple_of(2)) {
        return tool_error(format!(
            "Alpha output requires even frame dimensions; the project is {}x{}.",
            width, height
        ));
    }
    let title = if resolved_input.project.meta.title.is_empty() {
        "output"
    } else {
        &resolved_input.project.meta.title
    };
    let sanitized_title = title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' })
        .collect::<String>();

    let default_output = PathBuf::from(format!(
        "{}.{}",
        sanitized_title,
        if alpha { "webm" } else { "mp4" }
    ));
    let final_output = params
        .output_path
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or(default_output);

    if alpha {
        let is_webm = final_output
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("webm"));
        if !is_webm {
            return tool_error(
                "Alpha output requires a WebM container (H.264/MP4 cannot carry an alpha \
                 channel). Pass an outputPath ending in .webm.",
            );
        }
    }

    if alpha && j2v_render::background::background_is_opaque(&resolved.background) {
        eprintln!(
            "[j2v-mcp] Warning: project background '{}' is opaque; the alpha channel will be \
             fully opaque. Set meta.background to \"transparent\" for transparent output.",
            resolved.background
        );
    }

    let start = Instant::now();

    let requested_encoder_kind = match VideoEncoderKind::resolve(params.encoder.as_deref()) {
        Ok(k) => k,
        Err(e) => return tool_error(e),
    };
    let requested_hwaccel = match HwAccelMode::resolve(params.hwaccel.as_deref()) {
        Ok(m) => m,
        Err(e) => return tool_error(e),
    };
    let preset = params
        .preset
        .clone()
        .unwrap_or_else(|| "fast".to_string());
    let crf = params.crf.unwrap_or(18);
    let bitrate = params.bitrate.clone();

    let encoder_plan = match plan_video_encoder(&VideoEncodeRequest {
        kind: requested_encoder_kind,
        preset: preset.clone(),
        encoder_preset: params.encoder_preset.clone(),
        crf,
        bitrate: bitrate.clone(),
        alpha,
        width,
        height,
    }) {
        Ok(p) => p,
        Err(e) => return tool_error(e),
    };

    // Planar 4:2:0 keeps the colour conversion on the render workers and
    // cuts the pipe payload from 4 to 1.5 bytes per pixel. Odd frame sizes
    // cannot be expressed in 4:2:0 and fall back to RGBA. The alpha path
    // needs the format that carries the alpha channel (YUVA), while QSV/VAAPI
    // natively consume semi-planar NV12.
    let use_yuv420p = !alpha
        && width.is_multiple_of(2)
        && height.is_multiple_of(2)
        && std::env::var("J2V_PIXEL_FORMAT").as_deref() != Ok("rgba");
    let use_nv12 = use_yuv420p && encoder_plan.prefers_nv12_input();
    let input_pix_fmt = if alpha {
        "yuva420p"
    } else if use_nv12 {
        "nv12"
    } else if use_yuv420p {
        "yuv420p"
    } else {
        "rgba"
    };

    // Spawn FFmpeg streaming rawvideo via stdin
    let mut ffmpeg_cmd = Command::new("ffmpeg");
    ffmpeg_cmd.arg("-y");
    encoder_plan.apply_prefix_args(&mut ffmpeg_cmd);
    ffmpeg_cmd
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg(input_pix_fmt)
        .arg("-s")
        .arg(format!("{}x{}", width, height))
        .arg("-r")
        .arg(resolved.fps.to_string())
        .arg("-i")
        .arg("-");

    let base_dir = &resolved_input.base_dir;
    let no_audio = params.no_audio.unwrap_or(false);
    let audio_codec = params.audio_codec.as_deref().unwrap_or("aac");
    // WebM carries Opus/Vorbis, not AAC.
    let audio_codec = if alpha && audio_codec.eq_ignore_ascii_case("aac") {
        "libopus"
    } else {
        audio_codec
    };
    let audio_bitrate = params.audio_bitrate.as_deref().unwrap_or("320k");
    let audio_rate = params.audio_rate.unwrap_or(48000);

    let mix_wav: Option<PathBuf> = if no_audio {
        None
    } else {
        let audio_cache = AudioCache::with_base_dir(base_dir);
        let segments = collect_audio_segments(&resolved_input.project, &resolved);
        let auto_cfg = resolved_input.project.auto_sfx.clone().unwrap_or(j2v_types::AutoSfxConfig {
            enabled: false,
            ..Default::default()
        });
        let auto_events = collect_auto_sfx_events(&resolved, &auto_cfg);
        if segments.is_empty() && auto_events.is_empty() {
            None
        } else {
            for seg in &segments {
                // A video with no audio track is normal and stays silent;
                // only real load/decode failures warn.
                // Procedural SFX segments synthesize (no file to probe).
                if seg.sfx.is_some() {
                    continue;
                }
                if let Err(e) = audio_cache.probe_audio(&seg.src) {
                    eprintln!(
                        "Warning: audio source '{}' could not be decoded ({}); skipping at {:.2}s.",
                        seg.src, e, seg.global_start
                    );
                }
            }
            match mix_segments_with_auto_sfx(&segments, &auto_events, &auto_cfg, &audio_cache, resolved.total_duration, audio_rate) {
                Ok(bus) => {
                    let tmp = std::env::temp_dir().join(format!(
                        "j2v_mix_{}_{}.wav",
                        std::process::id(),
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0)
                    ));
                    match write_stereo_f32_wav(&tmp, &bus, audio_rate) {
                        Ok(()) => Some(tmp),
                        Err(e) => {
                            eprintln!("Warning: failed to write audio mixdown: {}; rendering video-only.", e);
                            None
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Warning: audio mix failed ({}); rendering video-only.", e);
                    None
                }
            }
        }
    };

    if let Some(ref wav) = mix_wav {
        ffmpeg_cmd.arg("-i").arg(wav);
    }
    ffmpeg_cmd.arg("-map").arg("0:v");
    if mix_wav.is_some() {
        ffmpeg_cmd
            .arg("-map")
            .arg("1:a")
            .arg("-c:a")
            .arg(audio_codec)
            .arg("-b:a")
            .arg(audio_bitrate)
            .arg("-ar")
            .arg(audio_rate.to_string())
            .arg("-ac")
            .arg("2");
    }

    encoder_plan.apply_codec_args(&mut ffmpeg_cmd);
    let container_meta =
        j2v_encoder::ContainerMetadata::from_project_meta(&resolved_input.project.meta);
    container_meta.apply_to_cmd(&mut ffmpeg_cmd);

    let shader_diags = j2v_render::validate_project_shaders(&resolved_input.project, &resolved_input.base_dir);
    if !shader_diags.is_empty() {
        if let Some(wav) = mix_wav {
            let _ = std::fs::remove_file(&wav);
        }
        return tool_error(format!(
            "Shader compilation failed: {}",
            shader_diags.iter().map(|d| d.message.as_str()).collect::<Vec<_>>().join("; ")
        ));
    }

    let (mut ffmpeg, mut ffmpeg_stdin) = match crate::spawn_with_large_stdin_pipe(
        ffmpeg_cmd
            .arg("-shortest")
            .arg(&final_output)
            .stdout(Stdio::null())
            .stderr(Stdio::null()),
        4 * 1024 * 1024,
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(format!("Failed to spawn ffmpeg: {}", e)),
    };

    let ctx = match RenderContext::new(width as i32, height as i32) {
        Ok(c) => c,
        Err(e) => return tool_error(format!("Failed to initialize render context: {}", e)),
    };

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&resolved_input.project, base_dir);
    // Immutable from here on, so the render workers can share it.
    let shared_fonts = SharedFontRegistry::new(font_reg);
    let image_cache = ImageCache::with_base_dir(base_dir);
    let video_cache = VideoCache::with_decode_options(
        base_dir,
        VideoDecodeOptions::from_hwaccel(requested_hwaccel),
    );
    let lottie_cache = LottieCache::with_base_dir(base_dir);
    let svg_cache = SvgCache::with_base_dir(base_dir);
    let qr_cache = QrMatrixCache::new();
    let audio_cache = AudioCache::with_base_dir(base_dir);
    let math_cache = MathCache::new();

    let frame_dur = 1.0 / (resolved.fps as f64);
    let frame_times: Vec<f64> = (0..total_frames)
        .map(|frame_idx| frame_idx as f64 * frame_dur)
        .collect();

    let resources = RenderResources {
        fonts: &shared_fonts,
        images: &image_cache,
        videos: &video_cache,
        lotties: &lottie_cache,
        svgs: &svg_cache,
        qrs: &qr_cache,
        audios: &audio_cache,
        maths: &math_cache,
    };
    let chosen_threads = params
        .threads
        .unwrap_or_else(|| crate::default_render_threads(encoder_plan.used.is_hardware()))
        .min((total_frames as usize).max(1))
        .max(1);
    let render_options = ParallelRenderOptions {
        threads: chosen_threads,
        queue_depth: (chosen_threads * 2).max(4),
        pixel_format: if alpha {
            FramePixelFormat::Yuva420p
        } else if use_nv12 {
            FramePixelFormat::Nv12
        } else if use_yuv420p {
            FramePixelFormat::Yuv420p
        } else {
            FramePixelFormat::Rgba8888
        },
        ..Default::default()
    };

    let mut ffmpeg_stdin_c = ffmpeg_stdin;
    let render_result = render_frames_parallel(
        &resolved,
        &frame_times,
        &resources,
        width as i32,
        height as i32,
        &ctx.layout_cache,
        &ctx.paragraph_cache,
        &ctx.background_cache,
        &render_options,
        |_index, pixels| {
            ffmpeg_stdin_c
                .write_all(pixels)
                .map_err(|e| format!("Failed to stream frame to FFmpeg: {}", e))
        },
    );
    // Put the writer back so the pipe is closed exactly once.
    ffmpeg_stdin = ffmpeg_stdin_c;

    let stats = match render_result {
        Ok(s) => s,
        Err(e) => {
            drop(ffmpeg_stdin);
            let _ = ffmpeg.kill();
            let _ = ffmpeg.wait();
            return tool_error(format!("Render failed: {}", e));
        }
    };

    drop(ffmpeg_stdin);

    let status = match ffmpeg.wait() {
        Ok(s) => s,
        Err(e) => return tool_error(format!("FFmpeg process wait error: {}", e)),
    };

    if !stats.shader_errors.is_empty() {
        let _ = fs::remove_file(&final_output);
        if let Some(wav) = mix_wav {
            let _ = std::fs::remove_file(&wav);
        }
        return tool_error(stats.shader_errors.join("; "));
    }

    let total_elapsed = start.elapsed().as_secs_f64();
    let render_fps = (total_frames as f64) / total_elapsed;
    let had_audio = mix_wav.is_some();
    if let Some(wav) = mix_wav {
        let _ = std::fs::remove_file(&wav);
    }

    let prune_stats = if status.success()
        && resolved_input.tts_synthesis_ok
        && resolved_input.source_file.is_some()
    {
        let tts_manager = j2v_audio::TtsManager::with_config(
            &resolved_input.project,
            &resolved_input.base_dir,
            resolved_input.config_path.as_deref(),
        );
        let sidecar_keep: Option<std::collections::HashSet<PathBuf>> =
            if resolved_input.align_report.sidecars_verified {
                Some(
                    resolved_input
                        .align_report
                        .active_sidecars
                        .iter()
                        .cloned()
                        .collect(),
                )
            } else {
                None
            };
        tts_manager
            .prune_unused_for_project(&resolved_input.project, sidecar_keep.as_ref())
            .ok()
    } else {
        None
    };

    let decode_stats = video_cache.decode_stats();
    let payload = serde_json::json!({
        "success": status.success(),
        "output": final_output.to_string_lossy(),
        "totalFrames": total_frames,
        "durationSeconds": resolved.total_duration,
        "elapsedSeconds": total_elapsed,
        "renderFps": render_fps,
        "hasAudio": had_audio,
        "ttsPrunedWavs": prune_stats.map(|s| s.removed_wavs).unwrap_or(0),
        "ttsPrunedSidecars": prune_stats.map(|s| s.removed_sidecars).unwrap_or(0),
        "threads": render_options.threads,
        "encoderRequested": encoder_plan.requested.as_str(),
        "encoderUsed": encoder_plan.ffmpeg_name,
        "encoderFallbackReason": encoder_plan.fallback_reason,
        "qualityMode": encoder_plan.quality_mode.as_str(),
        "preset": encoder_plan.effective_preset,
        "crf": crf,
        "bitrate": bitrate,
        "decodeHwaccelRequested": decode_stats.requested.as_str(),
        "decodeHwaccelUsed": decode_stats.used,
        "decodeFallbackReason": decode_stats.fallback_reason,
    });

    if status.success() {
        tool_success(&payload)
    } else {
        CallToolResult::error(vec![ContentBlock::text(
            serde_json::to_string_pretty(&payload).unwrap(),
        )])
    }
}

fn registry_for_project_path(project_path: Option<&str>) -> j2v_audio::TtsRegistry {
    let base_dir = project_path
        .map(Path::new)
        .and_then(|p| p.parent());
    let tts_config = if let Some(path_str) = project_path {
        let path = PathBuf::from(path_str);
        if let Ok((proj, _)) = j2v_template::load_project_with_templates(&path) {
            proj.get_tts_config().cloned()
        } else {
            None
        }
    } else {
        None
    };

    let mut app_config = j2v_types::J2vConfig::load_resolved(base_dir, None);
    if let Some(cfg) = tts_config.as_ref() {
        app_config.merge_tts(cfg);
    }
    j2v_audio::TtsRegistry::from_config(app_config.get_tts_config())
}

pub fn handle_list_voices(params: ListVoicesParams) -> CallToolResult {
    let registry = registry_for_project_path(params.project_path.as_deref());
    let include_disabled = params.include_disabled.unwrap_or(false);
    let filter = j2v_audio::TtsVoiceFilter {
        service: params.service.clone(),
        model: params.model.clone(),
        language: params.language.clone(),
        gender: params.gender,
        query: params.query,
        include_disabled,
    };

    let voices = registry.list_voices(&filter);
    let models = registry.summarize_models_for_voices(&voices, include_disabled);
    let mut service_ids: Vec<&str> = voices.iter().map(|v| v.service.as_str()).collect();
    service_ids.sort_unstable();
    service_ids.dedup();
    let services: Vec<_> = registry
        .describe_services(filter.include_disabled)
        .into_iter()
        .filter(|s| service_ids.contains(&s.id.as_str()))
        .collect();
    let output = serde_json::json!({
        "language": params.language,
        "service": params.service,
        "model": params.model,
        "defaultModel": registry.default_model(),
        "voiceCount": voices.len(),
        "services": services,
        "models": models,
        "voices": voices,
    });
    tool_success(&output)
}

pub fn handle_list_languages(params: ListLanguagesParams) -> CallToolResult {
    let registry = registry_for_project_path(params.project_path.as_deref());
    let filter = j2v_audio::TtsLanguageFilter {
        query: params.query,
        include_disabled: params.include_disabled.unwrap_or(false),
    };

    let langs = registry.list_all_languages(&filter);
    let output = serde_json::json!({
        "defaultModel": registry.default_model(),
        "languageCount": langs.len(),
        "languages": langs.iter().map(|l| {
            serde_json::json!({
                "code": l.code,
                "name": l.name,
                "nativeName": l.native_name,
                "service": l.service,
                "model": l.model,
            })
        }).collect::<Vec<_>>()
    });
    tool_success(&output)
}

pub fn handle_list_audio_tags(params: ListAudioTagsParams) -> CallToolResult {
    let registry = registry_for_project_path(params.project_path.as_deref());
    let filter = j2v_audio::TtsAudioTagFilter {
        service: params.service,
        model: params.model,
        category: params.category,
        query: params.query,
        include_disabled: params.include_disabled.unwrap_or(false),
    };

    let models = registry.list_audio_tags(&filter);
    let output = serde_json::json!({
        "defaultModel": registry.default_model(),
        "modelCount": models.len(),
        "models": models,
    });
    tool_success(&output)
}

// --- Embedded Docs (single-source agent knowledge) ---

pub fn handle_fetch_photo(params: FetchPhotoParams) -> CallToolResult {
    let out = params
        .output_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".j2v/assets"));
    match crate::commands::assets::fetch_photo_to_dir(
        &params.query,
        params.limit.unwrap_or(1),
        &out,
        false,
    ) {
        Ok(v) => tool_success(&v),
        Err(e) => tool_error(e),
    }
}

pub fn handle_preview_voice(params: PreviewVoiceParams) -> CallToolResult {
    let out = params
        .output_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".j2v"));
    match crate::commands::assets::preview_voice_to_dir(
        &params.text,
        params.lang.as_deref().unwrap_or("en"),
        params.model.as_deref(),
        params.voice.as_deref(),
        params.pace.unwrap_or(1.0),
        params.pitch.unwrap_or(0.0),
        params.project_path.as_deref().map(Path::new),
        &out,
        None,
    ) {
        Ok(v) => tool_success(&v),
        Err(e) => tool_error(e),
    }
}

pub fn handle_suggest_music(params: SuggestMusicParams) -> CallToolResult {
    if params.list.unwrap_or(false) {
        let rows: Vec<serde_json::Value> = crate::commands::assets::all_moods()
            .iter()
            .map(|m| {
                serde_json::json!({
                    "mood": m.mood, "genres": m.genres,
                    "volume": m.volume,
                    "ducking": { "depth": m.depth, "attack": m.attack, "release": m.release },
                })
            })
            .collect();
        return tool_success(&serde_json::json!({ "moods": rows }));
    }
    let out = params
        .output_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".j2v/assets"));
    match crate::commands::assets::music_to_dir(
        params.mood.as_deref().unwrap_or("explainer"),
        &out,
        false,
    ) {
        Ok(v) => tool_success(&v),
        Err(e) => tool_error(e),
    }
}

pub fn handle_list_docs(params: ListDocsParams) -> CallToolResult {
    let docs = j2v_docs::list_docs(params.audience.as_deref());
    let output = serde_json::json!({
        "docsVersion": j2v_docs::docs_version(),
        "count": docs.len(),
        "docs": docs.iter().map(|d| {
            serde_json::json!({
                "id": d.id,
                "title": d.title,
                "path": d.path,
                "audience": d.audience,
                "tokensEst": d.tokens_est,
            })
        }).collect::<Vec<_>>(),
    });
    tool_success(&output)
}

pub fn handle_get_doc(params: GetDocParams) -> CallToolResult {
    match j2v_docs::get_doc(&params.id, params.section.as_deref(), params.max_chars) {
        Ok((doc, body, truncated)) => tool_success(&serde_json::json!({
            "id": doc.id,
            "title": doc.title,
            "path": doc.path,
            "audience": doc.audience,
            "tokensEst": doc.tokens_est,
            "truncated": truncated,
            "body": body,
        })),
        Err(e) => tool_error(e),
    }
}

pub fn handle_search_docs(params: SearchDocsParams) -> CallToolResult {
    let top_k = params.top_k.unwrap_or(5);
    let hits = j2v_docs::search_docs(&params.query, top_k);
    tool_success(&serde_json::json!({
        "query": params.query,
        "count": hits.len(),
        "hits": hits.iter().map(|h| {
            serde_json::json!({
                "id": h.id,
                "title": h.title,
                "path": h.path,
                "section": h.section,
                "score": (h.score * 100.0).round() / 100.0,
                "excerpt": h.excerpt,
            })
        }).collect::<Vec<_>>(),
    }))
}

pub fn handle_list_nodes(params: ListNodesParams) -> CallToolResult {
    let nodes = j2v_docs::list_nodes(params.query.as_deref());
    tool_success(&serde_json::json!({
        "count": nodes.len(),
        "nodes": nodes.iter().map(|d| {
            serde_json::json!({
                "name": d.id.rsplit('/').next().unwrap_or(&d.id),
                "id": d.id,
                "title": d.title,
                "tokensEst": d.tokens_est,
            })
        }).collect::<Vec<_>>(),
    }))
}

pub fn handle_get_node(params: GetNodeParams) -> CallToolResult {
    match j2v_docs::get_node(&params.name, params.max_chars) {
        Ok((doc, body, truncated)) => tool_success(&serde_json::json!({
            "name": doc.id.rsplit('/').next().unwrap_or(&doc.id),
            "id": doc.id,
            "title": doc.title,
            "tokensEst": doc.tokens_est,
            "truncated": truncated,
            "body": body,
        })),
        Err(e) => tool_error(e),
    }
}

pub fn handle_list_styles() -> CallToolResult {
    let sections = j2v_docs::list_style_sections();
    tool_success(&serde_json::json!({
        "count": sections.len(),
        "sections": sections.iter().map(|s| {
            serde_json::json!({ "heading": s.heading, "preview": s.preview })
        }).collect::<Vec<_>>(),
    }))
}

pub fn handle_search_styles(params: SearchStylesParams) -> CallToolResult {
    let top_k = params.top_k.unwrap_or(5);
    let hits = j2v_docs::search_styles(&params.query, top_k);
    tool_success(&serde_json::json!({
        "query": params.query,
        "count": hits.len(),
        "hits": hits.iter().map(|h| {
            serde_json::json!({
                "section": h.id,
                "id": h.id,
                "title": h.title,
                "path": h.path,
                "score": (h.score * 100.0).round() / 100.0,
                "excerpt": h.excerpt,
            })
        }).collect::<Vec<_>>(),
    }))
}

pub fn handle_get_project_schema(params: GetProjectSchemaParams) -> CallToolResult {
    let spec = j2v_types::get_project_spec(params.section.as_deref());
    tool_success(&spec)
}

pub fn handle_list_templates(params: ListTemplatesParams) -> CallToolResult {
    let base_dir = params.project_path.as_deref().map(|p| {
        let path = Path::new(p);
        if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        }
    });

    let engine = j2v_template::create_engine();
    let all = j2v_template::TemplateRegistry::discover_all(base_dir, &engine);
    let search_dirs = j2v_template::standard_template_search_dirs(base_dir);
    let counts = j2v_template::category_counts(&all);

    let filter = params
        .category
        .as_deref()
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty());
    let templates: Vec<&j2v_template::TemplateDiscoveryInfo> = match filter.as_deref() {
        Some(f) => all.iter().filter(|t| t.category == f).collect(),
        None => all.iter().collect(),
    };

    tool_success(&serde_json::json!({
        "count": templates.len(),
        "category": filter,
        "categories": counts.iter().map(|(n, c)| serde_json::json!({
            "name": n,
            "description": j2v_template::category_description(n),
            "count": c
        })).collect::<Vec<_>>(),
        "searchPaths": search_dirs.iter().map(|(p, k)| serde_json::json!({
            "path": p.display().to_string(),
            "source": k.to_string(),
            "exists": p.is_dir()
        })).collect::<Vec<_>>(),
        "templates": templates
    }))
}

pub fn handle_search_templates(params: SearchTemplatesParams) -> CallToolResult {
    let base_dir = params.project_path.as_deref().map(|p| {
        let path = Path::new(p);
        if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        }
    });

    let limit = params.limit.unwrap_or(20);
    let engine = j2v_template::create_engine();
    let mut hits = j2v_template::TemplateRegistry::search(&params.query, base_dir, &engine);
    if hits.len() > limit {
        hits.truncate(limit);
    }

    tool_success(&serde_json::json!({
        "query": params.query,
        "count": hits.len(),
        "hits": hits
    }))
}

pub fn handle_get_template(params: GetTemplateParams) -> CallToolResult {
    let base_dir = params.project_path.as_deref().map(|p| {
        let path = Path::new(p);
        if path.is_file() {
            path.parent().unwrap_or(path)
        } else {
            path
        }
    });

    let engine = j2v_template::create_engine();
    match j2v_template::TemplateRegistry::find_info(&params.tag, base_dir, &engine) {
        Some(info) => tool_success(&serde_json::json!(info)),
        None => {
            let all = j2v_template::TemplateRegistry::discover_all(base_dir, &engine);
            let tag_names: Vec<&str> = all.iter().map(|t| t.tag.as_str()).collect();
            let suggestion = j2v_template::error::best_match(&params.tag, &tag_names, 3);
            tool_error(&format!(
                "Template '{}' not found.{}",
                params.tag,
                suggestion.map(|s| format!(" Did you mean '{}'?", s)).unwrap_or_default()
            ))
        }
    }
}

// --- Procedural UI sound effects (`attrs.sfx` on `audio` nodes) ---

pub fn handle_list_sfx() -> CallToolResult {
    tool_success(&serde_json::json!({
        "count": j2v_types::SFX_CATALOG.len(),
        "usage": "{\"tag\": \"audio\", \"attrs\": {\"sfx\": \"whoosh\"}} — triggers on start/word anchors like any audio node; audition with `j2v sfx preview <name>` or the `preview_sfx` tool.",
        "effects": j2v_types::SFX_CATALOG.iter().map(|info| serde_json::json!({
            "name": info.name,
            "aliases": info.aliases,
            "description": info.description,
            "defaultDuration": info.default_duration,
            "tags": info.tags,
        })).collect::<Vec<_>>(),
    }))
}

/// Synthesize one procedural SFX to a WAV file and return its path + metadata.
/// Never returns binary blobs — the caller reads the file from disk.
pub fn handle_preview_sfx(params: PreviewSfxParams) -> CallToolResult {
    let out = params.output_path.map(std::path::PathBuf::from);
    match crate::commands::sfx::synthesize_to_wav(&params.name, params.pitch, params.duration, out) {
        Ok(v) => tool_success(&v),
        Err(e) => tool_error(e),
    }
}

// --- Built-in icon system ---

pub fn handle_list_icon_sets() -> CallToolResult {
    let total = j2v_icons::total_icons();
    let sets: Vec<serde_json::Value> = j2v_icons::sets()
        .iter()
        .map(|m| {
            serde_json::json!({
                "set": m.id,
                "title": m.title,
                "icons": j2v_icons::count(m.id, None),
                "variants": m.variants,
                "defaultVariant": m.default_variant,
                "license": m.license,
                "style": if m.id == "simple" || m.id == "material" { "fill" } else { "stroke" },
                "searchHint": format!("search_icons({{query:'terminal', set:'{}'}})", m.id),
            })
        })
        .collect();
    tool_success(&serde_json::json!({ "totalIcons": total, "sets": sets }))
}

fn icon_snippet(icon: &j2v_icons::Icon, color: Option<&str>, stroke_width: Option<f32>) -> serde_json::Value {
    let mut attrs = serde_json::Map::new();
    attrs.insert("set".to_string(), serde_json::Value::String(icon.set.to_string()));
    attrs.insert("name".to_string(), serde_json::Value::String(icon.name.to_string()));
    attrs.insert("variant".to_string(), serde_json::Value::String(icon.variant.to_string()));
    if let Some(c) = color {
        attrs.insert("color".to_string(), serde_json::Value::String(c.to_string()));
    }
    if let Some(sw) = stroke_width {
        attrs.insert(
            "strokeWidth".to_string(),
            serde_json::Number::from_f64(sw as f64)
                .map(serde_json::Value::Number)
                .unwrap_or(serde_json::Value::String(sw.to_string())),
        );
    }
    serde_json::json!({ "tag": "icon", "attrs": attrs })
}

pub fn handle_search_icons(params: SearchIconsParams) -> CallToolResult {
    let query = params.query.as_deref().unwrap_or("");
    let limit = params.limit.unwrap_or(20).clamp(1, 100);
    let offset = params.offset.unwrap_or(0);
    let include_snippet = params.include_snippet.unwrap_or(true);
    let hits = j2v_icons::search(query, params.set.as_deref(), params.variant.as_deref(), limit, offset);
    // Total matches uncapped (search() clamps pages to 100; empty queries use exact counts).
    let total = if query.trim().is_empty() {
        match params.set.as_deref() {
            Some(s) => j2v_icons::count(s, params.variant.as_deref()),
            None => j2v_icons::total_icons(),
        }
    } else {
        j2v_icons::search(query, params.set.as_deref(), params.variant.as_deref(), 100, 0).len()
    };
    let icons: Vec<serde_json::Value> = hits
        .iter()
        .map(|h| {
            let mut v = serde_json::json!({
                "set": h.icon.set,
                "name": h.icon.name,
                "variant": h.icon.variant,
                "score": h.score,
            });
            if let Some(a) = h.matched_alias {
                v["matchedAlias"] = serde_json::Value::String(a.to_string());
            }
            if include_snippet {
                v["snippet"] = icon_snippet(&h.icon, None, None);
            }
            v
        })
        .collect();
    tool_success(&serde_json::json!({
        "query": query,
        "count": icons.len(),
        "totalMatches": total,
        "offset": offset,
        "icons": icons,
    }))
}

pub fn handle_get_icon(params: GetIconParams) -> CallToolResult {
    let format = params.format.as_deref().unwrap_or("both");
    if !["svg", "node", "both"].contains(&format) {
        return tool_error(format!("Invalid format \"{format}\". Use 'svg', 'node', or 'both'."));
    }
    let icon = match j2v_icons::get(&params.set, &params.name, params.variant.as_deref()) {
        Ok(i) => i,
        Err(e) => return tool_error(e.to_string()),
    };
    let color_raw = params.color.as_deref().unwrap_or("#FFFFFF");
    // Resolve the "brand" keyword against the pack's official hex (the render
    // path does this in icon_node::resolve_color; j2v_icons::svg is literal).
    let color = if color_raw.eq_ignore_ascii_case("brand") {
        match icon.brand_hex {
            Some(hex) => hex.to_string(),
            None => {
                return tool_error(format!(
                    "Icon \"{}:{}\" has no brand color; set color explicitly.",
                    icon.set, icon.name
                ))
            }
        }
    } else {
        color_raw.to_string()
    };
    let svg_text = j2v_icons::svg(&icon, &color, params.stroke_width);
    let mut payload = serde_json::json!({
        "set": icon.set,
        "name": icon.name,
        "variant": icon.variant,
        "viewBox": icon.view_box,
        "style": if matches!(icon.style, j2v_icons::IconStyle::Fill) { "fill" } else { "stroke" },
        "usage": format!("<icon set=\"{}\" name=\"{}\" />", icon.set, icon.name),
    });
    if let Some(hex) = icon.brand_hex {
        payload["brandHex"] = serde_json::Value::String(hex.to_string());
    }
    if format != "node" {
        payload["svg"] = serde_json::Value::String(svg_text.clone());
    }
    if format != "svg" {
        payload["node"] = icon_snippet(&icon, params.color.as_deref(), params.stroke_width);
    }
    tool_success(&payload)
}

pub fn handle_preview_icons(params: PreviewIconsParams) -> CallToolResult {
    let limit = params.limit.unwrap_or(24).clamp(1, 96);
    let columns = params.columns.unwrap_or(6).clamp(1, 12);
    let cell = params.size.unwrap_or(64).clamp(64, 256);
    let color = params.color.as_deref().unwrap_or("#E2E8F0").to_string();
    let background = params.background.as_deref().unwrap_or("#0B1220").to_string();

    // Resolve item list.
    let mut items: Vec<j2v_render::IconSheetItem> = Vec::new();
    if let Some(list) = params.icons.as_deref() {
        let variant_opt = params.variant.as_deref().filter(|v| !v.trim().is_empty());
        for entry in list.iter().take(limit) {
            let entry = entry.trim();
            if entry.is_empty() {
                continue;
            }
            let (prefix_set, rest) = j2v_icons::split_set_prefix(entry);
            let (set, name): (String, String) = match prefix_set {
                Some(s) => (s.to_string(), rest.trim().to_string()),
                None => {
                    if let Some(colon) = entry.find(':') {
                        (entry[..colon].trim().to_string(), entry[colon + 1..].trim().to_string())
                    } else if let Some(default_set) = params.set.as_deref() {
                        (default_set.to_string(), entry.to_string())
                    } else {
                        // Bare name: resolve across all sets (first hit wins).
                        let mut found: Option<(String, String)> = None;
                        for m in j2v_icons::sets() {
                            if let Ok(icon) = j2v_icons::get(m.id, entry, variant_opt) {
                                found = Some((icon.set.to_string(), icon.name.to_string()));
                                break;
                            }
                        }
                        match found {
                            Some(pair) => pair,
                            None => continue,
                        }
                    }
                }
            };
            if set.is_empty() || name.is_empty() {
                continue;
            }
            if let Ok(icon) = j2v_icons::get(&set, &name, variant_opt) {
                if color.trim().eq_ignore_ascii_case("brand") && icon.brand_hex.is_none() {
                    continue;
                }
                items.push(j2v_render::IconSheetItem {
                    set: icon.set.to_string(),
                    name: icon.name.to_string(),
                    variant: icon.variant.to_string(),
                });
            }
        }
    } else if let Some(query) = params.query.as_deref() {
        let hits = j2v_icons::search(query, params.set.as_deref(), params.variant.as_deref(), limit, 0);
        let brand_only = color.trim().eq_ignore_ascii_case("brand");
        for h in hits {
            if brand_only && h.icon.brand_hex.is_none() {
                continue;
            }
            items.push(j2v_render::IconSheetItem {
                set: h.icon.set.to_string(),
                name: h.icon.name.to_string(),
                variant: h.icon.variant.to_string(),
            });
        }
    } else {
        return tool_error("Provide either 'query' or 'icons'.".to_string());
    }

    if items.is_empty() {
        return tool_error("No icons matched. Try a different query or check set:name spelling.".to_string());
    }

    let opts = j2v_render::IconSheetOptions {
        columns,
        cell,
        gap: 12,
        pad: 20,
        color: color.clone(),
        background: background.clone(),
        labels: true,
    };
    let svg_cache = SvgCache::new();
    let png = match j2v_render::render_icon_sheet(&items, &opts, &svg_cache) {
        Ok(p) => p,
        Err(e) => return tool_error(e),
    };

    let default_output = PathBuf::from(".j2v/icons-preview.png");
    let final_output = params.output.as_ref().map(PathBuf::from).unwrap_or(default_output);
    if let Some(parent) = final_output.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    if let Err(e) = fs::write(&final_output, &png) {
        return tool_error(format!("Failed to write {}: {e}", final_output.display()));
    }

    let payload = serde_json::json!({
        "success": true,
        "outputPath": final_output.to_string_lossy(),
        "count": items.len(),
        "columns": columns,
        "cellSize": cell,
        "bytes": png.len(),
    });
    let mut blocks = vec![ContentBlock::text(
        serde_json::to_string_pretty(&payload).unwrap(),
    )];
    if params.return_image.unwrap_or(true) {
        use base64::Engine;
        let b64 = base64::prelude::BASE64_STANDARD.encode(&png);
        blocks.push(ContentBlock::image(b64, "image/png"));
    }
    CallToolResult::success(blocks)
}

/// Runs a workspace-jailed Rhai automation script strictly contained inside `workspace_root`.
pub fn handle_run_rhai_in_workspace(
    workspace_root: &Path,
    params: RunRhaiParams,
) -> CallToolResult {
    let effective_root = match params.workspace.as_deref().map(str::trim) {
        None | Some("") | Some(".") => workspace_root.to_path_buf(),
        Some(sub) => match j2v_types::join_contained(workspace_root, sub) {
            Some(p) if p.is_dir() => p,
            Some(p) => {
                return tool_error(format!(
                    "Workspace subdirectory '{}' ({:?}) does not exist or is not a directory",
                    sub, p
                ));
            }
            None => {
                return tool_error(format!(
                    "Workspace subdirectory '{}' escapes the configured workspace root",
                    sub
                ));
            }
        },
    };

    let mut config = j2v_agent_script::RunRhaiConfig::default();
    if let Some(ms) = params.timeout_ms {
        let clamped = ms.clamp(100, 30_000);
        config.timeout = std::time::Duration::from_millis(clamped);
    }

    match j2v_agent_script::run_rhai(&effective_root, &params.script, params.args.as_ref(), &config) {
        Ok(out) => tool_success(&serde_json::to_value(&out).unwrap()),
        Err(e) => tool_error(e.to_string()),
    }
}

/// Runs `handle_run_rhai_in_workspace` jailed to the process current working directory.
pub fn handle_run_rhai(params: RunRhaiParams) -> CallToolResult {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    handle_run_rhai_in_workspace(&cwd, params)
}


