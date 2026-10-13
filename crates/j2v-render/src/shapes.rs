use j2v_types::values::Color;
use skia_safe::{
    image_filters, Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect,
};


#[derive(Debug, Clone)]
pub struct BoxStyle {
    pub bg_color: Option<Color4f>,
    pub bg_gradient: Option<crate::gradient::LinearGradientSpec>,
    pub border_radius: f32,
    pub border_radii: [f32; 4],
    pub border_width: f32,
    pub border_color: Option<Color4f>,
    pub borders: crate::borders::BorderSides,
    pub outline: Option<crate::borders::OutlineSpec>,
    pub shadows: Vec<BoxShadow>,
    pub bg_image: Option<skia_safe::Image>,
    pub bg_size: Option<String>,
    pub bg_position: Option<String>,
    pub bg_repeat: Option<j2v_types::style::BackgroundRepeat>,
    pub bg_blend_mode: Option<j2v_types::style::MixBlendMode>,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            bg_color: None,
            bg_gradient: None,
            border_radius: 0.0,
            border_radii: [0.0; 4],
            border_width: 0.0,
            border_color: None,
            borders: crate::borders::BorderSides::default(),
            outline: None,
            shadows: Vec::new(),
            bg_image: None,
            bg_size: None,
            bg_position: None,
            bg_repeat: None,
            bg_blend_mode: None,
        }
    }
}


#[derive(Debug, Clone)]
pub struct BoxShadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: Color4f,
    pub inset: bool,
}

pub fn parse_box_shadows(s: &str) -> Vec<BoxShadow> {
    let mut shadows = Vec::new();
    let mut current = String::new();
    let mut depth = 0;

    for ch in s.chars() {
        if ch == '(' {
            depth += 1;
            current.push(ch);
        } else if ch == ')' {
            depth -= 1;
            current.push(ch);
        } else if ch == ',' && depth == 0 {
            if let Some(sh) = parse_single_box_shadow(current.trim()) {
                shadows.push(sh);
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }

    if let Some(sh) = parse_single_box_shadow(current.trim()) {
        shadows.push(sh);
    }

    shadows
}

fn parse_single_box_shadow(s: &str) -> Option<BoxShadow> {
    if s.is_empty() || s.eq_ignore_ascii_case("none") {
        return None;
    }

    let mut parts: Vec<&str> = s.split_whitespace().collect();
    let mut inset = false;

    if let Some(pos) = parts.iter().position(|p| p.eq_ignore_ascii_case("inset")) {
        inset = true;
        parts.remove(pos);
    }

    if parts.len() < 2 {
        return None;
    }

    let parse_px = |p: &str| -> f32 {
        p.trim_end_matches("px").parse::<f32>().unwrap_or(0.0)
    };

    let dx = parse_px(parts[0]);
    let dy = parse_px(parts[1]);

    let blur = if parts.len() >= 3 && (parts[2].ends_with("px") || parts[2].parse::<f32>().is_ok()) {
        parse_px(parts[2])
    } else {
        0.0
    };

    let color_start_idx = if parts.len() >= 4 && (parts[3].ends_with("px") || parts[3].parse::<f32>().is_ok()) {
        4
    } else if blur > 0.0 || parts.len() >= 3 && (parts[2].ends_with("px") || parts[2].parse::<f32>().is_ok()) {
        3
    } else {
        2
    };

    let color_str = if color_start_idx < parts.len() {
        parts[color_start_idx..].join(" ")
    } else {
        "rgba(0,0,0,0.5)".to_string()
    };

    let color = Color::from_hex(&color_str)
        .or_else(|| Color::from_rgb_str(&color_str))
        .unwrap_or(Color::new(0.0, 0.0, 0.0, 0.5));

    Some(BoxShadow {
        dx,
        dy,
        blur,
        color: Color4f::new(color.r, color.g, color.b, color.a),
        inset,
    })
}

pub fn parse_box_shadow(s: &str) -> Option<BoxShadow> {
    parse_box_shadows(s).into_iter().next()
}

pub fn render_box_decoration(
    canvas: &Canvas,
    rect: Rect,
    style: &BoxStyle,
) {
    let [tl, tr, br, bl] = style.border_radii;
    let rrect = if tl == tr && tr == br && br == bl {
        RRect::new_rect_xy(rect, tl, tl)
    } else {
        RRect::new_rect_radii(
            rect,
            &[
                Point::new(tl, tl),
                Point::new(tr, tr),
                Point::new(br, br),
                Point::new(bl, bl),
            ],
        )
    };

    // 1. Outset box shadows (glows and ambient drop shadows)
    for shadow in style.shadows.iter().filter(|s| !s.inset) {
        let mut shadow_paint = Paint::default();
        let sigma = shadow.blur / 2.0;
        if let Some(filter) = image_filters::drop_shadow_only(
            (shadow.dx, shadow.dy),
            (sigma, sigma),
            shadow.color,
            None,
            None,
            None,
        ) {
            shadow_paint.set_image_filter(filter);
            canvas.draw_rrect(rrect, &shadow_paint);
        }
    }

    // 2. Background fill
    if let Some(ref grad) = style.bg_gradient {
        if let Some(shader) = crate::gradient::create_gradient_shader(grad, rect) {
            let mut bg_paint = Paint::default();
            bg_paint.set_style(PaintStyle::Fill);
            bg_paint.set_shader(shader);
            bg_paint.set_dither(true);
            bg_paint.set_anti_alias(true);
            canvas.draw_rrect(rrect, &bg_paint);
        }
    } else if let Some(bg) = style.bg_color {
        let mut bg_paint = Paint::default();
        bg_paint.set_style(PaintStyle::Fill);
        bg_paint.set_color4f(bg, None);
        bg_paint.set_anti_alias(true);
        canvas.draw_rrect(rrect, &bg_paint);
    }

    // 2b. Phase 4: Background Image & Texture Patterns
    if let Some(ref img) = style.bg_image {
        crate::background::render_background_texture(
            canvas,
            rect,
            rrect,
            img,
            style.bg_size.as_deref(),
            style.bg_position.as_deref(),
            style.bg_repeat.unwrap_or_default(),
            style.bg_blend_mode,
        );
    }

    // 3. Inset box shadows (inner glows, vignettes, recessed bevels)
    for shadow in style.shadows.iter().filter(|s| s.inset) {
        canvas.save();
        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);

        let pad = shadow.blur * 2.0 + 40.0;
        let big_rect = rect.with_outset((pad, pad));
        let mut builder = skia_safe::PathBuilder::new();
        builder.set_fill_type(skia_safe::PathFillType::EvenOdd);
        builder.add_rect(big_rect, None, None);
        builder.add_rrect(rrect, None, None);
        let path = builder.detach();

        let sigma = shadow.blur / 2.0;
        let mut shadow_paint = Paint::default();
        if let Some(filter) = image_filters::drop_shadow_only(
            (shadow.dx, shadow.dy),
            (sigma, sigma),
            shadow.color,
            None,
            None,
            None,
        ) {
            shadow_paint.set_image_filter(filter);
            canvas.draw_path(&path, &shadow_paint);
        }

        canvas.restore();
    }

    // 4. Border stroke (Phase 5: Uniform or Directional blueprint strokes)
    if style.borders.has_border() {
        crate::borders::render_borders(canvas, rect, rrect, &style.borders, style.border_radii);
    } else if style.border_width > 0.0 {
        let mut border_paint = Paint::default();
        border_paint.set_style(PaintStyle::Stroke);
        border_paint.set_stroke_width(style.border_width);
        border_paint.set_anti_alias(true);
        let bc = style.border_color.unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
        border_paint.set_color4f(bc, None);
        canvas.draw_rrect(rrect, &border_paint);
    }

    // 5. Outline (Phase 5: Framing lines outside border-box)
    if let Some(ref outline) = style.outline {
        crate::borders::render_outline(canvas, rect, outline, style.border_radii);
    }
}

pub fn render_shape_node(
    canvas: &Canvas,
    rect: Rect,
    kind: &str,
    fill_color: Option<Color4f>,
    stroke_color: Option<Color4f>,
    stroke_width: f32,
    path_d: Option<&str>,
) {
    match kind {
        "circle" | "ellipse" => {
            if let Some(fill) = fill_color {
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Fill);
                paint.set_color4f(fill, None);
                paint.set_anti_alias(true);
                canvas.draw_oval(rect, &paint);
            }
            if stroke_width > 0.0 {
                if let Some(stroke) = stroke_color {
                    let mut paint = Paint::default();
                    paint.set_style(PaintStyle::Stroke);
                    paint.set_stroke_width(stroke_width);
                    paint.set_color4f(stroke, None);
                    paint.set_anti_alias(true);
                    canvas.draw_oval(rect, &paint);
                }
            }
        }
        "rect" => {
            if let Some(fill) = fill_color {
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Fill);
                paint.set_color4f(fill, None);
                canvas.draw_rect(rect, &paint);
            }
            if stroke_width > 0.0 {
                if let Some(stroke) = stroke_color {
                    let mut paint = Paint::default();
                    paint.set_style(PaintStyle::Stroke);
                    paint.set_stroke_width(stroke_width);
                    paint.set_color4f(stroke, None);
                    canvas.draw_rect(rect, &paint);
                }
            }
        }
        "line" => {
            if stroke_width > 0.0 {
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Stroke);
                paint.set_stroke_width(stroke_width);
                if let Some(stroke) = stroke_color {
                    paint.set_color4f(stroke, None);
                }
                canvas.draw_line(
                    Point::new(rect.left(), rect.top()),
                    Point::new(rect.right(), rect.bottom()),
                    &paint,
                );
            }
        }
        "path" => {
            if let Some(d) = path_d {
                if let Some(path) = skia_safe::utils::parse_path::from_svg(d) {
                    canvas.save();

                    canvas.translate((rect.left(), rect.top()));
                    if let Some(fill) = fill_color {
                        let mut paint = Paint::default();
                        paint.set_style(PaintStyle::Fill);
                        paint.set_color4f(fill, None);
                        paint.set_anti_alias(true);
                        canvas.draw_path(&path, &paint);
                    }
                    if stroke_width > 0.0 {
                        if let Some(stroke) = stroke_color {
                            let mut paint = Paint::default();
                            paint.set_style(PaintStyle::Stroke);
                            paint.set_stroke_width(stroke_width);
                            paint.set_color4f(stroke, None);
                            paint.set_anti_alias(true);
                            canvas.draw_path(&path, &paint);
                        }
                    }
                    canvas.restore();
                }
            }
        }
        _ => {}
    }
}
