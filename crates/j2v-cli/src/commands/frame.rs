use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use image::{imageops::FilterType, ImageBuffer, ImageFormat, Rgba};
use j2v_audio::AudioCache;
use j2v_render::{
    render_project_frame, FontRegistry, ImageCache, LottieCache, MathCache, QrMatrixCache,
    RenderContext, SvgCache, VideoCache,
};
use j2v_types::validate_project_value;

use crate::time_selector::parse_time_selector;

pub struct FrameArgs<'a> {
    pub project_path: &'a Path,
    pub time: &'a str,
    pub scene: Option<&'a str>,
    pub output_path: Option<&'a PathBuf>,
    pub width: Option<u32>,
    pub format: &'a str,
    pub quality: Option<u8>,
    pub json: bool,
    pub align_mode: Option<String>,
    pub config: Option<&'a PathBuf>,
    pub inspect_overlay: bool,
}

pub fn run_frame_command(args: FrameArgs) {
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

    // Load and pre-validate raw JSON
    let raw_str = match fs::read_to_string(args.project_path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Failed to read project file: {}", e);
            std::process::exit(1);
        }
    };

    let pre_report = if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_str) {
        // Template-aware pre-validation on the expanded tree (custom tags
        // expanded, `={{ }}` hoisted), so plain `frame` runs agree with
        // `j2v validate`. Uses the same align overrides as the load below
        // so `@word:` timing agreement holds end to end.
        let mut pre_align = j2v_audio::AlignOverrides::from_env();
        if args.align_mode.is_some() {
            pre_align.mode = args.align_mode.clone();
        }
        if let Some(c) = args.config {
            pre_align.config_path = Some(c.clone());
        }
        let tree = crate::project_load::prepare_validation_tree_from_value(
            &val,
            args.project_path.parent().unwrap_or_else(|| Path::new(".")),
        );
        let report = crate::project_load::merge_validation_report(
            validate_project_value(&tree.target),
            &tree,
            args.project_path.parent().unwrap_or_else(|| Path::new(".")),
            &pre_align,
        );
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
            eprintln!("Project loading error: {}", e);
            std::process::exit(1);
        }
    };
    let resolved = loaded.resolved;

    // Resolve time selector
    let resolved_time = match parse_time_selector(args.time, &resolved, args.scene) {
        Ok(t) => t,
        Err(e) => {
            if args.json {
                println!("{}", serde_json::json!({ "success": false, "error": e }));
            } else {
                eprintln!("\n\x1b[1;31m✕ Invalid time selector: {}\x1b[0m\n", e);
            }
            std::process::exit(1);
        }
    };

    let target_time = resolved_time.seconds;

    // Determine output file path
    let ext = match args.format.to_lowercase().as_str() {
        "jpg" | "jpeg" => "jpeg",
        "webp" => "webp",
        _ => "png",
    };

    let default_output = PathBuf::from(format!(
        "frame_{:.2}s.{}",
        target_time, ext
    ));

    let final_output = args.output_path.unwrap_or(&default_output);

    // Initialize render context
    let mut ctx = match RenderContext::new(resolved.width as i32, resolved.height as i32) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Failed to initialize render context: {}", e);
            std::process::exit(1);
        }
    };

    let base_dir = args.project_path.parent().unwrap_or_else(|| Path::new("."));
    let mut font_reg = FontRegistry::new();
    font_reg.load_project_fonts(&loaded.project, base_dir);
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

    let inspect_report = if args.inspect_overlay {
        j2v_render::render_inspect_overlay(
            ctx.surface.canvas(),
            &resolved,
            target_time,
            &ctx.layout_cache,
            &font_reg,
        );
        Some(j2v_render::collect_frame_inspect_info(
            &resolved,
            target_time,
            &ctx.layout_cache,
            &font_reg,
        ))
    } else {
        None
    };

    let buffer_size = (resolved.width * resolved.height * 4) as usize;
    let mut rgba_buffer = vec![0u8; buffer_size];
    if let Err(e) = ctx.extract_pixels(&mut rgba_buffer) {
        eprintln!("Failed to extract surface pixels: {}", e);
        std::process::exit(1);
    }

    let mut img_buf: ImageBuffer<Rgba<u8>, Vec<u8>> = match ImageBuffer::from_raw(
        resolved.width,
        resolved.height,
        rgba_buffer,
    ) {
        Some(b) => b,
        None => {
            eprintln!("Failed to construct ImageBuffer from pixel bytes");
            std::process::exit(1);
        }
    };

    // Scale if custom width is requested
    let (final_w, final_h) = if let Some(target_w) = args.width {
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

    // Ensure parent dir exists
    if let Some(parent) = final_output.parent() {
        let _ = fs::create_dir_all(parent);
    }

    // Save image with format
    let save_res = match ext {
        "jpeg" => {
            let rgb = image::DynamicImage::ImageRgba8(img_buf).to_rgb8();
            rgb.save_with_format(final_output, ImageFormat::Jpeg)
        }
        "webp" => {
            img_buf.save_with_format(final_output, ImageFormat::WebP)
        }
        _ => {
            img_buf.save_with_format(final_output, ImageFormat::Png)
        }
    };

    if let Err(e) = save_res {
        eprintln!("Failed to save output frame {:?}: {}", final_output, e);
        std::process::exit(1);
    }

    let file_bytes = fs::metadata(final_output).map(|m| m.len()).unwrap_or(0);
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;

    let warnings: Vec<j2v_types::ValidationError> = pre_report
        .map(|r| r.warnings)
        .unwrap_or_default();

    if args.json {
        let mut resp = serde_json::json!({
            "success": true,
            "outputPath": final_output,
            "time": target_time,
            "frame": resolved_time.frame,
            "width": final_w,
            "height": final_h,
            "format": ext,
            "bytes": file_bytes,
            "scene": resolved_time.scene_id,
            "renderTimeMs": elapsed
        });
        if !warnings.is_empty() {
            resp["warnings"] = serde_json::to_value(&warnings).unwrap();
        }
        if let Some(ref report) = inspect_report {
            resp["inspect"] = serde_json::to_value(report).unwrap();
        }
        println!("{}", resp);
    } else {
        println!(
            "\x1b[1;32m✓ Frame captured at {}\x1b[0m",
            resolved_time.label
        );
        if let Some(sc_id) = &resolved_time.scene_id {
            println!("\x1b[36m  Scene:    {}\x1b[0m", sc_id);
        }
        println!(
            "\x1b[36m  File:     {:?} ({}x{}, {:.1} KB)\x1b[0m",
            final_output,
            final_w,
            final_h,
            file_bytes as f64 / 1024.0
        );
        if let Some(ref report) = inspect_report {
            println!("\x1b[35m  Inspector: {} active nodes tracked (Overlay rendered)\x1b[0m", report.nodes.len());
            for n in &report.nodes {
                let id_str = n.id.as_deref().unwrap_or("-");
                let kind = if n.is_3d { " [3D]" } else { "" };
                println!("  \x1b[35m•\x1b[0m <{}> #{} {} bounds=[{:.0}, {:.0}, {:.0}x{:.0}]", n.tag, id_str, kind, n.bounds[0], n.bounds[1], n.bounds[2], n.bounds[3]);
            }
        }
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
