//! `j2v images` — render a static / motion-frozen multi-image project.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use j2v_types::{ImageOutputFormat, LoweredImageJob};

pub struct ImagesArgs<'a> {
    pub project_path: &'a Path,
    pub output: Option<&'a Path>,
    pub only: Option<&'a str>,
    pub format: Option<&'a str>,
    pub quality: Option<u8>,
    pub scale: Option<f32>,
    pub width: Option<u32>,
    pub inspect_overlay: bool,
    pub json: bool,
    pub config: Option<&'a Path>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageOutputInput {
    pub id: String,
    pub index: usize,
    pub format: ImageOutputFormat,
    pub output_override: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedImageFile {
    pub id: String,
    pub index: usize,
    pub path: PathBuf,
    pub format: ImageOutputFormat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageOutputPlan {
    pub output_dir: PathBuf,
    pub single_file: bool,
    pub files: Vec<PlannedImageFile>,
}

pub fn parse_image_format_arg(raw: &str) -> Result<ImageOutputFormat, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "png" => Ok(ImageOutputFormat::Png),
        "jpg" | "jpeg" => Ok(ImageOutputFormat::Jpeg),
        "webp" => Ok(ImageOutputFormat::Webp),
        other => Err(format!(
            "Invalid image format '{}'. Expected png, jpeg (jpg), or webp.",
            other
        )),
    }
}

pub fn infer_format_from_extension(path: &Path) -> Option<ImageOutputFormat> {
    let ext = path.extension().and_then(|e| e.to_str())?.to_ascii_lowercase();
    match ext.as_str() {
        "png" => Some(ImageOutputFormat::Png),
        "jpg" | "jpeg" => Some(ImageOutputFormat::Jpeg),
        "webp" => Some(ImageOutputFormat::Webp),
        _ => None,
    }
}

/// Filesystem-safe default filename stub derived from an image id.
pub fn sanitize_image_id(id: &str, index: usize) -> String {
    let mut out = String::with_capacity(id.len());
    for ch in id.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_').to_string();
    if trimmed.is_empty() {
        format!("image-{}", index + 1)
    } else {
        trimmed
    }
}

/// Resolves every selected image's output path.
///
/// - Single image + `-o` ending in `.png`/`.jpg`/`.jpeg`/`.webp`: write directly
///   to that file.
/// - Otherwise `-o` (default `.j2v/images`) is a directory: use
///   `join_contained(dir, output_override)` or `<dir>/<sanitized_id>.<ext>`.
pub fn plan_image_outputs(
    images: &[ImageOutputInput],
    output_arg: Option<&Path>,
    format_override: Option<ImageOutputFormat>,
) -> Result<ImageOutputPlan, String> {
    if images.is_empty() {
        return Err("No images selected to render".to_string());
    }
    let requested = output_arg.unwrap_or_else(|| Path::new(".j2v/images"));

    if images.len() == 1 {
        if let Some(ext_format) = infer_format_from_extension(requested) {
            let image = &images[0];
            let format = format_override.unwrap_or(ext_format);
            let output_dir = requested
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            return Ok(ImageOutputPlan {
                output_dir,
                single_file: true,
                files: vec![PlannedImageFile {
                    id: image.id.clone(),
                    index: image.index,
                    path: requested.to_path_buf(),
                    format,
                }],
            });
        }
    }

    let out_dir = requested.to_path_buf();
    if out_dir.exists() && !out_dir.is_dir() {
        return Err(format!(
            "Output path '{}' exists and is not a directory",
            out_dir.display()
        ));
    }
    fs::create_dir_all(&out_dir).map_err(|e| {
        format!(
            "Failed to create output directory '{}': {}",
            out_dir.display(),
            e
        )
    })?;

    let mut files = Vec::with_capacity(images.len());
    let mut used_paths: HashSet<PathBuf> = HashSet::new();
    for image in images {
        let format = format_override.unwrap_or(image.format);
        let path = if let Some(rel) = image.output_override.as_deref() {
            j2v_types::join_contained(&out_dir, rel).ok_or_else(|| {
                format!(
                    "Invalid output path '{}' for image '{}': path escapes the output directory",
                    rel, image.id
                )
            })?
        } else {
            let mut stem = sanitize_image_id(&image.id, image.index);
            let mut candidate = out_dir.join(format!("{}.{}", stem, format.extension()));
            if used_paths.contains(&candidate) {
                stem = format!("{}-{}", stem, image.index + 1);
                candidate = out_dir.join(format!("{}.{}", stem, format.extension()));
            }
            candidate
        };
        used_paths.insert(path.clone());
        files.push(PlannedImageFile {
            id: image.id.clone(),
            index: image.index,
            path,
            format,
        });
    }
    Ok(ImageOutputPlan {
        output_dir: out_dir,
        single_file: false,
        files,
    })
}

fn emit_failure(json: bool, message: &str) -> ! {
    if json {
        println!(
            "{}",
            serde_json::json!({
                "success": false,
                "error": message
            })
        );
    } else {
        eprintln!("\x1b[1;31m✕ {}\x1b[0m", message);
    }
    std::process::exit(1);
}

pub fn run_images_command(args: ImagesArgs) {
    let started = Instant::now();
    if !args.project_path.exists() {
        emit_failure(
            args.json,
            &format!("Project file not found: {:?}", args.project_path),
        );
    }

    let raw = match fs::read_to_string(args.project_path) {
        Ok(s) => s,
        Err(e) => emit_failure(args.json, &format!("Failed to read project file: {}", e)),
    };
    let val: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => emit_failure(args.json, &format!("Invalid JSON: {}", e)),
    };
    if val.get("images").is_none() {
        emit_failure(
            args.json,
            &format!(
                "Project {:?} has no 'images' array; not an image project",
                args.project_path
            ),
        );
    }

    let base_dir = j2v_types::project_base_dir(args.project_path);
    let main_file = crate::project_load::main_file_label(args.project_path);
    let mut align = j2v_audio::AlignOverrides::from_env();
    if let Some(cfg) = args.config {
        align.config_path = Some(cfg.to_path_buf());
    }
    let tree = crate::project_load::prepare_validation_tree_from_value_with_files(
        &val,
        base_dir,
        main_file.as_deref(),
    );
    let report = crate::project_load::merge_validation_report(
        j2v_types::validate_project_value(&tree.target),
        &tree,
        base_dir,
        &align,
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
            eprintln!(
                "\n\x1b[1;31m✕ Project validation failed ({} issue{}):\x1b[0m",
                report.errors.len(),
                if report.errors.len() == 1 { "" } else { "s" }
            );
            for err in &report.errors {
                eprintln!("  \x1b[31m•\x1b[0m [{}] {}", err.path, err.message);
            }
            println!();
        }
        std::process::exit(1);
    }
    let warnings_value =
        serde_json::to_value(&report.warnings).unwrap_or_else(|_| serde_json::json!([]));

    let target_json = match serde_json::to_string(&tree.target) {
        Ok(s) => s,
        Err(e) => emit_failure(args.json, &format!("Failed to serialize expanded project: {}", e)),
    };
    let image_project =
        match j2v_types::parse_image_project_json_with_base_dir(&target_json, base_dir) {
            Ok(p) => p,
            Err(e) => emit_failure(args.json, &format!("Image project parse error: {}", e)),
        };

    let all_jobs = image_project.into_single_frame_projects();
    if all_jobs.is_empty() {
        emit_failure(args.json, "Image project contains no images to render");
    }

    let selected_indices = if let Some(only) = args.only {
        let ids: Vec<Option<&str>> = all_jobs.iter().map(|j| Some(j.id.as_str())).collect();
        let tokens: Vec<String> = only
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if tokens.is_empty() {
            emit_failure(args.json, "--only cannot be empty");
        }
        match crate::project_load::resolve_scene_selection(&ids, &tokens) {
            Ok(indices) => indices,
            Err(e) => emit_failure(args.json, &format!("Image selection error: {}", e)),
        }
    } else {
        (0..all_jobs.len()).collect()
    };

    let mut all_slots: Vec<Option<LoweredImageJob>> =
        all_jobs.into_iter().map(Some).collect();
    let mut selected = Vec::with_capacity(selected_indices.len());
    for idx in selected_indices {
        if let Some(job) = all_slots.get_mut(idx).and_then(Option::take) {
            selected.push(job);
        }
    }
    if selected.is_empty() {
        emit_failure(args.json, "No images selected to render");
    }

    let explicit_format = match args.format {
        Some(f) => match parse_image_format_arg(f) {
            Ok(fmt) => Some(fmt),
            Err(e) => emit_failure(args.json, &e),
        },
        None => None,
    };
    let single_ext_format = if selected.len() == 1 {
        args.output.and_then(infer_format_from_extension)
    } else {
        None
    };
    let format_override = explicit_format.or(single_ext_format);
    if args.width == Some(0) {
        emit_failure(args.json, "--width must be greater than zero");
    }

    let inputs: Vec<ImageOutputInput> = selected
        .iter()
        .map(|job| ImageOutputInput {
            id: job.id.clone(),
            index: job.index,
            format: format_override.unwrap_or(job.format),
            output_override: job.output_override.clone(),
        })
        .collect();
    let plan = match plan_image_outputs(&inputs, args.output, format_override) {
        Ok(p) => p,
        Err(e) => emit_failure(args.json, &e),
    };

    let shader_diags = j2v_render::validate_image_jobs_shaders(&selected, base_dir);
    if !shader_diags.is_empty() {
        crate::project_load::emit_shader_errors_and_exit(args.json, &shader_diags);
    }

    let options = j2v_render::ImageRenderOptions {
        format_override,
        quality_override: args.quality,
        scale_override: args.scale,
        width_override: args.width,
        inspect_overlay: args.inspect_overlay,
    };
    let rendered = match j2v_render::render_image_jobs(selected, &options, base_dir) {
        Ok(r) => r,
        Err(e) => emit_failure(args.json, &e),
    };
    let runtime_shader_errors: Vec<String> = rendered
        .iter()
        .flat_map(|output| output.shader_errors.iter().cloned())
        .collect();
    if !runtime_shader_errors.is_empty() {
        let runtime_diags =
            crate::project_load::runtime_shader_diagnostics(runtime_shader_errors);
        crate::project_load::emit_shader_errors_and_exit(args.json, &runtime_diags);
    }
    if rendered.len() != plan.files.len() {
        emit_failure(
            args.json,
            "Internal error: rendered image count does not match planned output paths",
        );
    }

    for (output, planned) in rendered.iter().zip(plan.files.iter()) {
        if let Some(parent) = planned.path.parent() {
            if !parent.as_os_str().is_empty() {
                if let Err(e) = fs::create_dir_all(parent) {
                    emit_failure(
                        args.json,
                        &format!(
                            "Failed to create output directory '{}': {}",
                            parent.display(),
                            e
                        ),
                    );
                }
            }
        }
        if let Err(e) = fs::write(&planned.path, &output.bytes) {
            emit_failure(
                args.json,
                &format!("Failed to write '{}': {}", planned.path.display(), e),
            );
        }
    }

    let total_render_time_ms = started.elapsed().as_secs_f64() * 1000.0;
    if args.json {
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
        let response = serde_json::json!({
            "success": true,
            "count": rendered.len(),
            "outputDir": plan.output_dir.to_string_lossy(),
            "images": images_json,
            "warnings": warnings_value,
            "totalRenderTimeMs": total_render_time_ms,
        });
        println!("{}", response);
    } else {
        println!(
            "\x1b[1;32m✓ Rendered {} image(s) in {:.1}ms\x1b[0m",
            rendered.len(),
            total_render_time_ms
        );
        for (output, planned) in rendered.iter().zip(plan.files.iter()) {
            println!(
                "\x1b[36m  • {:<24} {}x{} ({}) {:.1} KB  {:.1}ms  -> {}\x1b[0m",
                output.id,
                output.width,
                output.height,
                output.format.extension(),
                output.bytes.len() as f64 / 1024.0,
                output.render_time_ms,
                planned.path.display()
            );
        }
        if !report.warnings.is_empty() {
            println!("\x1b[1;33m  Warnings ({}):\x1b[0m", report.warnings.len());
            for w in &report.warnings {
                println!("  \x1b[33m•\x1b[0m [{}] {}", w.path, w.message);
            }
        }
        println!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(id: &str, index: usize, format: ImageOutputFormat) -> ImageOutputInput {
        ImageOutputInput {
            id: id.to_string(),
            index,
            format,
            output_override: None,
        }
    }

    #[test]
    fn single_image_file_output_is_written_directly_and_infers_format() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("card.webp");
        let plan =
            plan_image_outputs(&[input("hero", 0, ImageOutputFormat::Png)], Some(&out), None)
                .unwrap();
        assert!(plan.single_file);
        assert_eq!(plan.files.len(), 1);
        assert_eq!(plan.files[0].path, out);
        assert_eq!(plan.files[0].format, ImageOutputFormat::Webp);
        assert_eq!(plan.output_dir, dir.path());
    }

    #[test]
    fn multi_image_output_uses_directory_and_sanitizes_ids() {
        let dir = tempfile::tempdir().unwrap();
        let out_dir = dir.path().join("renders");
        let images = vec![
            input("hero/card", 0, ImageOutputFormat::Png),
            input("og-banner", 1, ImageOutputFormat::Webp),
        ];
        let plan = plan_image_outputs(&images, Some(&out_dir), None).unwrap();
        assert!(!plan.single_file);
        assert_eq!(plan.files[0].path, out_dir.join("hero_card.png"));
        assert_eq!(plan.files[1].path, out_dir.join("og-banner.webp"));
    }

    #[test]
    fn output_override_rejects_path_traversal_and_allows_contained_files() {
        let dir = tempfile::tempdir().unwrap();
        let out_dir = dir.path().join("renders");
        let mut bad = input("bad", 0, ImageOutputFormat::Png);
        bad.output_override = Some("../escape.png".to_string());
        let err = plan_image_outputs(&[bad], Some(&out_dir), None).unwrap_err();
        assert!(err.contains("escape"), "got {}", err);

        let mut nested = input("good", 0, ImageOutputFormat::Png);
        nested.output_override = Some("nested/card.png".to_string());
        let plan = plan_image_outputs(&[nested], Some(&out_dir), None).unwrap();
        assert_eq!(plan.files[0].path, out_dir.join("nested").join("card.png"));
    }

    #[test]
    fn single_image_directory_output_uses_default_filename_and_format_override() {
        let dir = tempfile::tempdir().unwrap();
        let out_dir = dir.path().join("out");
        let plan = plan_image_outputs(
            &[input("Card 01!", 0, ImageOutputFormat::Png)],
            Some(&out_dir),
            Some(ImageOutputFormat::Jpeg),
        )
        .unwrap();
        assert!(!plan.single_file);
        assert_eq!(plan.files[0].path, out_dir.join("Card_01.jpg"));
        assert_eq!(plan.files[0].format, ImageOutputFormat::Jpeg);
    }
}
