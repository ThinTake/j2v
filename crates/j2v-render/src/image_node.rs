use j2v_types::style::{ImageRendering, ObjectFit};
use skia_safe::{Canvas, CubicResampler, FilterMode, Image, MipmapMode, Paint, Rect, SamplingOptions};

/// Maps CSS `image-rendering` to Skia sampling: nearest-neighbor for
/// `pixelated`/`crisp-edges`, Mitchell cubic for the smooth values.
pub fn sampling_options_for(rendering: Option<ImageRendering>) -> SamplingOptions {
    match rendering {
        Some(ImageRendering::Pixelated) | Some(ImageRendering::CrispEdges) => {
            SamplingOptions::new(FilterMode::Nearest, MipmapMode::None)
        }
        _ => SamplingOptions::from(CubicResampler::mitchell()),
    }
}

/// Parses CSS object-position (e.g. `"center"`, `"top left"`, `"50% 20%"`, `"center 80%"`)
/// into normalized `(pos_x, pos_y)` ratios within `0.0..=1.0`, defaulting to `(0.5, 0.5)`.
pub fn parse_object_position(pos_str: Option<&str>) -> (f32, f32) {
    let s = match pos_str {
        Some(s) if !s.trim().is_empty() => s.trim().to_lowercase(),
        _ => return (0.5, 0.5),
    };

    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() == 1 {
        match parts[0] {
            "center" => (0.5, 0.5),
            "top" => (0.5, 0.0),
            "bottom" => (0.5, 1.0),
            "left" => (0.0, 0.5),
            "right" => (1.0, 0.5),
            token => {
                let p = parse_coord_pct(token);
                (p, 0.5)
            }
        }
    } else if parts.len() >= 2 {
        let (p0, p1) = (parts[0], parts[1]);
        if p0 == "top" || p0 == "bottom" {
            let y = if p0 == "top" { 0.0 } else { 1.0 };
            let x = match p1 {
                "left" => 0.0,
                "right" => 1.0,
                "center" => 0.5,
                t => parse_coord_pct(t),
            };
            (x, y)
        } else {
            let x = match p0 {
                "left" => 0.0,
                "right" => 1.0,
                "center" => 0.5,
                t => parse_coord_pct(t),
            };
            let y = match p1 {
                "top" => 0.0,
                "bottom" => 1.0,
                "center" => 0.5,
                t => parse_coord_pct(t),
            };
            (x, y)
        }
    } else {
        (0.5, 0.5)
    }
}

fn parse_coord_pct(token: &str) -> f32 {
    let t = token.trim();
    if let Some(pct) = t.strip_suffix('%') {
        pct.trim().parse::<f32>().ok().map(|p| (p / 100.0).clamp(0.0, 1.0)).unwrap_or(0.5)
    } else if let Ok(val) = t.parse::<f32>() {
        val.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

pub fn render_image(
    canvas: &Canvas,
    image: &Image,
    dest_rect: Rect,
    object_fit: ObjectFit,
    object_position: Option<&str>,
    image_rendering: Option<ImageRendering>,
) {
    let img_w = image.width() as f32;
    let img_h = image.height() as f32;
    let box_w = dest_rect.width();
    let box_h = dest_rect.height();

    if img_w <= 0.0 || img_h <= 0.0 || box_w <= 0.0 || box_h <= 0.0 {
        return;
    }

    let (pos_x, pos_y) = parse_object_position(object_position);

    let (src_rect, target_rect) = match object_fit {
        ObjectFit::Fill => (
            Rect::from_xywh(0.0, 0.0, img_w, img_h),
            dest_rect,
        ),
        ObjectFit::Contain => {
            let scale = (box_w / img_w).min(box_h / img_h);
            let w = img_w * scale;
            let h = img_h * scale;
            let x = dest_rect.left() + (box_w - w) * pos_x;
            let y = dest_rect.top() + (box_h - h) * pos_y;
            (
                Rect::from_xywh(0.0, 0.0, img_w, img_h),
                Rect::from_xywh(x, y, w, h),
            )
        }
        ObjectFit::Cover => {
            let scale = (box_w / img_w).max(box_h / img_h);
            let visible_src_w = box_w / scale;
            let visible_src_h = box_h / scale;
            let sx = (img_w - visible_src_w) * pos_x;
            let sy = (img_h - visible_src_h) * pos_y;
            (
                Rect::from_xywh(sx, sy, visible_src_w, visible_src_h),
                dest_rect,
            )
        }
        ObjectFit::None => {
            let w = img_w.min(box_w);
            let h = img_h.min(box_h);
            let x = dest_rect.left() + (box_w - w) * pos_x;
            let y = dest_rect.top() + (box_h - h) * pos_y;
            (
                Rect::from_xywh(0.0, 0.0, w, h),
                Rect::from_xywh(x, y, w, h),
            )
        }
        // `scale-down` = `min(none, contain)`: never upscale, shrink
        // to fit when the image overflows the box.
        ObjectFit::ScaleDown => {
            let contain_scale = (box_w / img_w).min(box_h / img_h);
            let scale = contain_scale.min(1.0);
            let w = img_w * scale;
            let h = img_h * scale;
            let x = dest_rect.left() + (box_w - w) * pos_x;
            let y = dest_rect.top() + (box_h - h) * pos_y;
            (
                Rect::from_xywh(0.0, 0.0, img_w, img_h),
                Rect::from_xywh(x, y, w, h),
            )
        }
    };

    let paint = Paint::default();
    canvas.draw_image_rect_with_sampling_options(
        image,
        Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
        target_rect,
        sampling_options_for(image_rendering),
        &paint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_object_position() {
        assert_eq!(parse_object_position(None), (0.5, 0.5));
        assert_eq!(parse_object_position(Some("center")), (0.5, 0.5));
        assert_eq!(parse_object_position(Some("top")), (0.5, 0.0));
        assert_eq!(parse_object_position(Some("bottom")), (0.5, 1.0));
        assert_eq!(parse_object_position(Some("left")), (0.0, 0.5));
        assert_eq!(parse_object_position(Some("right")), (1.0, 0.5));
        assert_eq!(parse_object_position(Some("top left")), (0.0, 0.0));
        assert_eq!(parse_object_position(Some("left top")), (0.0, 0.0));
        assert_eq!(parse_object_position(Some("bottom right")), (1.0, 1.0));
        assert_eq!(parse_object_position(Some("25% 75%")), (0.25, 0.75));
    }

    #[test]
    fn image_rendering_sampling_mapping() {
        for rendering in [ImageRendering::Pixelated, ImageRendering::CrispEdges] {
            let opts = sampling_options_for(Some(rendering));
            assert_eq!(opts.filter, FilterMode::Nearest, "{rendering:?}");
            assert!(!opts.use_cubic, "{rendering:?}");
        }
        for rendering in [
            ImageRendering::Auto,
            ImageRendering::Smooth,
            ImageRendering::HighQuality,
        ] {
            let opts = sampling_options_for(Some(rendering));
            assert!(opts.use_cubic, "{rendering:?} should use cubic");
            assert_eq!(opts.cubic, CubicResampler::mitchell(), "{rendering:?}");
        }
        let unset = sampling_options_for(None);
        assert!(unset.use_cubic, "unset defaults to smooth cubic sampling");
    }
}
