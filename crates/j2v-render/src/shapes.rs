use j2v_types::values::Color;
use skia_safe::{
    image_filters, Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect,
};


#[derive(Debug, Clone)]
pub struct BoxStyle {
    pub bg_color: Option<Color4f>,
    pub bg_gradient: Option<crate::gradient::LinearGradientSpec>,
    pub border_radius: f32,
    pub border_width: f32,
    pub border_color: Option<Color4f>,
    pub shadow: Option<BoxShadow>,
}

#[derive(Debug, Clone)]
pub struct BoxShadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: Color4f,
}

pub fn parse_box_shadow(s: &str) -> Option<BoxShadow> {
    // Basic parser for "dx dy blur color" e.g. "0px 10px 30px rgba(0,0,0,0.5)" or "0 4px 8px #000"
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 3 {
        return None;
    }

    let parse_px = |p: &str| -> f32 {
        p.trim_end_matches("px").parse::<f32>().unwrap_or(0.0)
    };

    let dx = parse_px(parts[0]);
    let dy = parse_px(parts[1]);
    let blur = parse_px(parts[2]);

    let color_str = if parts.len() >= 4 {
        parts[3..].join(" ")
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
    })
}

pub fn render_box_decoration(
    canvas: &Canvas,
    rect: Rect,
    style: &BoxStyle,
) {
    let rrect = RRect::new_rect_xy(rect, style.border_radius, style.border_radius);

    // 1. Box shadow
    if let Some(ref shadow) = style.shadow {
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

    // 3. Border stroke
    if style.border_width > 0.0 {
        let mut border_paint = Paint::default();
        border_paint.set_style(PaintStyle::Stroke);
        border_paint.set_stroke_width(style.border_width);
        let bc = style.border_color.unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
        border_paint.set_color4f(bc, None);
        canvas.draw_rrect(rrect, &border_paint);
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
