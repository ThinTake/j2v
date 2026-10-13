use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::{ObjectFit, Style};
use rasterlottie::{Animation, RenderConfig, Renderer, Rgba8, SupportProfile};
use skia_safe::{
    AlphaType, Canvas, Color4f, ColorType, Data, Image, ImageInfo, ISize, Paint, PaintStyle, Point,
    Rect,
};

use crate::image_node::render_image;

#[derive(Clone, Default)]
pub struct LottieCache {
    base_dir: Option<PathBuf>,
    animations: Arc<Mutex<HashMap<String, Arc<Animation>>>>,
    frame_cache: Arc<Mutex<HashMap<(String, u32), Image>>>,
}

impl LottieCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            base_dir: Some(base_dir.as_ref().to_path_buf()),
            ..Default::default()
        }
    }

    pub fn get_or_load_animation(&self, src: &str) -> Result<Arc<Animation>, String> {
        let mut cache = self.animations.lock().unwrap();
        if let Some(anim) = cache.get(src) {
            return Ok(Arc::clone(anim));
        }

        let anim = if src.trim_start().starts_with('{') {
            Animation::from_json_str(src)
                .map_err(|e| format!("Failed to parse inline Lottie JSON: {e}"))?
        } else {
            let resolved_path = if Path::new(src).is_absolute() {
                PathBuf::from(src)
            } else if let Some(ref base) = self.base_dir {
                base.join(src)
            } else {
                PathBuf::from(src)
            };

            let json_str = fs::read_to_string(&resolved_path)
                .map_err(|e| format!("Failed to read Lottie file '{}': {e}", resolved_path.display()))?;
            Animation::from_json_str(&json_str)
                .map_err(|e| format!("Failed to parse Lottie JSON from '{}': {e}", resolved_path.display()))?
        };

        let arc_anim = Arc::new(anim);
        cache.insert(src.to_string(), Arc::clone(&arc_anim));
        Ok(arc_anim)
    }

    pub fn get_frame(
        &self,
        src: &str,
        time_secs: f64,
        speed: f64,
        loop_anim: bool,
    ) -> Result<Image, String> {
        let anim = self.get_or_load_animation(src)?;

        let in_point = anim.in_point;
        let out_point = anim.out_point;
        let fps = anim.frame_rate.max(1.0);
        let total_frames = (out_point - in_point).max(1.0);
        let duration = (total_frames / fps) as f64;

        let frame_float = if loop_anim && duration > 0.0 {
            let elapsed = (time_secs.max(0.0) * speed.abs()) % duration;
            in_point + (elapsed as f32) * fps
        } else if duration > 0.0 {
            let elapsed = time_secs.max(0.0) * speed.abs();
            (in_point + (elapsed as f32) * fps).min(out_point - 0.001)
        } else {
            in_point
        };

        let quant_frame = frame_float.round() as u32;
        let cache_key = (src.to_string(), quant_frame);

        {
            let frame_cache = self.frame_cache.lock().unwrap();
            if let Some(cached_img) = frame_cache.get(&cache_key) {
                return Ok(cached_img.clone());
            }
        }

        let mut profile = SupportProfile::target_corpus();
        profile.allow_effects = true;
        profile.allow_unknown_shape_items = true;
        profile.allow_external_image_assets = true;
        profile.allow_text_layers = true;
        let renderer = Renderer::new(profile);
        let prepared = renderer
            .prepare(&anim)
            .map_err(|e| format!("Failed to prepare Lottie animation: {e}"))?;

        let config = RenderConfig::new(Rgba8::TRANSPARENT, 1.0);
        let rendered = prepared
            .render_frame(frame_float, config)
            .map_err(|e| format!("Failed to rasterize Lottie frame {frame_float}: {e}"))?;

        let img = make_image_from_rgba(rendered.width, rendered.height, &rendered.pixels)
            .ok_or_else(|| "Failed to create Skia image from Lottie pixels".to_string())?;

        {
            let mut frame_cache = self.frame_cache.lock().unwrap();
            if frame_cache.len() > 256 {
                frame_cache.clear();
            }
            frame_cache.insert(cache_key, img.clone());
        }

        Ok(img)
    }
}

pub fn render_lottie_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    content: Option<&str>,
    style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    lottie_cache: &LottieCache,
) {
    let src = attrs
        .get("src")
        .and_then(|v| v.as_str())
        .or(content);

    let speed = attrs
        .get("speed")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0);

    let loop_anim = attrs
        .get("loop")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let fit = style
        .and_then(|s| s.object_fit)
        .unwrap_or(ObjectFit::Contain);

    let mut rendered = false;

    if let Some(src_str) = src {
        match lottie_cache.get_frame(src_str, active_state.local_time, speed, loop_anim) {
            Ok(frame_img) => {
                render_image(canvas, &frame_img, rect, fit);
                rendered = true;
            }
            Err(e) => {
                eprintln!("[LOTTIE ERROR] Failed to render Lottie from '{}': {}", src_str, e);
            }
        }
    }

    if !rendered {
        let rrect = skia_safe::RRect::new_rect_xy(rect, 16.0, 16.0);
        let mut bg_paint = Paint::default();
        bg_paint.set_style(PaintStyle::Fill);
        bg_paint.set_color4f(Color4f::new(0.08, 0.12, 0.22, 0.8), None);
        bg_paint.set_anti_alias(true);
        canvas.draw_rrect(rrect, &bg_paint);

        let cx = rect.left() + rect.width() / 2.0;
        let cy = rect.top() + rect.height() / 2.0;

        let mut dot_paint = Paint::default();
        dot_paint.set_style(PaintStyle::Fill);
        dot_paint.set_color4f(Color4f::new(0.24, 0.76, 0.98, 0.9), None);
        dot_paint.set_anti_alias(true);
        canvas.draw_circle(Point::new(cx, cy), 28.0, &dot_paint);

        let mut tri = skia_safe::Path::new();
        tri.move_to(Point::new(cx - 8.0, cy - 10.0));
        tri.line_to(Point::new(cx - 8.0, cy + 10.0));
        tri.line_to(Point::new(cx + 12.0, cy));
        tri.close();
        let mut white_p = Paint::default();
        white_p.set_style(PaintStyle::Fill);
        white_p.set_color4f(Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        white_p.set_anti_alias(true);
        canvas.draw_path(&tri, &white_p);
    }
}

fn make_image_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Image> {
    let info = ImageInfo::new(
        ISize::new(width as i32, height as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let data = Data::new_copy(rgba);
    skia_safe::images::raster_from_data(&info, data, (width * 4) as usize)
}
