use j2v_types::style::{RepeatAxes, Style};
use skia_safe::{BlendMode, Canvas, Paint, Rect};
use crate::assets::ImageCache;
use crate::background::{
    create_procedural_texture, extract_image_url, parse_background_position,
    parse_background_size,
};
use crate::gradient::{create_gradient_shader, parse_gradient};

/// One item (cycling) from a canonical comma-separated keyword list.
fn keyword_for_layer(list: Option<&str>, index: usize) -> Option<String> {
    let list = list?;
    let items: Vec<&str> = list.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
    if items.is_empty() {
        return None;
    }
    Some(items[index % items.len()].to_ascii_lowercase())
}

fn padding_px(style: &Style, rect: Rect) -> [f32; 4] {
    let resolve = |lp: &Option<j2v_types::values::LengthPercentage>| -> f32 {
        match lp {
            Some(j2v_types::values::LengthPercentage::Points(p)) => *p,
            Some(j2v_types::values::LengthPercentage::Percent(p)) => p * rect.width(),
            Some(j2v_types::values::LengthPercentage::Calc(c)) => c.evaluate(rect.width()),
            _ => 0.0,
        }
    };
    [
        resolve(&style.padding_top),
        resolve(&style.padding_right),
        resolve(&style.padding_bottom),
        resolve(&style.padding_left),
    ]
}

/// Reference box for a `mask-origin`/`mask-clip` keyword (default border-box).
fn mask_box_rect(style: &Style, rect: Rect, keyword: Option<&str>) -> Rect {
    let bw = |which: &str| -> f32 {
        let v = match which {
            "top" => style.border_top_width_px(),
            "right" => style.border_right_width_px(),
            "bottom" => style.border_bottom_width_px(),
            _ => style.border_left_width_px(),
        };
        v.unwrap_or_else(|| style.border_width_px().unwrap_or(0.0))
    };
    let pad = padding_px(style, rect);
    let (bt, br, bb, bl) = (bw("top"), bw("right"), bw("bottom"), bw("left"));
    let (it, ir, ib, il) = match keyword {
        Some("padding-box") => (bt, br, bb, bl),
        Some("content-box") => (bt + pad[0], br + pad[1], bb + pad[2], bl + pad[3]),
        _ => (0.0, 0.0, 0.0, 0.0),
    };
    Rect::from_ltrb(
        rect.left() + il,
        rect.top() + it,
        rect.right() - ir,
        rect.bottom() - ib,
    )
}

fn luminance_paint(paint: &mut Paint) {
    let m = skia_safe::ColorMatrix::new(
        0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0,
        0.0, 0.0, 0.0, 0.0, 0.0,
        0.2126, 0.7152, 0.0722, 0.0, 0.0,
    );
    let cf = skia_safe::color_filters::matrix(&m, None);
    paint.set_color_filter(cf);
}

/// Renders the mask layer(s) through an offscreen buffer and applies the
/// composited mask to the isolated layer with `BlendMode::DstIn`.
///
/// Phase 7 multi-layer support: commas split layers; `mask-mode`
/// (`alpha`/`luminance`/`match-source`) picks the paint filter per layer,
/// `mask-origin`/`mask-clip` set the reference/clip boxes, and
/// `mask-composite` (`add`/`subtract`/`intersect`/`exclude`) blends each
/// layer into the accumulated mask (`SrcOver`/`SrcOut`/`SrcIn`/`Xor`).
pub fn render_mask(
    canvas: &Canvas,
    rect: Rect,
    style: Option<&Style>,
    image_cache: &ImageCache,
) {
    let s = match style {
        Some(s) => s,
        None => return,
    };

    let mask_str = match s.mask_image.as_deref().or(s.mask.as_deref()) {
        Some(m) if !m.trim().is_empty() && !m.eq_ignore_ascii_case("none") => m.trim(),
        _ => return,
    };
    let layers: Vec<&str> = crate::background::split_background_layers(mask_str)
        .into_iter()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if layers.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let surf_w = (rect.width().ceil() as i32).max(1);
    let surf_h = (rect.height().ceil() as i32).max(1);
    let Some(mut surface) = skia_safe::surfaces::raster_n32_premul((surf_w, surf_h)) else {
        return;
    };
    let mc = surface.canvas();
    mc.translate((-rect.left(), -rect.top()));

    let mask_type = s.mask_type.unwrap_or(j2v_types::style::MaskType::Alpha);
    for (idx, layer) in layers.iter().enumerate() {
        if layer.eq_ignore_ascii_case("none") {
            continue;
        }
        let mode = keyword_for_layer(s.mask_mode.as_deref(), idx);
        let composite = keyword_for_layer(s.mask_composite.as_deref(), idx)
            .unwrap_or_else(|| "add".to_string());
        let blend = match composite.as_str() {
            "subtract" => BlendMode::SrcOut,
            "intersect" => BlendMode::SrcIn,
            "exclude" => BlendMode::Xor,
            _ => BlendMode::SrcOver,
        };
        let origin_kw = keyword_for_layer(s.mask_origin.as_deref(), idx);
        let origin_rect = mask_box_rect(s, rect, origin_kw.as_deref());
        let clip_kw = keyword_for_layer(s.mask_clip.as_deref(), idx);

        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_blend_mode(blend);
        let use_luminance = mode.as_deref() == Some("luminance")
            || (mode.as_deref() == Some("match-source")
                && mask_type == j2v_types::style::MaskType::Luminance)
            || (mode.is_none() && mask_type == j2v_types::style::MaskType::Luminance);
        if use_luminance {
            luminance_paint(&mut paint);
        }

        mc.save();
        if clip_kw.as_deref() != Some("no-clip") {
            let clip_rect = mask_box_rect(s, rect, clip_kw.as_deref());
            mc.clip_rect(clip_rect, skia_safe::ClipOp::Intersect, true);
        }
        paint_one_mask_layer(mc, s, layer, origin_rect, &paint, image_cache, idx);
        mc.restore();
    }

    let snapshot = surface.image_snapshot();
    let mut apply_paint = Paint::default();
    apply_paint.set_blend_mode(BlendMode::DstIn);
    apply_paint.set_anti_alias(true);
    canvas.draw_image(&snapshot, (rect.left(), rect.top()), Some(&apply_paint));
}

fn paint_one_mask_layer(
    canvas: &Canvas,
    s: &Style,
    layer: &str,
    rect: Rect,
    mask_paint: &Paint,
    image_cache: &ImageCache,
    idx: usize,
) {
    // 1. Gradient layer.
    if let Some(grad_spec) = parse_gradient(layer) {
        if let Some(shader) = create_gradient_shader(&grad_spec, rect) {
            let mut paint = mask_paint.clone();
            paint.set_shader(shader);
            canvas.draw_rect(rect, &paint);
            return;
        }
    }

    // 2. Image URL or procedural pattern layer.
    let layer_url = extract_image_url(Some(layer), None);
    let mask_img = if let Some(ref url) = layer_url {
        if let Some(proc) = create_procedural_texture(url) {
            Some(proc)
        } else {
            image_cache.get_or_load(url).ok()
        }
    } else {
        None
    };

    if let Some(img) = mask_img {
        let img_w = img.width() as f32;
        let img_h = img.height() as f32;
        let size_layers = s.mask_size.as_deref().map(crate::background::split_background_layers);
        let size_str = size_layers.as_ref().and_then(|ls| {
            if ls.is_empty() {
                None
            } else {
                Some(ls[idx % ls.len()].trim())
            }
        });
        let pos_layers = s.mask_position.as_deref().map(crate::background::split_background_layers);
        let pos_str = pos_layers.as_ref().and_then(|ls| {
            if ls.is_empty() {
                None
            } else {
                Some(ls[idx % ls.len()].trim())
            }
        });
        let repeat = RepeatAxes::for_layer(s.mask_repeat.as_deref(), idx);

        let (tile_w, tile_h) = parse_background_size(size_str, rect.width(), rect.height(), img_w, img_h);
        if tile_w > 0.0 && tile_h > 0.0 {
            let (pos_x, pos_y) = parse_background_position(pos_str, rect.width(), rect.height(), tile_w, tile_h);
            let src_rect = Rect::from_wh(img_w, img_h);

            let xs = crate::background::tile_axis_positions(
                rect.left(),
                rect.width(),
                tile_w,
                pos_x,
                repeat.x,
            );
            let ys = crate::background::tile_axis_positions(
                rect.top(),
                rect.height(),
                tile_h,
                pos_y,
                repeat.y,
            );
            for (y, th) in &ys {
                for (x, tw) in &xs {
                    let dest_rect = Rect::from_xywh(*x, *y, *tw, *th);
                    canvas.draw_image_rect(
                        &img,
                        Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                        dest_rect,
                        mask_paint,
                    );
                }
            }
            return;
        }
    }

    // 3. Fallback: solid color alpha mask.
    if let Some(color) = j2v_types::values::Color::from_hex(layer)
        .or_else(|| j2v_types::values::Color::from_rgb_str(layer))
    {
        let mut paint = mask_paint.clone();
        paint.set_color4f(skia_safe::Color4f::new(color.r, color.g, color.b, color.a), None);
        canvas.draw_rect(rect, &paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn test_mask_gradient_rendering() {
        let mut surface = surfaces::raster_n32_premul((200, 200)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_wh(200.0, 200.0);
        let cache = ImageCache::new();

        let mut style = Style::default();
        style.mask_image = Some("linear-gradient(to bottom, black 50%, transparent 100%)".to_string());

        render_mask(canvas, rect, Some(&style), &cache);
    }

    #[test]
    fn test_mask_pattern_rendering() {
        let mut surface = surfaces::raster_n32_premul((200, 200)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_wh(200.0, 200.0);
        let cache = ImageCache::new();

        let mut style = Style::default();
        style.mask = Some("pattern:dots".to_string());

        render_mask(canvas, rect, Some(&style), &cache);
    }

    /// Fills a white rect, applies `style`'s mask, returns alpha at (x, y).
    fn masked_alpha(style: &Style, x: i32, y: i32) -> f32 {
        let mut surface = surfaces::raster_n32_premul((100, 100)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_wh(100.0, 100.0);
        let mut fill = Paint::default();
        fill.set_color4f(skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0), None);
        canvas.draw_rect(rect, &fill);
        let cache = ImageCache::new();
        render_mask(canvas, rect, Some(style), &cache);
        surface.peek_pixels().unwrap().get_alpha_f((x, y))
    }

    #[test]
    fn test_mask_composite_modes() {
        let grad = "linear-gradient(to bottom, black 50%, transparent 50%)";
        let cases: [(&str, f32, f32); 4] = [
            // (composite for layer 2, alpha at top-mid, alpha at bottom-mid)
            ("add", 1.0, 0.0),
            ("subtract", 0.0, 0.0),
            ("intersect", 1.0, 0.0),
            ("exclude", 0.0, 0.0),
        ];
        for (composite, top, bottom) in cases {
            let mut style = Style::default();
            style.mask_image = Some(format!("{grad}, {grad}"));
            style.mask_composite = Some(format!("add, {composite}"));
            let top_alpha = masked_alpha(&style, 50, 25);
            let bottom_alpha = masked_alpha(&style, 50, 75);
            assert!((top_alpha - top).abs() < 0.05, "{composite} top alpha {top_alpha} != {top}");
            assert!(
                (bottom_alpha - bottom).abs() < 0.05,
                "{composite} bottom alpha {bottom_alpha} != {bottom}"
            );
        }
        // Intersect of disjoint halves vanishes everywhere.
        let mut style = Style::default();
        style.mask_image = Some(
            "linear-gradient(to bottom, black 50%, transparent 50%), linear-gradient(to top, black 50%, transparent 50%)"
                .to_string(),
        );
        style.mask_composite = Some("add, intersect".to_string());
        assert!(masked_alpha(&style, 50, 25) < 0.05);
        assert!(masked_alpha(&style, 50, 75) < 0.05);
    }

    #[test]
    fn test_mask_mode_luminance() {
        // White->black gradient: luminance masks by brightness (top stays,
        // bottom goes); alpha mode would keep the opaque black end.
        let mut style = Style::default();
        style.mask_image = Some("linear-gradient(to bottom, white, black)".to_string());
        style.mask_mode = Some("luminance".to_string());
        assert!(masked_alpha(&style, 50, 5) > 0.9);
        assert!(masked_alpha(&style, 50, 95) < 0.1);

        let mut alpha_style = Style::default();
        alpha_style.mask_image = Some("linear-gradient(to bottom, white, black)".to_string());
        alpha_style.mask_mode = Some("alpha".to_string());
        assert!(masked_alpha(&alpha_style, 50, 95) > 0.9);
    }
}
