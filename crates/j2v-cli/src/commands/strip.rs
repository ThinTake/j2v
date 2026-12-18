use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use j2v_audio::AudioCache;
use j2v_render::{
    compose_contact_sheet, default_strip_columns, render_project_frame, FontRegistry, ImageCache,
    LottieCache, MathCache, QrMatrixCache, RenderContext, StripFrameItem, StripLabelStyle,
    StripOptions, SvgCache, VideoCache,
};
use j2v_types::validate_project_value;

use crate::time_selector::resolve_strip_times;

pub struct StripArgs<'a> {
    pub project_path: &'a Path,
    pub count: Option<usize>,
    pub every: Option<&'a str>,
    pub times: Option<&'a str>,
    pub scene: Option<&'a str>,
    pub scenes: Option<&'a [String]>,
    pub frames_per_scene: Option<usize>,
    pub scenes_per_sheet: Option<usize>,
    pub from: Option<&'a str>,
    pub to: Option<&'a str>,
    pub columns: Option<usize>,
    pub thumb_width: Option<u32>,
    pub gap: Option<u32>,
    pub pad: Option<u32>,
    pub label_style: &'a str,
    pub output_path: Option<&'a PathBuf>,
    pub json: bool,
    pub align_mode: Option<String>,
    pub config: Option<&'a PathBuf>,
}

/// Single rendered QA contact sheet page produced in batched multi-scene strip mode.
pub struct RenderedStripSheet {
    pub output_path: PathBuf,
    pub sheet_index: usize,
    pub scenes: Vec<String>,
    pub frame_count: usize,
    pub columns: usize,
    pub rows: usize,
    pub bytes: usize,
    pub png_bytes: Vec<u8>,
}

pub fn parse_label_style(raw: &str) -> StripLabelStyle {
    match raw.to_lowercase().as_str() {
        "badge" => StripLabelStyle::Badge,
        "none" => StripLabelStyle::None,
        _ => StripLabelStyle::Bar,
    }
}

fn paginated_sheet_path(base: &Path, page_idx: usize, total_pages: usize) -> PathBuf {
    if total_pages <= 1 {
        return base.to_path_buf();
    }
    let stem = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("strip");
    let ext = base
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png");
    let parent = base.parent().unwrap_or_else(|| Path::new(""));
    parent.join(format!("{}-{:02}.{}", stem, page_idx + 1, ext))
}

enum BatchedStripError {
    Message(String),
    Shader(Vec<String>),
}

/// Renders batched multi-scene paginated QA contact sheets while reusing a single
/// loaded/baked project, RenderContext, FontRegistry, and asset caches.
#[allow(clippy::too_many_arguments)]
pub fn execute_batched_scene_strips(
    resolved: &j2v_timeline::ResolvedProject,
    project: &j2v_types::Project,
    base_dir: &Path,
    scene_groups: &[(usize, String, Vec<crate::time_selector::ResolvedTime>)],
    columns: Option<usize>,
    thumb_width: u32,
    gap: u32,
    pad: u32,
    label_style: StripLabelStyle,
    scenes_per_sheet: Option<usize>,
    output_base: &Path,
) -> Result<Vec<RenderedStripSheet>, String> {
    execute_batched_scene_strips_inner(
        resolved,
        project,
        base_dir,
        scene_groups,
        columns,
        thumb_width,
        gap,
        pad,
        label_style,
        scenes_per_sheet,
        output_base,
    )
    .map_err(|e| match e {
        BatchedStripError::Message(msg) => msg,
        BatchedStripError::Shader(errs) => errs.join("; "),
    })
}

#[allow(clippy::too_many_arguments)]
fn execute_batched_scene_strips_inner(
    resolved: &j2v_timeline::ResolvedProject,
    project: &j2v_types::Project,
    base_dir: &Path,
    scene_groups: &[(usize, String, Vec<crate::time_selector::ResolvedTime>)],
    columns: Option<usize>,
    thumb_width: u32,
    gap: u32,
    pad: u32,
    label_style: StripLabelStyle,
    scenes_per_sheet: Option<usize>,
    output_base: &Path,
) -> Result<Vec<RenderedStripSheet>, BatchedStripError> {
    if scene_groups.is_empty() {
        return Err(BatchedStripError::Message(
            "No scenes matched batched strip selection".to_string(),
        ));
    }

    let mut ctx = RenderContext::new(resolved.width as i32, resolved.height as i32)
        .map_err(|e| BatchedStripError::Message(format!("Failed to initialize render context: {}", e)))?;

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(project, base_dir);
    let image_cache = ImageCache::with_base_dir(base_dir);
    let video_cache = VideoCache::with_base_dir(base_dir);
    let lottie_cache = LottieCache::with_base_dir(base_dir);
    let svg_cache = SvgCache::with_base_dir(base_dir);
    let qr_cache = QrMatrixCache::new();
    let audio_cache = AudioCache::with_base_dir(base_dir);
    let math_cache = MathCache::new();

    let per_sheet = scenes_per_sheet
        .unwrap_or(scene_groups.len())
        .max(1);
    let chunks: Vec<_> = scene_groups.chunks(per_sheet).collect();
    let total_pages = chunks.len();
    let buffer_size = (resolved.width * resolved.height * 4) as usize;
    let mut sheets: Vec<RenderedStripSheet> = Vec::with_capacity(total_pages);

    for (page_idx, chunk) in chunks.iter().enumerate() {
        let mut sheet_items = Vec::new();
        let mut sheet_scenes = Vec::with_capacity(chunk.len());
        let max_per_scene = chunk.iter().map(|(_, _, t)| t.len()).max().unwrap_or(1).max(1);

        for (sc_idx, sc_id, times) in *chunk {
            sheet_scenes.push(sc_id.clone());
            for st in times {
                render_project_frame(
                    resolved,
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
                let mut rgba = vec![0u8; buffer_size];
                ctx.extract_pixels(&mut rgba).map_err(|e| {
                    BatchedStripError::Message(format!(
                        "Failed to extract pixels for scene '{}' at {:.2}s: {}",
                        sc_id, st.seconds, e
                    ))
                })?;
                let card_idx = sheet_items.len();
                sheet_items.push(StripFrameItem {
                    rgba_bytes: rgba,
                    width: resolved.width,
                    height: resolved.height,
                    seconds: st.seconds,
                    frame: st.frame,
                    index: card_idx,
                    scene_id: Some(format!("{:03}:{}", sc_idx + 1, sc_id)),
                });
            }
        }

        let runtime_shader_errors = ctx.take_shader_errors();
        if !runtime_shader_errors.is_empty() {
            for prev in &sheets {
                let _ = fs::remove_file(&prev.output_path);
            }
            return Err(BatchedStripError::Shader(runtime_shader_errors));
        }

        let cols = columns.unwrap_or(max_per_scene).max(1);
        let rows = (sheet_items.len() + cols - 1) / cols;
        let opts = StripOptions {
            columns: cols,
            thumb_width,
            gap,
            pad,
            label_style,
        };
        let png_bytes = compose_contact_sheet(&sheet_items, &opts).map_err(|e| {
            BatchedStripError::Message(format!("Failed to compose QA sheet {}: {}", page_idx + 1, e))
        })?;
        let out_path = paginated_sheet_path(output_base, page_idx, total_pages);
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                let _ = fs::create_dir_all(parent);
            }
        }
        fs::write(&out_path, &png_bytes).map_err(|e| {
            BatchedStripError::Message(format!("Failed to write QA sheet {:?}: {}", out_path, e))
        })?;

        sheets.push(RenderedStripSheet {
            output_path: out_path,
            sheet_index: page_idx + 1,
            scenes: sheet_scenes,
            frame_count: sheet_items.len(),
            columns: cols,
            rows,
            bytes: png_bytes.len(),
            png_bytes,
        });
    }

    Ok(sheets)
}

pub fn run_strip_command(args: StripArgs) {
    let start = Instant::now();

    if !args.project_path.exists() {
        if args.json {
            println!(
                "{}",
                serde_json::json!({
                    "success": false,
                    "error": format!("Project file not found: {:?}", args.project_path)
                })
            );
        } else {
            eprintln!("\n\x1b[1;31m✕ Project file not found: {:?}\x1b[0m\n", args.project_path);
        }
        std::process::exit(1);
    }

    // Pre-validate project
    let raw_str = match fs::read_to_string(args.project_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read project file: {}", e);
            std::process::exit(1);
        }
    };

    let pre_report = if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_str) {
        // Template-aware pre-validation on the expanded tree (custom tags
        // expanded, `={{ }}` hoisted), so plain `strip` runs agree with
        // `j2v validate`. Uses the same align overrides as the load below
        // so `@word:` timing agreement holds end to end.
        let mut pre_align = j2v_audio::AlignOverrides::from_env();
        if args.align_mode.is_some() {
            pre_align.mode = args.align_mode.clone();
        }
        if let Some(c) = args.config {
            pre_align.config_path = Some(c.clone());
        }
        let tree = match crate::project_load::prepare_validation_tree_from_value_with_options(
            &val,
            j2v_types::project_base_dir(args.project_path),
            None,
            args.scenes,
        ) {
            Ok(t) => t,
            Err(e) => {
                if args.json {
                    println!("{}", serde_json::json!({ "success": false, "error": e }));
                } else {
                    eprintln!("\n\x1b[1;31m✕ Invalid strip scene selection: {}\x1b[0m\n", e);
                }
                std::process::exit(1);
            }
        };
        let mut report = crate::project_load::merge_validation_report(
            validate_project_value(&tree.target),
            &tree,
            j2v_types::project_base_dir(args.project_path),
            &pre_align,
        );
        crate::project_load::remap_report_scene_indices(&mut report, &tree);
        if !report.success {
            if args.json {
                println!(
                    "{}",
                    serde_json::json!({
                        "success": false,
                        "error": "Project validation failed",
                        "validation": report
                    })
                );
            } else {
                eprintln!("\n\x1b[1;31m✕ Project validation failed ({} issue{}):\x1b[0m", report.total_issues(), if report.total_issues() == 1 { "" } else { "s" });
                for err in &report.errors {
                    eprintln!("  \x1b[31m•\x1b[0m [{}] {}", err.path, err.message);
                }
                println!();
            }
            std::process::exit(1);
        }
        Some(report)
    } else {
        None
    };

    let mut align = j2v_audio::AlignOverrides::from_env();
    if args.align_mode.is_some() {
        align.mode = args.align_mode.clone();
    }
    if let Some(c) = args.config {
        align.config_path = Some(c.clone());
    }
    let loaded = match crate::project_load::load_resolve_and_bake_with_align(
        args.project_path,
        None,
        args.json,
        &align,
    ) {
        Ok(l) => l,
        Err(e) => {
            if args.json {
                println!("{}", serde_json::json!({ "success": false, "error": e }));
            } else {
                eprintln!("\n\x1b[1;31m✕ Project loading failed: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };
    let resolved = loaded.resolved;

    let default_output = PathBuf::from("strip.png");
    let final_output = args.output_path.unwrap_or(&default_output);
    let base_dir = j2v_types::project_base_dir(args.project_path);
    let shader_diags = j2v_render::validate_project_shaders(&loaded.project, base_dir);
    if !shader_diags.is_empty() {
        crate::project_load::emit_shader_errors_and_exit(args.json, &shader_diags);
    }
    let default_thumb_w = if resolved.width >= resolved.height { 720 } else { 420 };
    let thumb_w = args.thumb_width.unwrap_or(default_thumb_w);
    let style = parse_label_style(args.label_style);
    let warnings: Vec<j2v_types::ValidationError> = pre_report
        .map(|r| r.warnings)
        .unwrap_or_default();

    if args.scenes.is_some() || args.frames_per_scene.is_some() || args.scenes_per_sheet.is_some() {
        let scene_specs = args
            .scenes
            .map(|s| s.to_vec())
            .unwrap_or_else(|| vec!["all".to_string()]);
        let fps_count = args.frames_per_scene.unwrap_or(3);
        let scene_groups = match crate::time_selector::resolve_scene_strip_times(
            &resolved,
            &scene_specs,
            fps_count,
        ) {
            Ok(g) => g,
            Err(e) => {
                if args.json {
                    println!("{}", serde_json::json!({ "success": false, "error": e }));
                } else {
                    eprintln!("\n\x1b[1;31m✕ Invalid batched strip configuration: {}\x1b[0m\n", e);
                }
                std::process::exit(1);
            }
        };
        let sheets = match execute_batched_scene_strips_inner(
            &resolved,
            &loaded.project,
            base_dir,
            &scene_groups,
            args.columns,
            thumb_w,
            args.gap.unwrap_or(12),
            args.pad.unwrap_or(20),
            style,
            args.scenes_per_sheet,
            final_output,
        ) {
            Ok(s) => s,
            Err(BatchedStripError::Shader(errs)) => {
                let runtime_diags = crate::project_load::runtime_shader_diagnostics(errs);
                crate::project_load::emit_shader_errors_and_exit(args.json, &runtime_diags);
            }
            Err(BatchedStripError::Message(e)) => {
                if args.json {
                    println!("{}", serde_json::json!({ "success": false, "error": e }));
                } else {
                    eprintln!("\n\x1b[1;31m✕ {}\x1b[0m\n", e);
                }
                std::process::exit(1);
            }
        };

        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        let total_frames: usize = sheets.iter().map(|s| s.frame_count).sum();
        if args.json {
            let sheets_json: Vec<serde_json::Value> = sheets
                .iter()
                .map(|s| {
                    serde_json::json!({
                        "sheetIndex": s.sheet_index,
                        "outputPath": s.output_path,
                        "scenes": s.scenes,
                        "frameCount": s.frame_count,
                        "columns": s.columns,
                        "rows": s.rows,
                        "bytes": s.bytes,
                    })
                })
                .collect();
            let mut resp = serde_json::json!({
                "success": true,
                "batched": true,
                "outputPath": sheets[0].output_path,
                "sheetCount": sheets.len(),
                "sceneCount": scene_groups.len(),
                "totalFrames": total_frames,
                "thumbWidth": thumb_w,
                "sheets": sheets_json,
                "renderTimeMs": elapsed,
            });
            if !warnings.is_empty() {
                resp["warnings"] = serde_json::to_value(&warnings).unwrap();
            }
            println!("{}", resp);
        } else {
            println!(
                "\x1b[1;32m✓ Generated {} QA contact sheet(s) covering {} scene(s) ({} frames)\x1b[0m",
                sheets.len(),
                scene_groups.len(),
                total_frames
            );
            for s in &sheets {
                println!(
                    "\x1b[36m  Sheet {}: {:?} ({} scenes, {} frames, {:.1} KB)\x1b[0m",
                    s.sheet_index,
                    s.output_path,
                    s.scenes.len(),
                    s.frame_count,
                    s.bytes as f64 / 1024.0
                );
            }
            println!("\x1b[90m  Rendered in {:.2}ms\x1b[0m\n", elapsed);
        }
        return;
    }

    // Sample strip timestamps
    let sample_times = match resolve_strip_times(
        &resolved,
        args.times,
        args.every,
        args.count,
        args.from,
        args.to,
        args.scene,
    ) {
        Ok(times) => times,
        Err(e) => {
            if args.json {
                println!("{}", serde_json::json!({ "success": false, "error": e }));
            } else {
                eprintln!("\n\x1b[1;31m✕ Invalid strip configuration: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };

    // Initialize render context
    let mut ctx = match RenderContext::new(resolved.width as i32, resolved.height as i32) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to initialize render context: {}", e);
            std::process::exit(1);
        }
    };

    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&loaded.project, base_dir);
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
        let mut rgba = vec![0u8; buffer_size];
        if let Err(e) = ctx.extract_pixels(&mut rgba) {
            eprintln!("Failed to extract pixels for frame at {:.2}s: {}", st.seconds, e);
            std::process::exit(1);
        }

        frame_items.push(StripFrameItem {
            rgba_bytes: rgba,
            width: resolved.width,
            height: resolved.height,
            seconds: st.seconds,
            frame: st.frame,
            index: idx,
            scene_id: st.scene_id.clone(),
        });
    }

    let cols = args
        .columns
        .unwrap_or_else(|| default_strip_columns(frame_items.len()));

    let opts = StripOptions {
        columns: cols,
        thumb_width: thumb_w,
        gap: args.gap.unwrap_or(12),
        pad: args.pad.unwrap_or(20),
        label_style: style,
    };

    let png_bytes = match compose_contact_sheet(&frame_items, &opts) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("Failed to compose contact sheet: {}", e);
            std::process::exit(1);
        }
    };

    let runtime_shader_errors = ctx.take_shader_errors();
    if !runtime_shader_errors.is_empty() {
        let runtime_diags =
            crate::project_load::runtime_shader_diagnostics(runtime_shader_errors);
        crate::project_load::emit_shader_errors_and_exit(args.json, &runtime_diags);
    }

    // Ensure parent dir exists
    if let Some(parent) = final_output.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if let Err(e) = fs::write(final_output, &png_bytes) {
        eprintln!("Failed to write contact sheet {:?}: {}", final_output, e);
        std::process::exit(1);
    }

    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    let file_size = png_bytes.len();

    if args.json {
        let rows = (frame_items.len() + cols - 1) / cols;
        let mut resp = serde_json::json!({
            "success": true,
            "outputPath": final_output,
            "frameCount": frame_items.len(),
            "columns": cols,
            "rows": rows,
            "thumbWidth": opts.thumb_width,
            "bytes": file_size,
            "times": sample_times.iter().map(|s| s.seconds).collect::<Vec<_>>(),
            "renderTimeMs": elapsed
        });
        if !warnings.is_empty() {
            resp["warnings"] = serde_json::to_value(&warnings).unwrap();
        }
        println!("{}", resp);
    } else {
        println!(
            "\x1b[1;32m✓ Contact sheet generated with {} frames ({} columns)\x1b[0m",
            frame_items.len(),
            cols
        );
        println!(
            "\x1b[36m  File: {:?} ({:.1} KB)\x1b[0m",
            final_output,
            file_size as f64 / 1024.0
        );
        if !warnings.is_empty() {
            println!("\x1b[33m  Warnings ({}):\x1b[0m", warnings.len());
            for w in &warnings {
                let id_suffix = match &w.node_id {
                    Some(id) if !id.trim().is_empty() => format!(" (#{})", id.trim()),
                    _ => String::new(),
                };
                println!("  \x1b[33m•\x1b[0m [{}{}] {}", w.path, id_suffix, w.message);
            }
        }
        println!("\x1b[90m  Rendered in {:.2}ms\x1b[0m\n", elapsed);
    }
}
