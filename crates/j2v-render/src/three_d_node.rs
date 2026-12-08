//! 3D scene node layout and Skia canvas rasterization.

use crate::three_d_plugin::{get_three_d_plugin, three_d_cache_generation};
use j2v_timeline::types::ResolvedNode;
use skia_safe::{
    AlphaType, Bitmap, Canvas, Color4f, ColorType, ImageInfo, ISize, Paint, PaintStyle, Point, Rect,
};
use std::cell::RefCell;
use std::collections::HashMap;

thread_local! {
    static THREE_D_BITMAP: RefCell<Option<(u32, u32, Bitmap)>> =
        const { RefCell::new(None) };
    static THREE_D_DESC_CACHE: RefCell<(u64, HashMap<usize, String>)> =
        RefCell::new((0, HashMap::new()));
}

fn get_cached_scene_descriptor_json(node: &ResolvedNode) -> String {
    let gen = three_d_cache_generation();
    let ptr = &node.node as *const j2v_types::Node as usize;
    THREE_D_DESC_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.0 != gen {
            cache.0 = gen;
            cache.1.clear();
        }
        if let Some(existing) = cache.1.get(&ptr) {
            return existing.clone();
        }
        let built = build_scene_descriptor_json(node);
        cache.1.insert(ptr, built.clone());
        built
    })
}

/// Measures intrinsic dimensions for a 3D node if not explicitly sized in style.
pub fn measure_three_d_node(node: &ResolvedNode) -> (f32, f32) {
    let mut w = 400.0f32;
    let mut h = 400.0f32;

    if let Some(style) = &node.node.style {
        if let Some(j2v_types::LengthPercentageAuto::Points(width_pts)) = style.width {
            w = width_pts;
        }
        if let Some(j2v_types::LengthPercentageAuto::Points(height_pts)) = style.height {
            h = height_pts;
        }
    }

    (w.max(32.0), h.max(32.0))
}

/// Renders a 3D node onto a Skia canvas using the dynamic `j2v-3d` extension.
pub fn render_three_d_node(
    canvas: &Canvas,
    node: &ResolvedNode,
    local_rect: Rect,
    time: f64,
    border_radius: f32,
) {
    let w = local_rect.width().round().max(1.0) as u32;
    let h = local_rect.height().round().max(1.0) as u32;

    // Convert node attributes into 3D scene descriptor JSON (cached per node across frames)
    let descriptor_json = get_cached_scene_descriptor_json(node);

    let plugin = match get_three_d_plugin() {
        Ok(p) => p,
        Err(err) => {
            static WARNED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("3D plugin unavailable: {}", err);
            }
            render_fallback_card(canvas, node, local_rect, border_radius);
            return;
        }
    };

    let required_len = (w * h * 4) as usize;
    let render_res = THREE_D_BITMAP.with(|cell| {
        let mut slot = cell.borrow_mut();
        let needs_alloc = match slot.as_ref() {
            Some((cw, ch, _)) => *cw != w || *ch != h,
            None => true,
        };
        if needs_alloc {
            // Use Premul because kiss3d renders offscreen against transparent black (0,0,0,0)
            // with SrcAlpha/OneMinusSrcAlpha blending, producing inherently premultiplied RGB.
            let info = ImageInfo::new(
                ISize::new(w as i32, h as i32),
                ColorType::RGBA8888,
                AlphaType::Premul,
                None,
            );
            let mut bm = Bitmap::new();
            if !bm.try_alloc_pixels_info(&info, Some((w * 4) as usize)) {
                return Err("Failed to allocate 3D Skia bitmap".to_string());
            }
            *slot = Some((w, h, bm));
        }

        let Some((_, _, ref mut bm)) = slot.as_mut() else {
            return Err("3D Skia bitmap slot uninitialized".to_string());
        };
        let ptr = bm.pixels() as *mut u8;
        if ptr.is_null() {
            return Err("3D Skia bitmap has null pixel storage".to_string());
        }
        // SAFETY: `bm` was allocated with `w * h * 4` RGBA8888 bytes and `row_bytes = w * 4`.
        let slice = unsafe { std::slice::from_raw_parts_mut(ptr, required_len) };
        plugin.render_frame(&descriptor_json, time, w, h, slice)?;
        bm.notify_pixels_changed();
        Ok(bm.as_image())
    });

    match render_res {
        Ok(image) => {
            canvas.save();
            if border_radius > 0.0 {
                let rrect = skia_safe::RRect::new_rect_xy(
                    local_rect,
                    border_radius,
                    border_radius,
                );
                canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
            }

            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            canvas.draw_image_rect(&image, None, local_rect, &paint);
            canvas.restore();
        }
        Err(err) => {
            static WARN_COUNT: std::sync::atomic::AtomicUsize =
                std::sync::atomic::AtomicUsize::new(0);
            let count = WARN_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if count < 5 {
                eprintln!("3D frame rendering error: {}", err);
            } else if count == 5 {
                eprintln!("3D frame rendering error: {} (suppressing further 3D error logs)", err);
            }
            render_fallback_card(canvas, node, local_rect, border_radius);
        }
    }
}

/// Builds a 3D scene descriptor JSON string from the node attributes.
fn build_scene_descriptor_json(node: &ResolvedNode) -> String {
    // If attrs has a "scene" object or string, use it
    if let Some(scene_val) = node.node.attrs.get("scene") {
        if scene_val.is_object() {
            if let Ok(json) = serde_json::to_string(scene_val) {
                return json;
            }
        } else if let Some(s) = scene_val.as_str() {
            let trimmed = s.trim();
            if trimmed.starts_with('{') {
                return trimmed.to_string();
            } else if trimmed.ends_with(".glb")
                || trimmed.ends_with(".gltf")
                || trimmed.ends_with(".obj")
            {
                return format!(r#"{{"src": "{}"}}"#, trimmed);
            }
        }
    }

    // If attrs is non-empty, serialize with alias normalization
    if !node.node.attrs.is_empty() {
        let mut attrs_obj = node.node.attrs.clone();
        if !attrs_obj.contains_key("src") {
            if let Some(gltf) = attrs_obj.get("gltf").cloned() {
                attrs_obj.insert("src".to_string(), gltf);
            } else if let Some(model) = attrs_obj.get("model").cloned() {
                attrs_obj.insert("src".to_string(), model);
            }
        }
        if let Ok(json) = serde_json::to_string(&attrs_obj) {
            return json;
        }
    }

    // If content contains JSON or path
    if let Some(ref content) = node.node.content {
        let trimmed = content.trim();
        if trimmed.starts_with('{') {
            return trimmed.to_string();
        } else if trimmed.ends_with(".glb")
            || trimmed.ends_with(".gltf")
            || trimmed.ends_with(".obj")
        {
            return format!(r#"{{"src": "{}"}}"#, trimmed);
        } else {
            return format!(r#"{{"primitive": "{}"}}"#, trimmed);
        }
    }

    // Default empty scene (cube)
    r#"{"primitive": "cube"}"#.to_string()
}

/// Draws an isometric wireframe fallback card when the 3D dynamic extension is absent.
fn render_fallback_card(
    canvas: &Canvas,
    node: &ResolvedNode,
    rect: Rect,
    border_radius: f32,
) {
    let r = border_radius.max(8.0);
    let rrect = skia_safe::RRect::new_rect_xy(rect, r, r);

    // Dark card background
    let mut bg_paint = Paint::default();
    bg_paint.set_style(PaintStyle::Fill);
    bg_paint.set_color4f(Color4f::new(0.08, 0.10, 0.15, 0.88), None);
    canvas.draw_rrect(rrect, &bg_paint);

    // Subtle neon border
    let mut stroke_paint = Paint::default();
    stroke_paint.set_style(PaintStyle::Stroke);
    stroke_paint.set_stroke_width(1.5);
    stroke_paint.set_color4f(Color4f::new(0.35, 0.45, 0.65, 0.7), None);
    canvas.draw_rrect(rrect, &stroke_paint);

    // Draw isometric cube wireframe in the center
    let cx = rect.left() + rect.width() / 2.0;
    let cy = rect.top() + rect.height() / 2.0;
    let s = (rect.width().min(rect.height()) * 0.18).max(16.0);

    let mut cube_paint = Paint::default();
    cube_paint.set_style(PaintStyle::Stroke);
    cube_paint.set_stroke_width(2.0);
    cube_paint.set_color4f(Color4f::new(0.40, 0.70, 0.95, 0.85), None);
    cube_paint.set_anti_alias(true);

    // Isometric vertices
    let v_top = Point::new(cx, cy - s);
    let v_top_r = Point::new(cx + s * 0.866, cy - s * 0.5);
    let v_top_l = Point::new(cx - s * 0.866, cy - s * 0.5);
    let v_center = Point::new(cx, cy);
    let v_bot = Point::new(cx, cy + s);
    let v_bot_r = Point::new(cx + s * 0.866, cy + s * 0.5);
    let v_bot_l = Point::new(cx - s * 0.866, cy + s * 0.5);

    // Top face
    canvas.draw_line(v_top, v_top_r, &cube_paint);
    canvas.draw_line(v_top_r, v_center, &cube_paint);
    canvas.draw_line(v_center, v_top_l, &cube_paint);
    canvas.draw_line(v_top_l, v_top, &cube_paint);

    // Front edges
    canvas.draw_line(v_center, v_bot, &cube_paint);
    canvas.draw_line(v_top_l, v_bot_l, &cube_paint);
    canvas.draw_line(v_top_r, v_bot_r, &cube_paint);
    canvas.draw_line(v_bot_l, v_bot, &cube_paint);
    canvas.draw_line(v_bot, v_bot_r, &cube_paint);

    // Label
    let attrs = &node.node.attrs;
    let label = if let Some(src) = attrs.get("src").and_then(|v| v.as_str()) {
        format!("[3D] {}", src)
    } else if let Some(prim) = attrs.get("primitive").and_then(|v| v.as_str()) {
        format!("[3D] {}", prim)
    } else {
        "[3D Scene]".to_string()
    };

    let font_size = 14.0f32;
    let mut font = skia_safe::Font::default();
    font.set_size(font_size);

    let mut text_paint = Paint::default();
    text_paint.set_color4f(Color4f::new(0.85, 0.90, 0.98, 0.85), None);
    text_paint.set_anti_alias(true);

    let text_x = cx - (label.len() as f32 * font_size * 0.28);
    let text_y = cy + s + 24.0;
    if text_y < rect.bottom() - 8.0 {
        canvas.draw_str(&label, Point::new(text_x, text_y), &font, &text_paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn test_measure_three_d_node() {
        let node = ResolvedNode {
            id: Some("3d-1".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                style: Some(j2v_types::style::Style {
                    width: Some(j2v_types::LengthPercentageAuto::Points(500.0)),
                    height: Some(j2v_types::LengthPercentageAuto::Points(350.0)),
                    ..Default::default()
                }),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let (w, h) = measure_three_d_node(&node);
        assert_eq!(w, 500.0);
        assert_eq!(h, 350.0);
    }

    #[test]
    fn test_render_fallback_card() {
        let node = ResolvedNode {
            id: Some("3d-fallback".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let mut surface = surfaces::raster_n32_premul((400, 300)).expect("surface");
        let dest = Rect::from_wh(400.0, 300.0);

        // Fallback card must draw cleanly without panicking
        render_fallback_card(surface.canvas(), &node, dest, 16.0);
    }
}
