use skia_safe::{Canvas, Color4f, Paint, PaintStyle, RRect, Rect};

pub fn render_box(
    canvas: &Canvas,
    rect: Rect,
    bg_color: Option<Color4f>,
    border_radius: f32,
    border_width: f32,
    border_color: Option<Color4f>,
) {
    let rrect = RRect::new_rect_xy(rect, border_radius, border_radius);

    if let Some(color) = bg_color {
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Fill);
        paint.set_color4f(color, None);
        canvas.draw_rrect(rrect, &paint);
    }

    if border_width > 0.0 {
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(border_width);
        if let Some(bc) = border_color {
            paint.set_color4f(bc, None);
        }
        canvas.draw_rrect(rrect, &paint);
    }
}
