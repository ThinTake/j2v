use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use image::{imageops::FilterType, ImageBuffer, ImageFormat, Rgba};
use j2v_audio::{collect_audio_segments, mix_segments, write_stereo_f32_wav, AudioCache};
use j2v_encoder::{plan_video_encoder, VideoEncodeRequest, VideoEncoderKind};
use j2v_render::{
    compose_contact_sheet, default_strip_columns, render_frames_parallel, render_project_frame,
    FontRegistry, FramePixelFormat, HwAccelMode, ImageCache, LottieCache, MathCache,
    ParallelRenderOptions, QrMatrixCache, RenderContext, RenderResources, SharedFontRegistry,
    StripFrameItem, StripLabelStyle, StripOptions, SvgCache, VideoCache, VideoDecodeOptions,
};
use j2v_timeline::resolve_project;
use j2v_types::{
    parse_project_json_with_base_dir, validate_project_value, Project, RawProject, SceneItem,
    SceneReference,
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
        let base_dir = path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."));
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
    j2v_template::bake_resolved_project(&mut resolved, &audio_cache)
        .map_err(|e| e.to_string())?;
    Ok(resolved)
}

/// Helper to resolve full parsed Project structure (template-aware:
/// custom tags are expanded before typed parsing).
pub fn resolve_project_input(
    project: Option<&serde_json::Value>,
    project_path: Option<&str>,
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

    Ok(ResolvedProjectInput {
        raw_value,
        project: parsed_project,
        base_dir,
        source_file,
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
    let (val, base_dir, _source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    // Template-aware path: bundle, check usage, expand, then validate.
    let engine = j2v_template::create_engine();
    let mut template_issues = Vec::new();
    let mut target = val.clone();
    let mut expanded_ok = false;
    let mut registry_tags: Vec<String> = Vec::new();
    if let Ok(bundled) = j2v_types::bundle_project_value(&val, &base_dir) {
        target = bundled;
        let explicit: std::collections::HashMap<String, j2v_types::TemplateSource> = target
            .get("templates")
            .and_then(|t| serde_json::from_value(t.clone()).ok())
            .unwrap_or_default();
        match j2v_template::TemplateRegistry::load(&engine, &explicit, &base_dir) {
            Ok(registry) => {
                registry_tags = registry.tags();
                template_issues.extend(j2v_template::check_template_usage(&target, &registry));
                let mut expanded = target.clone();
                match j2v_template::expander::expand_project_value(
                    &mut expanded,
                    &registry,
                    &engine,
                    &Default::default(),
                    &base_dir,
                ) {
                    Ok(stats) => {
                        for w in stats.warnings {
                            template_issues.push(j2v_types::ValidationError {
                                path: w.at,
                                message: w.message,
                                severity: j2v_types::ValidationSeverity::Warning,
                                suggestion: w.suggestion,
                                scene: None,
                                scene_index: None,
                                node_id: None,
                                node_tag: None,
                            });
                        }
                        target = expanded;
                        expanded_ok = true;
                    }
                    Err(e) => {
                        let owned = matches!(
                            e.code(),
                            "template-missing-prop"
                                | "template-prop-type"
                                | "template-unknown-prop"
                                | "template-unknown-slot"
                        );
                        if !owned {
                            template_issues.push(e.to_validation_error());
                        }
                    }
                }
            }
            Err(e) => template_issues.push(e.to_validation_error()),
        }
    }

    let mut report = validate_project_value(&target);
    if !expanded_ok && !registry_tags.is_empty() {
        report.warnings.retain(|w| {
            if !w.message.starts_with("Unknown node tag") {
                return true;
            }
            match &w.node_tag {
                Some(t) => !registry_tags.iter().any(|k| k == t),
                None => true,
            }
        });
    }
    for issue in template_issues {
        match issue.severity {
            j2v_types::ValidationSeverity::Error => {
                report.errors.push(issue);
                report.success = false;
            }
            j2v_types::ValidationSeverity::Warning => report.warnings.push(issue),
        }
    }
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

    tool_success(&payload)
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

    let payload = serde_json::json!({
        "success": true,
        "outputPath": final_output.to_string_lossy(),
        "time": target_time,
        "frame": resolved_time.frame,
        "width": final_w,
        "height": final_h,
        "format": ext,
        "bytes": file_size,
    });

    tool_success(&payload)
}

pub fn handle_capture_strip(params: CaptureStripParams) -> CallToolResult {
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

    let cols = params.columns.unwrap_or_else(|| {
        default_strip_columns(frame_items.len())
    });

    let default_thumb_w = if resolved.width >= resolved.height { 720 } else { 420 };
    let thumb_w = params.thumb_width.unwrap_or(default_thumb_w);

    let label_style = match params.label_style.as_deref().unwrap_or("bar").to_lowercase().as_str() {
        "badge" => StripLabelStyle::Badge,
        "none" => StripLabelStyle::None,
        _ => StripLabelStyle::Bar,
    };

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

    let payload = serde_json::json!({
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

    tool_success(&payload)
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
    let mut resolved_input = match resolve_project_input(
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

    // Synthesize uncached narrator nodes before timeline resolution
    let tts_manager = j2v_audio::TtsManager::new(&resolved_input.project, &resolved_input.base_dir);
    if let Err(e) = tts_manager.synthesize_project(&mut resolved_input.project) {
        eprintln!("[j2v-mcp] Warning: TTS synthesis encountered an issue: {}; proceeding with estimated narrator durations.", e);
    }

    // Word-level alignment (no-op scan when no `@word:` refs exist).
    if let Err(e) = j2v_audio::ensure_word_timings(
        &mut resolved_input.project,
        &resolved_input.base_dir,
        &j2v_audio::AlignOverrides::from_env(),
    ) {
        return tool_error(format!("Word-timing alignment error: {}", e));
    }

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
    // Planar 4:2:0 keeps the colour conversion on the render workers and
    // cuts the pipe payload from 4 to 1.5 bytes per pixel. Odd frame sizes
    // cannot be expressed in 4:2:0 and fall back to RGBA. The alpha path
    // needs the format that carries the alpha channel (YUVA).
    let use_yuv420p = !alpha
        && width.is_multiple_of(2)
        && height.is_multiple_of(2)
        && std::env::var("J2V_PIXEL_FORMAT").as_deref() != Ok("rgba");
    let input_pix_fmt = if alpha {
        "yuva420p"
    } else if use_yuv420p {
        "yuv420p"
    } else {
        "rgba"
    };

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
        if segments.is_empty() {
            None
        } else {
            for seg in &segments {
                // A video with no audio track is normal and stays silent;
                // only real load/decode failures warn.
                if let Err(e) = audio_cache.probe_audio(&seg.src) {
                    eprintln!(
                        "Warning: audio source '{}' could not be decoded ({}); skipping at {:.2}s.",
                        seg.src, e, seg.global_start
                    );
                }
            }
            match mix_segments(&segments, &audio_cache, resolved.total_duration, audio_rate) {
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

    let mut ffmpeg = match ffmpeg_cmd
        .arg("-shortest")
        .arg(&final_output)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(proc) => proc,
        Err(e) => return tool_error(format!("Failed to spawn ffmpeg: {}", e)),
    };

    let mut ffmpeg_stdin = match ffmpeg.stdin.take() {
        Some(pipe) => pipe,
        None => return tool_error("Failed to open FFmpeg stdin pipe"),
    };
    // A 64 KB pipe makes the encoder and renderer ping-pong in tiny chunks;
    // a 1080p YUV frame is ~3 MB.
    crate::enlarge_pipe_buffer(&ffmpeg_stdin, 1024 * 1024);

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
    let render_options = ParallelRenderOptions {
        // Half of the logical CPUs: hyper-threads do not help much for
        // memory-bound rasterisation, and the encoder needs the rest.
        // Never spawn more workers than there are frames.
        threads: params
            .threads
            .unwrap_or_else(|| {
                std::thread::available_parallelism()
                    .map(|n| (n.get() / 2).max(1))
                    .unwrap_or(1)
            })
            .max(1)
            .min(total_frames as usize),
        pixel_format: if alpha {
            FramePixelFormat::Yuva420p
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

    if let Err(e) = render_result {
        drop(ffmpeg_stdin);
        let _ = ffmpeg.kill();
        let _ = ffmpeg.wait();
        return tool_error(format!("Render failed: {}", e));
    }

    drop(ffmpeg_stdin);

    let status = match ffmpeg.wait() {
        Ok(s) => s,
        Err(e) => return tool_error(format!("FFmpeg process wait error: {}", e)),
    };

    let total_elapsed = start.elapsed().as_secs_f64();
    let render_fps = (total_frames as f64) / total_elapsed;
    let had_audio = mix_wav.is_some();
    if let Some(wav) = mix_wav {
        let _ = std::fs::remove_file(&wav);
    }

    let decode_stats = video_cache.decode_stats();
    let payload = serde_json::json!({
        "success": status.success(),
        "output": final_output.to_string_lossy(),
        "totalFrames": total_frames,
        "durationSeconds": resolved.total_duration,
        "elapsedSeconds": total_elapsed,
        "renderFps": render_fps,
        "hasAudio": had_audio,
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

pub fn handle_bundle_project(params: BundleProjectParams) -> CallToolResult {
    let start = Instant::now();
    let (raw_val, base_dir, _source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(r) => r,
        Err(e) => return tool_error(e),
    };

    let bundled_val = match j2v_types::bundle_project_value(&raw_val, &base_dir) {
        Ok(v) => v,
        Err(e) => return tool_error(format!("Failed to bundle project: {}", e)),
    };

    let (mut expanded_bundled, _stats) = match j2v_template::expand_project_value_full(bundled_val, &base_dir) {
        Ok(res) => res,
        Err(e) => return tool_error(format!("Failed to expand bundled project: {}", e)),
    };
    if let Some(obj) = expanded_bundled.as_object_mut() {
        obj.remove("templates");
    }
    let bundled_val = expanded_bundled;

    let default_output = PathBuf::from("bundled.json");
    let target_output = params
        .output_path
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or(default_output);

    let json_str = match serde_json::to_string_pretty(&bundled_val) {
        Ok(s) => s,
        Err(e) => return tool_error(format!("Failed to serialize bundled project: {}", e)),
    };

    if let Some(parent) = target_output.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }

    if let Err(e) = fs::write(&target_output, &json_str) {
        return tool_error(format!("Failed to write bundled project to {:?}: {}", target_output, e));
    }

    let scene_count = bundled_val
        .get("scenes")
        .and_then(|s| s.as_array())
        .map(|a| a.len())
        .unwrap_or(0);

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let payload = serde_json::json!({
        "success": true,
        "outputPath": target_output.to_string_lossy(),
        "scenesCount": scene_count,
        "project": bundled_val,
        "elapsedMs": elapsed,
    });

    tool_success(&payload)
}

pub fn handle_split_project(params: SplitProjectParams) -> CallToolResult {
    let start = Instant::now();
    let (raw_val, base_dir, source_file) = match resolve_raw_value_and_dir(
        params.project.as_ref(),
        params.project_path.as_deref(),
    ) {
        Ok(res) => res,
        Err(e) => return tool_error(e),
    };

    let raw_project: RawProject = match serde_json::from_value(raw_val) {
        Ok(rp) => rp,
        Err(e) => return tool_error(format!("Failed to deserialize RawProject: {}", e)),
    };

    let scenes_dir_name = params.dir.as_deref().unwrap_or("scenes");
    let target_scenes_dir = base_dir.join(scenes_dir_name);
    if let Err(e) = fs::create_dir_all(&target_scenes_dir) {
        return tool_error(format!("Failed to create scenes directory {:?}: {}", target_scenes_dir, e));
    }

    let mut new_scenes = Vec::with_capacity(raw_project.scenes.len());
    let mut split_count = 0;

    for (idx, scene_item) in raw_project.scenes.into_iter().enumerate() {
        match scene_item {
            SceneItem::Inline(scene) => {
                let filename = format!("{:02}-{}.json", idx + 1, scene.id);
                let scene_path = target_scenes_dir.join(&filename);
                let scene_json = match serde_json::to_string_pretty(&scene) {
                    Ok(s) => s,
                    Err(e) => return tool_error(format!("Failed to serialize scene {}: {}", scene.id, e)),
                };
                if let Err(e) = fs::write(&scene_path, scene_json) {
                    return tool_error(format!("Failed to write scene file {:?}: {}", scene_path, e));
                }

                let rel_path = format!("{}/{}", scenes_dir_name, filename);
                new_scenes.push(SceneItem::Reference(SceneReference {
                    ref_path: rel_path,
                    id: None,
                    duration: None,
                    background: None,
                    transition: None,
                }));
                split_count += 1;
            }
            SceneItem::Reference(r) => {
                new_scenes.push(SceneItem::Reference(r));
            }
        }
    }

    let updated_project = RawProject {
        version: raw_project.version,
        meta: raw_project.meta,
        variables: raw_project.variables,
        fonts: raw_project.fonts,
        audio: raw_project.audio,
        outro: raw_project.outro,
        tts: raw_project.tts,
        scenes: new_scenes,
        overlays: raw_project.overlays,
        templates: raw_project.templates,
        styles: raw_project.styles,
    };

    let target_output = params
        .output_path
        .as_ref()
        .map(PathBuf::from)
        .or_else(|| source_file.clone())
        .unwrap_or_else(|| PathBuf::from("project.json"));

    let updated_json = match serde_json::to_string_pretty(&updated_project) {
        Ok(s) => s,
        Err(e) => return tool_error(format!("Failed to serialize updated project: {}", e)),
    };

    if let Err(e) = fs::write(&target_output, updated_json) {
        return tool_error(format!("Failed to write updated project to {:?}: {}", target_output, e));
    }

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let payload = serde_json::json!({
        "success": true,
        "splitCount": split_count,
        "targetDir": target_scenes_dir.to_string_lossy(),
        "outputPath": target_output.to_string_lossy(),
        "project": serde_json::to_value(&updated_project).unwrap(),
        "elapsedMs": elapsed,
    });

    tool_success(&payload)
}

pub fn handle_list_voices(params: ListVoicesParams) -> CallToolResult {
    let base_dir = params.project_path.as_deref().map(Path::new);
    let tts_config = if let Some(path_str) = params.project_path.as_deref() {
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
    let service = j2v_audio::RoutedTtsService::from_config(app_config.get_tts_config());
    let filter = j2v_audio::TtsVoiceFilter {
        gender: params.gender,
        model: params.model,
        query: params.query,
    };

    match service.list_voices_for_language(&params.language, &filter) {
        Ok((provider, voices)) => {
            let output = serde_json::json!({
                "language": params.language,
                "provider": {
                    "id": provider.id(),
                    "name": provider.name(),
                },
                "voiceCount": voices.len(),
                "voices": voices,
            });
            tool_success(&output)
        }
        Err(e) => tool_error(format!("Failed to list voices for language '{}': {}", params.language, e)),
    }
}

pub fn handle_list_languages(params: ListLanguagesParams) -> CallToolResult {
    let base_dir = params.project_path.as_deref().map(Path::new);
    let tts_config = if let Some(path_str) = params.project_path.as_deref() {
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
    let service = j2v_audio::RoutedTtsService::from_config(app_config.get_tts_config());
    let filter = j2v_audio::TtsLanguageFilter {
        query: params.query,
    };

    let langs = service.list_all_languages(&filter);
    let output = serde_json::json!({
        "defaultService": service.default_service(),
        "languageCount": langs.len(),
        "languages": langs.iter().map(|l| {
            serde_json::json!({
                "code": l.code,
                "name": l.name,
                "nativeName": l.native_name,
                "activeService": service.resolve_service_id(&l.code),
            })
        }).collect::<Vec<_>>()
    });
    tool_success(&output)
}

// --- Embedded Docs (single-source agent knowledge) ---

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

pub fn handle_get_config(params: GetConfigParams) -> CallToolResult {
    let base_dir = params.project_path.as_deref().map(Path::new);
    let resolved = j2v_types::J2vConfig::load_resolved(base_dir, None);
    let reveal = params.reveal.unwrap_or(false);

    if let Some(key) = params.key {
        let norm_key = match j2v_types::J2vConfig::normalize_key(&key) {
            Ok(k) => k,
            Err(e) => return tool_error(e.to_string()),
        };

        match resolved.get_value(&norm_key) {
            Some(v) => {
                let out = if crate::commands::config::is_secret_key(&norm_key) && !reveal {
                    crate::commands::config::mask_secret(&v)
                } else {
                    v
                };
                tool_success(&serde_json::json!({
                    "key": norm_key,
                    "value": out,
                }))
            }
            None => tool_success(&serde_json::json!({
                "key": norm_key,
                "value": serde_json::Value::Null,
            })),
        }
    } else {
        let mut val = match serde_json::to_value(&resolved) {
            Ok(v) => v,
            Err(e) => return tool_error(e.to_string()),
        };

        if !reveal {
            if let Some(obj) = val.as_object_mut() {
                if let Some(tts_obj) = obj.get_mut("tts").and_then(|t| t.as_object_mut()) {
                    if let Some(sarvam_obj) = tts_obj.get_mut("sarvam").and_then(|s| s.as_object_mut()) {
                        if let Some(k) = sarvam_obj.get("apiKey").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                            sarvam_obj.insert("apiKey".to_string(), serde_json::json!(crate::commands::config::mask_secret(&k)));
                        }
                    }
                }
                if let Some(align_obj) = obj.get_mut("align").and_then(|a| a.as_object_mut()) {
                    if let Some(k) = align_obj.get("apiKey").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                        align_obj.insert("apiKey".to_string(), serde_json::json!(crate::commands::config::mask_secret(&k)));
                    }
                }
            }
        }

        tool_success(&val)
    }
}

pub fn handle_set_config(params: SetConfigParams) -> CallToolResult {
    let target_path = if params.local.unwrap_or(false) {
        let dir = params
            .project_path
            .as_deref()
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
        j2v_types::J2vConfig::local_config_path(&dir)
    } else {
        match j2v_types::J2vConfig::global_config_path() {
            Some(p) => p,
            None => return tool_error("Unable to determine global configuration directory"),
        }
    };

    let mut cfg = if target_path.exists() {
        j2v_types::J2vConfig::from_file(&target_path).unwrap_or_default()
    } else {
        j2v_types::J2vConfig::default()
    };

    let norm_key = match j2v_types::J2vConfig::normalize_key(&params.key) {
        Ok(k) => k,
        Err(e) => return tool_error(e.to_string()),
    };

    if let Err(e) = cfg.set_value(&params.key, &params.value) {
        return tool_error(e.to_string());
    }

    if let Err(e) = cfg.to_file(&target_path) {
        return tool_error(format!("Failed to save config to '{}': {}", target_path.display(), e));
    }

    let display_val = if crate::commands::config::is_secret_key(&norm_key) {
        crate::commands::config::mask_secret(&params.value)
    } else {
        params.value
    };

    tool_success(&serde_json::json!({
        "success": true,
        "key": norm_key,
        "value": display_val,
        "path": target_path.display().to_string(),
    }))
}

