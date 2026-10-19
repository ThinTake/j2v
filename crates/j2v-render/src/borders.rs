use j2v_types::style::{BorderStyle, Style};
use j2v_types::values::{Color, LengthPercentage};
use skia_safe::{
    Canvas, Color4f, Paint, PaintCap, PaintStyle, Point, RRect, Rect,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BorderSide {
    pub width: f32,
    pub color: Color4f,
    pub style: BorderStyle,
}

impl Default for BorderSide {
    fn default() -> Self {
        Self {
            width: 0.0,
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            style: BorderStyle::Solid,
        }
    }
}

impl BorderSide {
    pub fn is_visible(&self) -> bool {
        self.width > 0.0
            && self.color.a > 0.0
            && self.style != BorderStyle::None
            && self.style != BorderStyle::Hidden
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BorderSides {
    pub top: BorderSide,
    pub right: BorderSide,
    pub bottom: BorderSide,
    pub left: BorderSide,
}

impl BorderSides {
    pub fn has_border(&self) -> bool {
        self.top.is_visible()
            || self.right.is_visible()
            || self.bottom.is_visible()
            || self.left.is_visible()
    }

    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.right == self.bottom && self.bottom == self.left
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OutlineSpec {
    pub width: f32,
    pub color: Color4f,
    pub style: BorderStyle,
    pub offset: f32,
}

impl OutlineSpec {
    pub fn is_visible(&self) -> bool {
        self.width > 0.0
            && self.color.a > 0.0
            && self.style != BorderStyle::None
            && self.style != BorderStyle::Hidden
    }
}

/// Parses a CSS color string supporting hex, rgb/rgba, and common named colors.
pub fn parse_css_color(s: &str) -> Option<Color4f> {
    let trimmed = s.trim();
    if let Some(c) = Color::from_hex(trimmed).or_else(|| Color::from_rgb_str(trimmed)) {
        return Some(Color4f::new(c.r, c.g, c.b, c.a));
    }

    match trimmed.to_lowercase().as_str() {
        "transparent" => Some(Color4f::new(0.0, 0.0, 0.0, 0.0)),
        "white" => Some(Color4f::new(1.0, 1.0, 1.0, 1.0)),
        "black" => Some(Color4f::new(0.0, 0.0, 0.0, 1.0)),
        "red" => Some(Color4f::new(1.0, 0.0, 0.0, 1.0)),
        "green" => Some(Color4f::new(0.0, 0.5, 0.0, 1.0)),
        "lime" => Some(Color4f::new(0.0, 1.0, 0.0, 1.0)),
        "blue" => Some(Color4f::new(0.0, 0.0, 1.0, 1.0)),
        "cyan" => Some(Color4f::new(0.0, 1.0, 1.0, 1.0)),
        "magenta" => Some(Color4f::new(1.0, 0.0, 1.0, 1.0)),
        "yellow" => Some(Color4f::new(1.0, 1.0, 0.0, 1.0)),
        "gray" | "grey" => Some(Color4f::new(0.5, 0.5, 0.5, 1.0)),
        "lightgray" | "lightgrey" => Some(Color4f::new(0.83, 0.83, 0.83, 1.0)),
        "darkgray" | "darkgrey" => Some(Color4f::new(0.33, 0.33, 0.33, 1.0)),
        _ => None,
    }
}

/// Parses a CSS border or outline shorthand string into (width, style, color).
///
/// Handles arbitrary token ordering, e.g.:
/// - `"2px dashed #38bdf8"`
/// - `"1px solid red"`
/// - `"3px dotted rgba(255, 255, 255, 0.4)"`
/// - `"none"`
pub fn parse_border_shorthand(s: &str) -> (Option<f32>, Option<BorderStyle>, Option<Color4f>) {
    let mut width = None;
    let mut style = None;
    let mut color = None;

    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_paren = 0;

    for ch in s.chars() {
        if ch == '(' {
            in_paren += 1;
            current.push(ch);
        } else if ch == ')' {
            in_paren -= 1;
            current.push(ch);
        } else if ch.is_whitespace() && in_paren == 0 {
            if !current.trim().is_empty() {
                tokens.push(current.trim().to_string());
                current.clear();
            }
        } else {
            current.push(ch);
        }
    }
    if !current.trim().is_empty() {
        tokens.push(current.trim().to_string());
    }

    for tok in tokens {
        let lower = tok.to_lowercase();
        if let Some(bs) = BorderStyle::from_str_loose(&lower) {
            style = Some(bs);
        } else if let Some(px) = lower.strip_suffix("px") {
            if let Ok(w) = px.trim().parse::<f32>() {
                width = Some(w);
            }
        } else if let Ok(w) = lower.parse::<f32>() {
            width = Some(w);
        } else if let Some(c) = parse_css_color(&tok) {
            color = Some(c);
        }
    }

    (width, style, color)
}

/// Resolves the 4-corner radii `[top-left, top-right, bottom-right, bottom-left]` from style.
pub fn resolve_corner_radii(style: Option<&Style>) -> [f32; 4] {
    let base_r = style
        .and_then(|s| s.border_radius)
        .map(|r| match r {
            LengthPercentage::Points(p) => p,
            _ => 0.0,
        })
        .unwrap_or(0.0);

    let extract_radius = |lp: Option<LengthPercentage>| -> Option<f32> {
        lp.map(|r| match r {
            LengthPercentage::Points(p) => p,
            _ => 0.0,
        })
    };

    let tl = style
        .and_then(|s| extract_radius(s.border_top_left_radius))
        .unwrap_or(base_r);
    let tr = style
        .and_then(|s| extract_radius(s.border_top_right_radius))
        .unwrap_or(base_r);
    let br = style
        .and_then(|s| extract_radius(s.border_bottom_right_radius))
        .unwrap_or(base_r);
    let bl = style
        .and_then(|s| extract_radius(s.border_bottom_left_radius))
        .unwrap_or(base_r);

    [tl, tr, br, bl]
}

/// Resolves complete directional borders from style properties and shorthands.
pub fn resolve_borders(style: Option<&Style>) -> BorderSides {
    let (sh_w, sh_s, sh_c) = style
        .and_then(|s| s.border.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));

    let base_w = sh_w.or(style.and_then(|s| s.border_width_px())).unwrap_or(0.0);
    let base_s = sh_s.or(style.and_then(|s| s.border_style)).unwrap_or(BorderStyle::Solid);
    let base_c = sh_c
        .or_else(|| {
            style.and_then(|s| s.border_color).map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        })
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));

    // Top
    let (t_w, t_s, t_c) = style
        .and_then(|s| s.border_top.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let top = BorderSide {
        width: t_w.or(style.and_then(|s| s.border_top_width_px())).unwrap_or(base_w),
        style: t_s.or(style.and_then(|s| s.border_top_style)).unwrap_or(base_s),
        color: t_c
            .or_else(|| {
                style
                    .and_then(|s| s.border_top_color)
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            })
            .unwrap_or(base_c),
    };

    // Right
    let (r_w, r_s, r_c) = style
        .and_then(|s| s.border_right.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let right = BorderSide {
        width: r_w.or(style.and_then(|s| s.border_right_width_px())).unwrap_or(base_w),
        style: r_s.or(style.and_then(|s| s.border_right_style)).unwrap_or(base_s),
        color: r_c
            .or_else(|| {
                style
                    .and_then(|s| s.border_right_color)
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            })
            .unwrap_or(base_c),
    };

    // Bottom
    let (b_w, b_s, b_c) = style
        .and_then(|s| s.border_bottom.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let bottom = BorderSide {
        width: b_w.or(style.and_then(|s| s.border_bottom_width_px())).unwrap_or(base_w),
        style: b_s.or(style.and_then(|s| s.border_bottom_style)).unwrap_or(base_s),
        color: b_c
            .or_else(|| {
                style
                    .and_then(|s| s.border_bottom_color)
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            })
            .unwrap_or(base_c),
    };

    // Left
    let (l_w, l_s, l_c) = style
        .and_then(|s| s.border_left.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let left = BorderSide {
        width: l_w.or(style.and_then(|s| s.border_left_width_px())).unwrap_or(base_w),
        style: l_s.or(style.and_then(|s| s.border_left_style)).unwrap_or(base_s),
        color: l_c
            .or_else(|| {
                style
                    .and_then(|s| s.border_left_color)
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            })
            .unwrap_or(base_c),
    };

    BorderSides {
        top,
        right,
        bottom,
        left,
    }
}

/// Resolves outline specification from style properties and shorthand.
pub fn resolve_outline(style: Option<&Style>) -> Option<OutlineSpec> {
    let (sh_w, sh_s, sh_c) = style
        .and_then(|s| s.outline.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));

    let width = sh_w.or(style.and_then(|s| s.outline_width_px())).unwrap_or(0.0);
    let style_val = sh_s.or(style.and_then(|s| s.outline_style)).unwrap_or(BorderStyle::Solid);
    let color = sh_c
        .or_else(|| {
            style
                .and_then(|s| s.outline_color)
                .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        })
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
    let offset = style.and_then(|s| s.outline_offset_px()).unwrap_or(0.0);

    let spec = OutlineSpec {
        width,
        color,
        style: style_val,
        offset,
    };

    if spec.is_visible() {
        Some(spec)
    } else {
        None
    }
}

/// Applies dash or dot path effect and stroke cap to the given Skia paint.
pub fn apply_border_style_to_paint(paint: &mut Paint, style: BorderStyle, stroke_width: f32) {
    match style {
        BorderStyle::Solid => {
            paint.set_path_effect(None);
        }
        BorderStyle::Dashed => {
            let dash = (stroke_width * 3.0).max(8.0);
            let gap = (stroke_width * 1.5).max(4.0);
            if let Some(effect) = skia_safe::PathEffect::dash(&[dash, gap], 0.0) {
                paint.set_path_effect(effect);
            }
        }
        BorderStyle::Dotted => {
            let gap = (stroke_width * 2.2).max(6.0);
            paint.set_stroke_cap(PaintCap::Round);
            if let Some(effect) = skia_safe::PathEffect::dash(&[0.1, gap], 0.0) {
                paint.set_path_effect(effect);
            }
        }
        BorderStyle::Double | BorderStyle::None | BorderStyle::Hidden => {
            paint.set_path_effect(None);
        }
    }
}

/// Renders borders (uniform RRect or directional blueprint strokes) onto canvas.
pub fn render_borders(
    canvas: &Canvas,
    rect: Rect,
    rrect: RRect,
    borders: &BorderSides,
    radii: [f32; 4],
) {
    if !borders.has_border() {
        return;
    }

    if borders.is_uniform() {
        let side = borders.top;
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(side.width);
        paint.set_color4f(side.color, None);
        paint.set_anti_alias(true);

        apply_border_style_to_paint(&mut paint, side.style, side.width);

        if side.style == BorderStyle::Double && side.width >= 3.0 {
            let sub_w = side.width / 3.0;
            paint.set_stroke_width(sub_w);
            canvas.draw_rrect(rrect, &paint);
            let inner_rrect = rrect.with_inset((sub_w * 2.0, sub_w * 2.0));
            canvas.draw_rrect(inner_rrect, &paint);
        } else {
            canvas.draw_rrect(rrect, &paint);
        }
        return;
    }

    // Directional (non-uniform) borders: render individual edge segments
    let [tl, tr, br, bl] = radii;

    // 1. Top Edge
    if borders.top.is_visible() {
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(borders.top.width);
        paint.set_color4f(borders.top.color, None);
        paint.set_anti_alias(true);
        apply_border_style_to_paint(&mut paint, borders.top.style, borders.top.width);

        let y = rect.top() + borders.top.width * 0.5;
        let x0 = rect.left() + tl;
        let x1 = rect.right() - tr;
        if borders.top.style == BorderStyle::Double && borders.top.width >= 3.0 {
            let sub_w = borders.top.width / 3.0;
            paint.set_stroke_width(sub_w);
            canvas.draw_line(Point::new(x0, rect.top() + sub_w * 0.5), Point::new(x1, rect.top() + sub_w * 0.5), &paint);
            canvas.draw_line(Point::new(x0, rect.top() + sub_w * 2.5), Point::new(x1, rect.top() + sub_w * 2.5), &paint);
        } else {
            canvas.draw_line(Point::new(x0, y), Point::new(x1, y), &paint);
        }
    }

    // 2. Right Edge
    if borders.right.is_visible() {
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(borders.right.width);
        paint.set_color4f(borders.right.color, None);
        paint.set_anti_alias(true);
        apply_border_style_to_paint(&mut paint, borders.right.style, borders.right.width);

        let x = rect.right() - borders.right.width * 0.5;
        let y0 = rect.top() + tr;
        let y1 = rect.bottom() - br;
        if borders.right.style == BorderStyle::Double && borders.right.width >= 3.0 {
            let sub_w = borders.right.width / 3.0;
            paint.set_stroke_width(sub_w);
            canvas.draw_line(Point::new(rect.right() - sub_w * 0.5, y0), Point::new(rect.right() - sub_w * 0.5, y1), &paint);
            canvas.draw_line(Point::new(rect.right() - sub_w * 2.5, y0), Point::new(rect.right() - sub_w * 2.5, y1), &paint);
        } else {
            canvas.draw_line(Point::new(x, y0), Point::new(x, y1), &paint);
        }
    }

    // 3. Bottom Edge
    if borders.bottom.is_visible() {
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(borders.bottom.width);
        paint.set_color4f(borders.bottom.color, None);
        paint.set_anti_alias(true);
        apply_border_style_to_paint(&mut paint, borders.bottom.style, borders.bottom.width);

        let y = rect.bottom() - borders.bottom.width * 0.5;
        let x0 = rect.right() - br;
        let x1 = rect.left() + bl;
        if borders.bottom.style == BorderStyle::Double && borders.bottom.width >= 3.0 {
            let sub_w = borders.bottom.width / 3.0;
            paint.set_stroke_width(sub_w);
            canvas.draw_line(Point::new(x1, rect.bottom() - sub_w * 0.5), Point::new(x0, rect.bottom() - sub_w * 0.5), &paint);
            canvas.draw_line(Point::new(x1, rect.bottom() - sub_w * 2.5), Point::new(x0, rect.bottom() - sub_w * 2.5), &paint);
        } else {
            canvas.draw_line(Point::new(x1, y), Point::new(x0, y), &paint);
        }
    }

    // 4. Left Edge
    if borders.left.is_visible() {
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(borders.left.width);
        paint.set_color4f(borders.left.color, None);
        paint.set_anti_alias(true);
        apply_border_style_to_paint(&mut paint, borders.left.style, borders.left.width);

        let x = rect.left() + borders.left.width * 0.5;
        let y0 = rect.bottom() - bl;
        let y1 = rect.top() + tl;
        if borders.left.style == BorderStyle::Double && borders.left.width >= 3.0 {
            let sub_w = borders.left.width / 3.0;
            paint.set_stroke_width(sub_w);
            canvas.draw_line(Point::new(rect.left() + sub_w * 0.5, y1), Point::new(rect.left() + sub_w * 0.5, y0), &paint);
            canvas.draw_line(Point::new(rect.left() + sub_w * 2.5, y1), Point::new(rect.left() + sub_w * 2.5, y0), &paint);
        } else {
            canvas.draw_line(Point::new(x, y1), Point::new(x, y0), &paint);
        }
    }
}

/// Renders framing outline outside or offset from border-box.
pub fn render_outline(
    canvas: &Canvas,
    rect: Rect,
    outline: &OutlineSpec,
    radii: [f32; 4],
) {
    if !outline.is_visible() {
        return;
    }

    let outset = outline.offset + outline.width * 0.5;
    let outline_rect = rect.with_outset((outset, outset));

    let r_tl = (radii[0] + outline.offset).max(0.0);
    let r_tr = (radii[1] + outline.offset).max(0.0);
    let r_br = (radii[2] + outline.offset).max(0.0);
    let r_bl = (radii[3] + outline.offset).max(0.0);

    let outline_rrect = RRect::new_rect_radii(
        outline_rect,
        &[
            Point::new(r_tl, r_tl),
            Point::new(r_tr, r_tr),
            Point::new(r_br, r_br),
            Point::new(r_bl, r_bl),
        ],
    );

    let mut paint = Paint::default();
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(outline.width);
    paint.set_color4f(outline.color, None);
    paint.set_anti_alias(true);

    apply_border_style_to_paint(&mut paint, outline.style, outline.width);

    if outline.style == BorderStyle::Double && outline.width >= 3.0 {
        let sub_w = outline.width / 3.0;
        paint.set_stroke_width(sub_w);
        canvas.draw_rrect(outline_rrect, &paint);
        let inner_rrect = outline_rrect.with_inset((sub_w * 2.0, sub_w * 2.0));
        canvas.draw_rrect(inner_rrect, &paint);
    } else {
        canvas.draw_rrect(outline_rrect, &paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_border_shorthand() {
        let (w, s, c) = parse_border_shorthand("2px dashed #38bdf8");
        assert_eq!(w, Some(2.0));
        assert_eq!(s, Some(BorderStyle::Dashed));
        assert!(c.is_some());

        let (w2, s2, c2) = parse_border_shorthand("4px dotted rgba(255, 0, 0, 0.5)");
        assert_eq!(w2, Some(4.0));
        assert_eq!(s2, Some(BorderStyle::Dotted));
        let c2 = c2.unwrap();
        assert_eq!(c2.r, 1.0);
        assert_eq!(c2.a, 0.5);

        let (w3, s3, _) = parse_border_shorthand("none");
        assert_eq!(s3, Some(BorderStyle::None));
        assert!(w3.is_none());
    }

    #[test]
    fn test_resolve_directional_borders() {
        let mut style = Style::default();
        style.border = Some("1px solid #111111".to_string());
        style.border_top = Some("4px dashed #38bdf8".to_string());
        style.border_bottom_width = Some(8.0.into());

        let resolved = resolve_borders(Some(&style));
        assert_eq!(resolved.top.width, 4.0);
        assert_eq!(resolved.top.style, BorderStyle::Dashed);
        assert_eq!(resolved.right.width, 1.0);
        assert_eq!(resolved.right.style, BorderStyle::Solid);
        assert_eq!(resolved.bottom.width, 8.0);
        assert_eq!(resolved.left.width, 1.0);
        assert!(!resolved.is_uniform());
    }

    #[test]
    fn test_resolve_outline_spec() {
        let mut style = Style::default();
        style.outline = Some("3px dotted #ec4899".to_string());
        style.outline_offset = Some(6.0.into());

        let outline = resolve_outline(Some(&style)).unwrap();
        assert_eq!(outline.width, 3.0);
        assert_eq!(outline.style, BorderStyle::Dotted);
        assert_eq!(outline.offset, 6.0);
        assert!(outline.is_visible());
    }
}
