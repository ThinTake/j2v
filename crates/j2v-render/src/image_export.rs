//! Shared-cache batch rendering for static / motion-frozen image projects.
//!
//! Each `images[]` entry lowers (in `j2v-types`) to a standalone single-scene
//! [`j2v_types::Project`]. This module resolves those jobs, bakes frame
//! dynamics only up to an `at` selector's target frame, and rasterizes every
//! image with one shared set of font/asset caches and Skia encoders.

use std::path::Path;
use std::time::Instant;

use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use j2v_types::{ImageOutputFormat, ImageSampleSpec, LoweredImageJob};
use skia_safe::Color;

use crate::assets::ImageCache;
use crate::context::RenderContext;
use crate::fonts::{FontRegistry, SharedFontRegistry};
use crate::inspect::{
    collect_frame_inspect_info, render_inspect_overlay, FrameInspectReport,
};
use crate::lottie_node::LottieCache;
use crate::math_node::MathCache;
use crate::qrcode_node::QrMatrixCache;
use crate::renderer::render_project_frame;
use crate::svg::SvgCache;
use crate::video::VideoCache;

/// Backwards/plan-friendly alias for the inspect report returned per image.
pub type FrameInspectInfo = FrameInspectReport;

#[derive(Debug, Clone, Default)]
pub struct ImageRenderOptions {
    pub format_override: Option<ImageOutputFormat>,
    pub quality_override: Option<u8>,
    pub scale_override: Option<f32>,
    /// Target pixel width; preserves aspect ratio by adjusting render scale.
    pub width_override: Option<u32>,
    pub inspect_overlay: bool,
}

#[derive(Debug, Clone)]
pub struct RenderedImageOutput {
    pub id: String,
    pub index: usize,
    pub width: u32,
    pub height: u32,
    pub logical_width: u32,
    pub logical_height: u32,
    pub scale: f32,
    pub format: ImageOutputFormat,
    pub bytes: Vec<u8>,
    pub render_time_ms: f64,
    pub inspect: Option<FrameInspectInfo>,
    /// Deduplicated runtime shader load/compilation errors encountered while rendering this image.
    pub shader_errors: Vec<String>,
}

struct PreparedImageJob {
    id: String,
    index: usize,
    resolved: ResolvedProject,
    format: ImageOutputFormat,
    quality: u8,
    scale: f32,
    logical_width: u32,
    logical_height: u32,
    sample_time: f64,
}

struct BatchCaches {
    images: ImageCache,
    videos: VideoCache,
    lotties: LottieCache,
    svgs: SvgCache,
    qrs: QrMatrixCache,
    audios: j2v_audio::AudioCache,
    maths: MathCache,
}

/// Resolves, selectively bakes, and renders a batch of lowered image jobs.
pub fn render_image_jobs(
    jobs: Vec<LoweredImageJob>,
    options: &ImageRenderOptions,
    base_dir: &Path,
) -> Result<Vec<RenderedImageOutput>, String> {
    if jobs.is_empty() {
        return Ok(Vec::new());
    }

    let mut fonts = FontRegistry::new();
    if let Some(first) = jobs.first() {
        fonts.load_project_fonts(&first.project, base_dir);
    }

    // One shared cache set per batch; audio decoding stays lazy.
    let caches = BatchCaches {
        images: ImageCache::with_base_dir(base_dir),
        videos: VideoCache::with_base_dir(base_dir),
        lotties: LottieCache::with_base_dir(base_dir),
        svgs: SvgCache::with_base_dir(base_dir),
        qrs: QrMatrixCache::new(),
        audios: j2v_audio::AudioCache::with_base_dir(base_dir),
        maths: MathCache::new(),
    };

    let mut prepared = Vec::with_capacity(jobs.len());
    for job in jobs {
        let format = options.format_override.unwrap_or(job.format);
        let quality = options.quality_override.unwrap_or(job.quality).clamp(1, 100);
        let logical_width = job.project.meta.width.max(1);
        let logical_height = job.project.meta.height.max(1);
        let raw_scale = match options.width_override {
            Some(w) if w > 0 => w as f32 / logical_width as f32,
            _ => options.scale_override.unwrap_or(job.scale),
        };
        let scale = if raw_scale.is_finite() {
            raw_scale.clamp(0.1, 4.0)
        } else {
            1.0
        };

        let mut resolved = j2v_timeline::resolve_project(&job.project)
            .map_err(|e| format!("Failed to resolve image '{}': {}", job.id, e))?;

        let sample_time = match &job.sample_at {
            ImageSampleSpec::Settled => {
                let settled = (resolved.total_duration - 0.01).max(0.0);
                if crate::bounds_bake::project_needs_layout_for_bake(&resolved) {
                    let target_frame = (settled * resolved.fps.max(1) as f64).round() as u64;
                    crate::bounds_bake::bake_resolved_project_with_layout_up_to(
                        &mut resolved,
                        &caches.audios,
                        &fonts,
                        &caches.svgs,
                        target_frame,
                    )
                    .map_err(|e| {
                        format!("Frame pre-bake failed for image '{}': {}", job.id, e)
                    })?;
                }
                settled
            }
            ImageSampleSpec::At { selector, .. } => {
                let parsed = resolve_image_at_selector(selector, &resolved)
                    .map_err(|e| format!("Invalid 'at' selector for image '{}': {}", job.id, e))?;
                let target_frame = (parsed * resolved.fps as f64).round() as u64;
                if resolved_needs_frame_bake(&resolved) {
                    crate::bounds_bake::bake_resolved_project_with_layout_up_to(
                        &mut resolved,
                        &caches.audios,
                        &fonts,
                        &caches.svgs,
                        target_frame,
                    )
                    .map_err(|e| {
                        format!("Frame pre-bake failed for image '{}': {}", job.id, e)
                    })?;
                }
                if resolved.total_duration > 0.0 && parsed >= resolved.total_duration {
                    (resolved.total_duration - 0.01).max(0.0)
                } else {
                    parsed
                }
            }
        };

        prepared.push(PreparedImageJob {
            id: job.id,
            index: job.index,
            resolved,
            format,
            quality,
            scale,
            logical_width,
            logical_height,
            sample_time,
        });
    }

    let shared_fonts = SharedFontRegistry::new(fonts);
    let worker_count = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(prepared.len())
        .max(1);

    if worker_count <= 1 {
        let mut ctx_slot: Option<((i32, i32, u32), RenderContext)> = None;
        let mut outputs = Vec::with_capacity(prepared.len());
        for job in &prepared {
            outputs.push(render_prepared_image(
                job,
                &caches,
                &shared_fonts,
                options,
                &mut ctx_slot,
            )?);
        }
        return Ok(outputs);
    }

    let rows = std::thread::scope(|scope| -> Result<Vec<(usize, Result<RenderedImageOutput, String>)>, String> {
        let mut handles = Vec::with_capacity(worker_count);
        for worker in 0..worker_count {
            let prepared = &prepared;
            let caches = &caches;
            let shared_fonts = &shared_fonts;
            handles.push(scope.spawn(move || {
                let mut rows = Vec::new();
                let mut ctx_slot: Option<((i32, i32, u32), RenderContext)> = None;
                let mut idx = worker;
                while idx < prepared.len() {
                    let result = render_prepared_image(
                        &prepared[idx],
                        caches,
                        shared_fonts,
                        options,
                        &mut ctx_slot,
                    );
                    rows.push((idx, result));
                    idx += worker_count;
                }
                rows
            }));
        }
        let mut rows = Vec::new();
        for handle in handles {
            match handle.join() {
                Ok(worker_rows) => rows.extend(worker_rows),
                Err(_) => return Err("Image render worker panicked".to_string()),
            }
        }
        Ok(rows)
    })?;

    let mut slots: Vec<Option<RenderedImageOutput>> =
        prepared.iter().map(|_| None).collect();
    let mut rows = rows;
    rows.sort_by_key(|(idx, _)| *idx);
    for (idx, result) in rows {
        let output = result?;
        if let Some(slot) = slots.get_mut(idx) {
            *slot = Some(output);
        }
    }
    slots
        .into_iter()
        .map(|slot| slot.ok_or_else(|| "Missing rendered image output".to_string()))
        .collect()
}

fn render_prepared_image(
    job: &PreparedImageJob,
    caches: &BatchCaches,
    fonts: &SharedFontRegistry,
    options: &ImageRenderOptions,
    ctx_slot: &mut Option<((i32, i32, u32), RenderContext)>,
) -> Result<RenderedImageOutput, String> {
    let started = Instant::now();
    let key = (job.logical_width as i32, job.logical_height as i32, job.scale.to_bits());
    let needs_new = !matches!(ctx_slot.as_ref(), Some((existing, _)) if *existing == key);
    if needs_new {
        let ctx = RenderContext::new_scaled(
            job.logical_width as i32,
            job.logical_height as i32,
            job.scale,
        )
        .map_err(|e| format!("Failed to create render context for image '{}': {}", job.id, e))?;
        *ctx_slot = Some((key, ctx));
    }
    let (_, ctx) = ctx_slot
        .as_mut()
        .ok_or_else(|| "Render context missing".to_string())?;
    ctx.surface.canvas().clear(Color::TRANSPARENT);
    ctx.layout_cache.clear();
    ctx.paragraph_cache.clear();
    ctx.clear_shader_errors();

    let font_reg: &FontRegistry = fonts;
    render_project_frame(
        &job.resolved,
        job.sample_time,
        ctx,
        font_reg,
        &caches.images,
        &caches.videos,
        &caches.lotties,
        &caches.svgs,
        &caches.qrs,
        &caches.audios,
        &caches.maths,
    );
    let shader_errors = ctx.take_shader_errors();

    let inspect = if options.inspect_overlay {
        let (sx, sy) = ctx.canvas_scale();
        {
            let canvas = ctx.surface.canvas();
            canvas.save();
            if (sx - 1.0).abs() > 1e-4 || (sy - 1.0).abs() > 1e-4 {
                canvas.scale((sx, sy));
            }
            render_inspect_overlay(
                canvas,
                &job.resolved,
                job.sample_time,
                &ctx.layout_cache,
                font_reg,
            );
            canvas.restore();
        }
        Some(collect_frame_inspect_info(
            &job.resolved,
            job.sample_time,
            &ctx.layout_cache,
            font_reg,
        ))
    } else {
        None
    };

    let width = ctx.width.max(0) as u32;
    let height = ctx.height.max(0) as u32;
    let bytes = ctx.encode_surface_image(job.format, job.quality)?;
    let render_time_ms = started.elapsed().as_secs_f64() * 1000.0;

    Ok(RenderedImageOutput {
        id: job.id.clone(),
        index: job.index,
        width,
        height,
        logical_width: job.logical_width,
        logical_height: job.logical_height,
        scale: job.scale,
        format: job.format,
        bytes,
        render_time_ms,
        inspect,
        shader_errors,
    })
}

fn node_needs_frame_bake(node: &ResolvedNode) -> bool {
    if !node.node.frame_exprs.is_empty() {
        return true;
    }
    if node
        .node
        .on_frame
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
    {
        return true;
    }
    if j2v_template::node_has_dynamic_runtime_css(node) {
        return true;
    }
    node.children.iter().any(node_needs_frame_bake)
}

fn resolved_needs_frame_bake(project: &ResolvedProject) -> bool {
    crate::bounds_bake::project_needs_layout_for_bake(project)
        || project
            .scenes
            .iter()
            .any(|scene| scene.nodes.iter().any(node_needs_frame_bake))
        || project.overlays.iter().any(node_needs_frame_bake)
}

/// Resolves an image `at` selector (`"1.5s"`, `"500ms"`, `"45f"`, `"50%"`,
/// `"00:01.5"`, `"start"`, `"end"`) against the resolved image timeline.
pub fn resolve_image_at_selector(
    selector: &str,
    resolved: &ResolvedProject,
) -> Result<f64, String> {
    let raw = selector.trim();
    if raw.is_empty() {
        return Err("Empty time selector".to_string());
    }
    let lower = raw.to_ascii_lowercase();
    let fps = resolved.fps.max(1);
    let total = resolved.total_duration.max(0.0);

    let sec = if lower == "start" {
        0.0
    } else if lower == "end" {
        total
    } else if let Some(pct_str) = lower.strip_suffix('%') {
        let pct: f64 = pct_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid percentage selector '{}'", selector))?;
        (pct / 100.0) * total
    } else if let Some(ms_str) = lower.strip_suffix("ms") {
        let ms: f64 = ms_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid millisecond selector '{}'", selector))?;
        ms / 1000.0
    } else if let Some(f_str) = lower.strip_suffix('f') {
        let frames: f64 = f_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid frame selector '{}'", selector))?;
        frames / fps as f64
    } else if let Some(f_str) = lower.strip_prefix('f') {
        let frames: f64 = f_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid frame selector '{}'", selector))?;
        frames / fps as f64
    } else if let Some(m_str) = lower.strip_suffix('m') {
        let mins: f64 = m_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid minute selector '{}'", selector))?;
        mins * 60.0
    } else if let Some(sec_str) = lower.strip_suffix('s') {
        sec_str
            .trim()
            .parse()
            .map_err(|_| format!("Invalid second selector '{}'", selector))?
    } else if let Some(tc) = parse_timecode(&lower) {
        tc
    } else {
        lower
            .parse()
            .map_err(|_| format!("Invalid time selector '{}'", selector))?
    };

    if !sec.is_finite() || sec < 0.0 || sec > total + 1e-9 {
        return Err(format!(
            "Time selector '{}' resolves to {:.3}s, outside image duration [0.00s, {:.2}s]",
            selector, sec, total
        ));
    }
    Ok(sec.min(total))
}

fn parse_timecode(s: &str) -> Option<f64> {
    let parts: Vec<&str> = s.split(':').collect();
    match parts.as_slice() {
        [mm, ss] => {
            let mins: f64 = mm.trim().parse().ok()?;
            let secs: f64 = ss.trim().parse().ok()?;
            Some(mins * 60.0 + secs)
        }
        [hh, mm, ss] => {
            let hours: f64 = hh.trim().parse().ok()?;
            let mins: f64 = mm.trim().parse().ok()?;
            let secs: f64 = ss.trim().parse().ok()?;
            Some(hours * 3600.0 + mins * 60.0 + secs)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved_stub(fps: u32, duration: f64) -> ResolvedProject {
        ResolvedProject {
            width: 100,
            height: 100,
            fps,
            total_duration: duration,
            background: "#000000".to_string(),
            scenes: Vec::new(),
            outro: None,
            overlays: Vec::new(),
            warnings: Vec::new(),
            keyframes: Default::default(),
        }
    }

    #[test]
    fn parses_common_image_at_selectors() {
        let resolved = resolved_stub(30, 4.0);
        let approx = |sel: &str, expected: f64| {
            let got = resolve_image_at_selector(sel, &resolved).unwrap();
            assert!(
                (got - expected).abs() < 1e-6,
                "{sel}: expected {expected}, got {got}"
            );
        };
        approx("1.5s", 1.5);
        approx("500ms", 0.5);
        approx("45f", 1.5);
        approx("50%", 2.0);
        approx("00:02.5", 2.5);
        approx("start", 0.0);
        approx("end", 4.0);
        assert!(resolve_image_at_selector("5s", &resolved).is_err());
        assert!(resolve_image_at_selector("", &resolved).is_err());
    }

    #[test]
    fn settled_image_bakes_static_el_and_at_detects_keyframes() {
        let project = j2v_types::parse_project_json(
            &serde_json::json!({
                "version": "1.0",
                "meta": { "title": "img-el", "width": 400, "height": 200, "fps": 30 },
                "scenes": [{
                    "id": "s", "duration": "1s",
                    "nodes": [
                        { "tag": "div", "id": "card", "style": { "position": "absolute", "left": "20px", "top": "10px", "width": "100px", "height": "40px" } },
                        { "tag": "div", "id": "badge", "style": { "position": "absolute", "left": "calc(el('card', 'right') + 15px)", "top": "10px", "width": "30px", "height": "20px" } }
                    ]
                }]
            })
            .to_string(),
        )
        .expect("parse project");
        let job = LoweredImageJob {
            id: "poster".to_string(),
            index: 0,
            project,
            format: ImageOutputFormat::Png,
            quality: 90,
            scale: 1.0,
            sample_at: ImageSampleSpec::Settled,
            output_override: None,
        };
        let opts = ImageRenderOptions {
            inspect_overlay: true,
            ..Default::default()
        };
        let outs = render_image_jobs(vec![job], &opts, Path::new(".")).expect("render image");
        let inspect = outs[0].inspect.as_ref().expect("inspect report");
        let badge = inspect
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("badge"))
            .expect("badge inspected");
        assert!((badge.bounds[0] - 135.0).abs() < 1.0, "badge={badge:?}");

        // `resolved_needs_frame_bake` also detects runtime expressions in @keyframes.
        let kf_project = j2v_types::parse_project_json(
            &serde_json::json!({
                "version": "1.0",
                "meta": { "title": "img-kf", "width": 200, "height": 200, "fps": 30 },
                "styles": ["@keyframes fade { from { opacity: 0; } to { opacity: var(--j2v-progress); } }"],
                "scenes": [{
                    "id": "s", "duration": "1s",
                    "nodes": [{
                        "tag": "div", "id": "box",
                        "style": { "width": "50px", "height": "50px", "animationName": "fade", "animationDuration": "1s" }
                    }]
                }]
            })
            .to_string(),
        )
        .expect("parse kf project");
        let kf_resolved = j2v_timeline::resolve_project(&kf_project).expect("resolve");
        assert!(resolved_needs_frame_bake(&kf_resolved));
    }
}
