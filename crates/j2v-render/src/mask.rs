use j2v_types::style::{BackgroundRepeat, Style};
use skia_safe::{BlendMode, Canvas, Paint, Rect};
use crate::assets::ImageCache;
use crate::background::{
    create_procedural_texture, extract_image_url, parse_background_position,
    parse_background_size,
};
use crate::gradient::{create_gradient_shader, parse_gradient};

/// Renders the mask layer on top of an isolated layer using `BlendMode::DstIn`.
/// Leaves only the destination pixels where the mask has non-zero alpha.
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

    let mask_type = s.mask_type.unwrap_or(j2v_types::style::MaskType::Alpha);
    let mut mask_paint = Paint::default();
    mask_paint.set_anti_alias(true);
    mask_paint.set_blend_mode(BlendMode::DstIn);

    if mask_type == j2v_types::style::MaskType::Luminance {
        let m = skia_safe::ColorMatrix::new(
            0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, 0.0,
            0.0, 0.0, 0.0, 0.0, 0.0,
            0.2126, 0.7152, 0.0722, 0.0, 0.0,
        );
        let cf = skia_safe::color_filters::matrix(&m, None);
        mask_paint.set_color_filter(cf);
    }

    // 1. Check if mask is a gradient (linear, radial, or conic)
    if let Some(grad_spec) = parse_gradient(mask_str) {
        if let Some(shader) = create_gradient_shader(&grad_spec, rect) {
            mask_paint.set_shader(shader);
            canvas.draw_rect(rect, &mask_paint);
            return;
        }
    }

    // 2. Check if mask is an image URL or procedural pattern
    let mask_url = extract_image_url(s.mask_image.as_deref(), s.mask.as_deref());
    let mask_img = if let Some(ref url) = mask_url {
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
        let size_str = s.mask_size.as_deref();
        let pos_str = s.mask_position.as_deref();
        let repeat = s.mask_repeat.unwrap_or(BackgroundRepeat::NoRepeat);

        let (tile_w, tile_h) = parse_background_size(size_str, rect.width(), rect.height(), img_w, img_h);
        if tile_w > 0.0 && tile_h > 0.0 {
            let (pos_x, pos_y) = parse_background_position(pos_str, rect.width(), rect.height(), tile_w, tile_h);
            let src_rect = Rect::from_wh(img_w, img_h);

            match repeat {
                BackgroundRepeat::NoRepeat => {
                    let dest_rect = Rect::from_xywh(rect.left() + pos_x, rect.top() + pos_y, tile_w, tile_h);
                    canvas.draw_image_rect(
                        &img,
                        Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                        dest_rect,
                        &mask_paint,
                    );
                }
                _ => {
                    let mut cur_y = rect.top() + (pos_y % tile_h) - tile_h;
                    while cur_y < rect.bottom() {
                        let mut cur_x = rect.left() + (pos_x % tile_w) - tile_w;
                        while cur_x < rect.right() {
                            let dest_rect = Rect::from_xywh(cur_x, cur_y, tile_w, tile_h);
                            canvas.draw_image_rect(
                                &img,
                                Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                                dest_rect,
                                &mask_paint,
                            );
                            cur_x += tile_w;
                        }
                        cur_y += tile_h;
                    }
                }
            }
            return;
        }
    }

    // 3. Fallback: solid color alpha mask
    if let Some(color) = j2v_types::values::Color::from_hex(mask_str)
        .or_else(|| j2v_types::values::Color::from_rgb_str(mask_str))
    {
        mask_paint.set_color4f(skia_safe::Color4f::new(color.r, color.g, color.b, color.a), None);
        canvas.draw_rect(rect, &mask_paint);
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
}
