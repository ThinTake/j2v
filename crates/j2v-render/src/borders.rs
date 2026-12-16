use j2v_types::style::{BorderStyle, Style};
use j2v_types::values::{Color, LengthPercentage};
use skia_safe::{
    Canvas, ClipOp, Color4f, Paint, PaintCap, PaintStyle, Path, PathBuilder, PathFillType, PathOp,
    Point, RRect, Rect,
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
    // Canonical path: `Color::parse` now uses linebender CSS Color 4
    // (148 names, space-separated rgb/hsl, oklab/oklch, color-mix, P3).
    if let Some(c) = Color::parse(s) {
        return Some(Color4f::new(c.r, c.g, c.b, c.a));
    }
    // Legacy extras not in CSS spec but used by fixtures.
    match s.trim().to_lowercase().as_str() {
        "lightgray" | "lightgrey" => Some(Color4f::new(0.83, 0.83, 0.83, 1.0)),
        "darkgray" | "darkgrey" => Some(Color4f::new(0.33, 0.33, 0.33, 1.0)),
        "lime" => Some(Color4f::new(0.0, 1.0, 0.0, 1.0)),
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

/// Resolves a single border-radius token against the box size.
///
/// CSS percentages for `border-radius` are relative to the box dimensions.
/// The renderer uses a single radius per corner (`RRect` circular corners), so
/// percentages resolve against the shorter side. This keeps `999px` and `50%`
/// pills visually equivalent without turning a radius into zero.
#[inline]
pub fn resolve_radius(lp: LengthPercentage, width: f32, height: f32) -> f32 {
    match lp {
        LengthPercentage::Points(p) => p,
        LengthPercentage::Percent(pct) => pct * width.min(height).max(0.0),
        LengthPercentage::Calc(c) => c.evaluate(width.min(height).max(0.0)),
        LengthPercentage::Relative(_) => 0.0,
    }
}

/// Resolves the 4-corner radii `[top-left, top-right, bottom-right, bottom-left]`
/// from style without box dimensions. Percentage radii resolve to `0` here;
/// callers that know the box size should use [`resolve_corner_radii_for_size`].
pub fn resolve_corner_radii(style: Option<&Style>) -> [f32; 4] {
    resolve_corner_radii_for_size(style, 0.0, 0.0)
}

/// Resolves the 4-corner radii against the node's border-box size.
pub fn resolve_corner_radii_for_size(
    style: Option<&Style>,
    width: f32,
    height: f32,
) -> [f32; 4] {
    let base_r = style
        .and_then(|s| s.border_radius.clone())
        .map(|r| resolve_radius(r, width, height))
        .unwrap_or(0.0);

    let extract_radius = |lp: Option<LengthPercentage>| -> Option<f32> {
        lp.map(|r| resolve_radius(r, width, height))
    };

    // shortcut: elliptical vertical radii (`border_top_left_radius_y`)
    // are parsed/serialized but the painter API takes one radius per
    // corner; upgrade to per-axis radii if elliptical painting matters.
    let tl = style
        .and_then(|s| extract_radius(s.border_top_left_radius.clone()))
        .unwrap_or(base_r);
    let tr = style
        .and_then(|s| extract_radius(s.border_top_right_radius.clone()))
        .unwrap_or(base_r);
    let br = style
        .and_then(|s| extract_radius(s.border_bottom_right_radius.clone()))
        .unwrap_or(base_r);
    let bl = style
        .and_then(|s| extract_radius(s.border_bottom_left_radius.clone()))
        .unwrap_or(base_r);

    [tl, tr, br, bl]
}

/// Resolves complete directional borders from style properties and shorthands.
pub fn resolve_borders(style: Option<&Style>) -> BorderSides {
    let (sh_w, sh_s, sh_c) = style
        .and_then(|s| s.border.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));

    // Longhands are more specific than the `border` shorthand: a JSON style
    // can carry both (e.g. `border: "4px solid #4ade80"` plus `borderColor`),
    // and the longhand is what property animations mutate at runtime.
    let base_w = style.and_then(|s| s.border_width_px()).or(sh_w).unwrap_or(0.0);
    let base_s = style.and_then(|s| s.border_style).or(sh_s).unwrap_or(BorderStyle::Solid);
    let base_c = style
        .and_then(|s| s.border_color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .or(sh_c)
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));

    // Top
    let (t_w, t_s, t_c) = style
        .and_then(|s| s.border_top.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let top = BorderSide {
        width: style
            .and_then(|s| s.border_top_width_px())
            .or(t_w)
            .unwrap_or(base_w),
        style: style
            .and_then(|s| s.border_top_style)
            .or(t_s)
            .unwrap_or(base_s),
        color: style
            .and_then(|s| s.border_top_color)
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            .or(t_c)
            .unwrap_or(base_c),
    };

    // Right
    let (r_w, r_s, r_c) = style
        .and_then(|s| s.border_right.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let right = BorderSide {
        width: style
            .and_then(|s| s.border_right_width_px())
            .or(r_w)
            .unwrap_or(base_w),
        style: style
            .and_then(|s| s.border_right_style)
            .or(r_s)
            .unwrap_or(base_s),
        color: style
            .and_then(|s| s.border_right_color)
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            .or(r_c)
            .unwrap_or(base_c),
    };

    // Bottom
    let (b_w, b_s, b_c) = style
        .and_then(|s| s.border_bottom.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let bottom = BorderSide {
        width: style
            .and_then(|s| s.border_bottom_width_px())
            .or(b_w)
            .unwrap_or(base_w),
        style: style
            .and_then(|s| s.border_bottom_style)
            .or(b_s)
            .unwrap_or(base_s),
        color: style
            .and_then(|s| s.border_bottom_color)
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            .or(b_c)
            .unwrap_or(base_c),
    };

    // Left
    let (l_w, l_s, l_c) = style
        .and_then(|s| s.border_left.as_deref())
        .map(parse_border_shorthand)
        .unwrap_or((None, None, None));
    let left = BorderSide {
        width: style
            .and_then(|s| s.border_left_width_px())
            .or(l_w)
            .unwrap_or(base_w),
        style: style
            .and_then(|s| s.border_left_style)
            .or(l_s)
            .unwrap_or(base_s),
        color: style
            .and_then(|s| s.border_left_color)
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            .or(l_c)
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

    // Same cascade rule as borders: longhands override the shorthand.
    let width = style.and_then(|s| s.outline_width_px()).or(sh_w).unwrap_or(0.0);
    let style_val = style.and_then(|s| s.outline_style).or(sh_s).unwrap_or(BorderStyle::Solid);
    let color = style
        .and_then(|s| s.outline_color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .or(sh_c)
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

/// Resolved `column-rule` paint spec (Phase 8 multi-column).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColumnRuleSpec {
    pub width: f32,
    pub color: Color4f,
    pub style: BorderStyle,
}

impl ColumnRuleSpec {
    pub fn is_visible(&self) -> bool {
        self.width > 0.0
            && self.color.a > 0.0
            && self.style != BorderStyle::None
            && self.style != BorderStyle::Hidden
    }
}

fn column_rule_width_px(raw: Option<&str>) -> f32 {
    match raw {
        None => 3.0,
        Some(w) => match w.trim().to_ascii_lowercase().as_str() {
            "thin" => 1.0,
            "medium" => 3.0,
            "thick" => 5.0,
            other => other
                .trim_end_matches("px")
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite() && *v >= 0.0)
                .unwrap_or(0.0),
        },
    }
}

/// Resolves the effective column count for a multi-column container from
/// already-computed style fields (no CSS parsing beyond canonical numbers).
pub fn effective_column_count(style: &Style, content_width: f32) -> usize {
    let gap = match &style.column_gap {
        Some(LengthPercentage::Points(p)) => p.max(0.0),
        Some(LengthPercentage::Percent(p)) => (p * content_width).max(0.0),
        Some(LengthPercentage::Calc(c)) => c.evaluate(content_width).max(0.0),
        _ => 0.0,
    };
    let count = style
        .column_count
        .as_deref()
        .and_then(|c| c.trim().parse::<usize>().ok())
        .filter(|n| *n >= 1);
    let width = match &style.column_width {
        Some(j2v_types::values::LengthPercentageAuto::Points(p)) if *p > 0.0 => Some(*p),
        Some(j2v_types::values::LengthPercentageAuto::Calc(c)) => {
            let v = c.evaluate(content_width);
            if v > 0.0 { Some(v) } else { None }
        }
        _ => None,
    };
    let from_width = width.map(|w| {
        if w + gap <= 0.0 {
            1
        } else {
            (((content_width + gap) / (w + gap)).floor() as usize).max(1)
        }
    });
    match (count, from_width) {
        (Some(c), Some(f)) => c.min(f).max(1),
        (Some(c), None) => c,
        (None, Some(f)) => f,
        (None, None) => 1,
    }
}

/// X positions (relative to content-box left) of column rules, centered in
/// each inter-column gap.
pub fn column_rule_positions(content_width: f32, gap: f32, count: usize) -> Vec<f32> {
    if count < 2 || content_width <= 0.0 {
        return Vec::new();
    }
    let col_w = (content_width - (count as f32 - 1.0) * gap) / count as f32;
    (1..count)
        .map(|i| i as f32 * (col_w + gap) - gap / 2.0)
        .filter(|x| *x > 0.0 && *x < content_width)
        .collect()
}

/// Resolves the `column-rule` paint spec, if any rule would be visible.
pub fn resolve_column_rule(style: Option<&Style>) -> Option<ColumnRuleSpec> {
    let s = style?;
    let rule_style = s.column_rule_style.unwrap_or(BorderStyle::None);
    let color = s
        .column_rule_color
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .or_else(|| s.color.map(|c| Color4f::new(c.r, c.g, c.b, c.a)))
        .unwrap_or_else(|| Color4f::new(0.0, 0.0, 0.0, 1.0));
    let spec = ColumnRuleSpec {
        width: column_rule_width_px(s.column_rule_width.as_deref()),
        color,
        style: rule_style,
    };
    if spec.is_visible() {
        Some(spec)
    } else {
        None
    }
}

/// Subtracts `bands` (y intervals) from `[top, bottom]`, returning the
/// surviving vertical segments in order. HTML Phase 1: a
/// `column-span: all` spanner's y-band is removed so the rule splits
/// above/below the spanner instead of painting through it.
pub fn subtract_y_bands(top: f32, bottom: f32, bands: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut segments = vec![(top, bottom)];
    for &(band_top, band_bottom) in bands {
        let mut next = Vec::new();
        for (seg_top, seg_bottom) in segments {
            if band_bottom <= seg_top || band_top >= seg_bottom {
                next.push((seg_top, seg_bottom));
                continue;
            }
            if band_top > seg_top {
                next.push((seg_top, band_top));
            }
            if band_bottom < seg_bottom {
                next.push((band_bottom, seg_bottom));
            }
        }
        segments = next;
        if segments.is_empty() {
            break;
        }
    }
    segments
        .into_iter()
        .filter(|(t, b)| *b > *t)
        .collect()
}

/// Paints the UA `<hr>` rule: a crisp 1px horizontal line through the
/// vertical center of `rect`, in `color` (fallback `#888888` at 50% alpha).
pub fn paint_hr_ua_rule(canvas: &Canvas, rect: Rect, color: Option<Color4f>) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let color = color.unwrap_or_else(|| {
        let v = 0x88 as f32 / 255.0;
        Color4f::new(v, v, v, 0.5)
    });
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(1.0);
    paint.set_color4f(color, None);
    // Half-pixel snap keeps the 1px stroke crisp (no 50% smear).
    let y = rect.top() + (rect.height() / 2.0).floor() + 0.5;
    canvas.draw_line(
        Point::new(rect.left(), y),
        Point::new(rect.right(), y),
        &paint,
    );
}

/// Computes the top-border cutout rectangle behind a `<fieldset>`'s `<legend>`
/// (expanded horizontally by `pad_x` on each side and clamped to `fieldset_rect`).
pub fn legend_top_border_cutout_rect(
    fieldset_rect: Rect,
    legend_rect: Rect,
    top_border_width: f32,
    pad_x: f32,
) -> Option<Rect> {
    if top_border_width <= 0.0 || fieldset_rect.width() <= 0.0 {
        return None;
    }
    let left = (legend_rect.left() - pad_x).max(fieldset_rect.left());
    let right = (legend_rect.right() + pad_x).min(fieldset_rect.right());
    if right <= left {
        return None;
    }
    Some(Rect::from_xywh(
        left,
        fieldset_rect.top() - 1.0,
        right - left,
        top_border_width + 1.0,
    ))
}

/// HTML Phase 3 `<fieldset>`/`<legend>`: clips out the top border stroke
/// behind the legend's bounding rect (expanded by `pad_x` on each side) using
/// `ClipOp::Difference`, leaving underlying scene/box backgrounds, other
/// border sides, and rounded corners untouched. Call inside a `canvas.save()`
/// / `canvas.restore()` pair *before* painting the fieldset border.
pub fn cutout_top_border_behind_legend(
    canvas: &Canvas,
    fieldset_rect: Rect,
    legend_rect: Rect,
    top_border_width: f32,
    pad_x: f32,
) {
    if let Some(cut) =
        legend_top_border_cutout_rect(fieldset_rect, legend_rect, top_border_width, pad_x)
    {
        canvas.clip_rect(cut, ClipOp::Difference, false);
    }
}

/// Paints vertical `column-rule` lines centered in each column gap of the
/// content rect. Styles follow border painting (dash/dot path effects,
/// double as a pair of lines).
pub fn paint_column_rules(canvas: &Canvas, content: Rect, style: Option<&Style>) {
    paint_column_rules_excluding(canvas, content, style, &[]);
}

/// Like [`paint_column_rules`], but vertical segments intersecting any
/// `excluded` rect (a `column-span: all` spanner's box, in the same
/// coordinate space as `content`) are clipped away.
pub fn paint_column_rules_excluding(
    canvas: &Canvas,
    content: Rect,
    style: Option<&Style>,
    excluded: &[Rect],
) {
    let Some(s) = style else { return };
    let Some(spec) = resolve_column_rule(style) else {
        return;
    };
    let gap = match &s.column_gap {
        Some(LengthPercentage::Points(p)) => p.max(0.0),
        Some(LengthPercentage::Percent(p)) => (p * content.width()).max(0.0),
        Some(LengthPercentage::Calc(c)) => c.evaluate(content.width()).max(0.0),
        _ => 0.0,
    };
    let count = effective_column_count(s, content.width());
    let positions = column_rule_positions(content.width(), gap, count);
    if positions.is_empty() {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(spec.width);
    paint.set_color4f(spec.color, None);
    apply_border_style_to_paint(&mut paint, spec.style, spec.width);
    let (top, bottom) = (content.top(), content.bottom());
    for rel_x in positions {
        let x = content.left() + rel_x;
        // Clip segments whose x falls inside a spanner rect (same coords).
        let bands: Vec<(f32, f32)> = excluded
            .iter()
            .filter(|r| x >= r.left() && x <= r.right())
            .map(|r| (r.top(), r.bottom()))
            .collect();
        let segments = subtract_y_bands(top, bottom, &bands);
        for (seg_top, seg_bottom) in segments {
            if spec.style == BorderStyle::Double {
                let half = (spec.width / 3.0).max(0.5);
                canvas.draw_line(
                    Point::new(x - half, seg_top),
                    Point::new(x - half, seg_bottom),
                    &paint,
                );
                canvas.draw_line(
                    Point::new(x + half, seg_top),
                    Point::new(x + half, seg_bottom),
                    &paint,
                );
            } else {
                canvas.draw_line(
                    Point::new(x, seg_top),
                    Point::new(x, seg_bottom),
                    &paint,
                );
            }
        }
    }
}

/// Applies dash or dot path effect and stroke cap to the given Skia paint.
pub fn apply_border_style_to_paint(paint: &mut Paint, style: BorderStyle, stroke_width: f32) {
    match style {
        // `auto` (outline focus ring) and the 3D styles paint as solid.
        BorderStyle::Solid
        | BorderStyle::Auto
        | BorderStyle::Groove
        | BorderStyle::Ridge
        | BorderStyle::Inset
        | BorderStyle::Outset => {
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

/// Identifier for one of the four sides of a border box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorderEdge {
    Top,
    Right,
    Bottom,
    Left,
}

impl BorderEdge {
    /// Paint order used by [`render_borders`].
    pub const ALL: [BorderEdge; 4] = [
        BorderEdge::Top,
        BorderEdge::Right,
        BorderEdge::Bottom,
        BorderEdge::Left,
    ];
}

/// Per-side widths as `[top, right, bottom, left]`.
fn side_widths(borders: &BorderSides) -> [f32; 4] {
    [
        borders.top.width,
        borders.right.width,
        borders.bottom.width,
        borders.left.width,
    ]
}

/// Clamps per-side widths so opposite sides never overlap: CSS scales the inner
/// border edge down rather than letting it collapse.
pub fn clamp_widths(rect: Rect, widths: [f32; 4]) -> [f32; 4] {
    let mut w = widths.map(|x| x.max(0.0));
    let vertical = w[0] + w[2];
    if vertical > rect.height() && vertical > 0.0 {
        let scale = rect.height() / vertical;
        w[0] *= scale;
        w[2] *= scale;
    }
    let horizontal = w[1] + w[3];
    if horizontal > rect.width() && horizontal > 0.0 {
        let scale = rect.width() / horizontal;
        w[1] *= scale;
        w[3] *= scale;
    }
    w
}

/// Inner border edge (CSS): `rect` inset by `[top, right, bottom, left]`, with
/// each corner radius shrinking by the inset applied on its own axis. The inner
/// curve turns elliptical whenever the two sides meeting at a corner differ in
/// width — exactly what a browser paints.
pub fn inset_rrect(rect: Rect, radii: [f32; 4], insets: [f32; 4]) -> Option<RRect> {
    let inner = Rect::from_ltrb(
        rect.left + insets[3],
        rect.top + insets[0],
        rect.right - insets[1],
        rect.bottom - insets[2],
    );
    if inner.width() <= 0.0 || inner.height() <= 0.0 {
        return None;
    }
    let [tl, tr, br, bl] = radii;
    let points = [
        Point::new((tl - insets[3]).max(0.0), (tl - insets[0]).max(0.0)),
        Point::new((tr - insets[1]).max(0.0), (tr - insets[0]).max(0.0)),
        Point::new((br - insets[1]).max(0.0), (br - insets[2]).max(0.0)),
        Point::new((bl - insets[3]).max(0.0), (bl - insets[2]).max(0.0)),
    ];
    Some(RRect::new_rect_radii(inner, &points))
}

/// The area borders may occupy: the outer border edge minus the inner border edge.
fn ring_path(outer: RRect, inner: RRect) -> Path {
    let mut builder = PathBuilder::new();
    builder.set_fill_type(PathFillType::EvenOdd);
    builder.add_rrect(outer, None, None);
    builder.add_rrect(inner, None, None);
    builder.detach()
}

/// One of the four corners of the border box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

impl BorderEdge {
    /// The two corners bounding this side, in clockwise box order.
    fn corners(self) -> (Corner, Corner) {
        match self {
            BorderEdge::Top => (Corner::TopLeft, Corner::TopRight),
            BorderEdge::Right => (Corner::TopRight, Corner::BottomRight),
            BorderEdge::Bottom => (Corner::BottomRight, Corner::BottomLeft),
            BorderEdge::Left => (Corner::BottomLeft, Corner::TopLeft),
        }
    }
}

/// Outer and inner corner points of the border box at `corner`. The CSS join
/// line that splits a corner between its two sides runs between these two points.
fn corner_points(rect: Rect, widths: [f32; 4], corner: Corner) -> (Point, Point) {
    let [top, right, bottom, left] = widths;
    match corner {
        Corner::TopLeft => (
            Point::new(rect.left, rect.top),
            Point::new(rect.left + left, rect.top + top),
        ),
        Corner::TopRight => (
            Point::new(rect.right, rect.top),
            Point::new(rect.right - right, rect.top + top),
        ),
        Corner::BottomRight => (
            Point::new(rect.right, rect.bottom),
            Point::new(rect.right - right, rect.bottom - bottom),
        ),
        Corner::BottomLeft => (
            Point::new(rect.left, rect.bottom),
            Point::new(rect.left + left, rect.bottom - bottom),
        ),
    }
}

/// Region owned by one side: the area between its outer edge and the two CSS join
/// lines, i.e. the ring restricted to the wedge that both joining sides agree on.
fn side_wedge(rect: Rect, widths: [f32; 4], edge: BorderEdge) -> Option<Path> {
    let (start, end) = edge.corners();
    let (p1, inner1) = corner_points(rect, widths, start);
    let (p2, inner2) = corner_points(rect, widths, end);

    let direction = |from: Point, to: Point| {
        let dx = to.x - from.x;
        let dy = to.y - from.y;
        let len = (dx * dx + dy * dy).sqrt();
        (len > f32::EPSILON).then(|| Point::new(dx / len, dy / len))
    };
    let d1 = direction(p1, inner1)?;
    let d2 = direction(p2, inner2)?;

    // Follow both join lines inwards, but stop where they cross so the wedge
    // stays a simple convex polygon.
    let cross = |a: Point, b: Point| a.x * b.y - a.y * b.x;
    let bound = rect.width() + rect.height();
    let mut reach = bound;
    let denom = cross(d1, d2);
    if denom.abs() > 1e-6 {
        let delta = Point::new(p2.x - p1.x, p2.y - p1.y);
        let t1 = cross(delta, d2) / denom;
        let t2 = cross(delta, d1) / denom;
        if t1 > 0.0 && t2 > 0.0 {
            reach = reach.min(t1.min(t2));
        }
    }
    if reach <= 0.0 {
        return None;
    }

    let extend = |p: Point, d: Point| Point::new(p.x + d.x * reach, p.y + d.y * reach);
    let mut builder = PathBuilder::new();
    builder.move_to(p1);
    builder.line_to(p2);
    builder.line_to(extend(p2, d2));
    builder.line_to(extend(p1, d1));
    builder.close();
    Some(builder.detach())
}

/// Paints a single side within the band between the outer and inner border
/// edges: a stroke centred on the middle of the band (`solid` / `dashed` /
/// `dotted`), or two offset strokes for `double`. The caller has already clipped
/// the canvas to that side's region.
fn stroke_side(canvas: &Canvas, rect: Rect, radii: [f32; 4], widths: [f32; 4], side: &BorderSide) {
    let mut paint = Paint::default();
    paint.set_style(PaintStyle::Stroke);
    paint.set_color4f(side.color, None);
    paint.set_anti_alias(true);

    if side.style == BorderStyle::Double && side.width >= 3.0 {
        // Two lines of w/3 separated by a w/3 gap (CSS `double`).
        paint.set_stroke_width(side.width / 3.0);
        for factor in [1.0 / 6.0, 5.0 / 6.0] {
            if let Some(contour) = inset_rrect(rect, radii, widths.map(|w| w * factor)) {
                canvas.draw_rrect(contour, &paint);
            }
        }
        return;
    }

    paint.set_stroke_width(side.width);
    apply_border_style_to_paint(&mut paint, side.style, side.width);
    if let Some(contour) = inset_rrect(rect, radii, widths.map(|w| w * 0.5)) {
        canvas.draw_rrect(contour, &paint);
    }
}

/// Resolved `border-image` paint inputs (built by the painter from the
/// `border-image-*` longhands; `None` fields fall back to initial values).
#[derive(Debug, Clone, Default)]
pub struct BorderImageSpec {
    pub image: Option<skia_safe::Image>,
    pub gradient: Option<crate::gradient::LinearGradientSpec>,
    pub slice: Option<String>,
    pub width: Option<String>,
    pub outset: Option<String>,
    pub repeat: Option<String>,
    pub fill: bool,
}

/// Expands a 1–4 token list into `[top, right, bottom, left]`.
fn expand_trbl(tokens: &[String], default: &str) -> [String; 4] {
    let pick = |i: usize| -> String {
        match tokens.len() {
            0 => default.to_string(),
            1 => tokens[0].clone(),
            2 => tokens[i % 2].clone(),
            3 => tokens[[0, 1, 2, 1][i]].clone(),
            _ => tokens[i.min(3)].clone(),
        }
    };
    [pick(0), pick(1), pick(2), pick(3)]
}

fn split_border_image_tokens(value: Option<&str>) -> Vec<String> {
    value
        .map(|v| v.split_whitespace().map(|s| s.to_string()).collect())
        .unwrap_or_default()
}

/// Resolves one slice token (number = source px, `%` = of the source size).
fn resolve_slice_token(tok: &str, source_len: f32) -> f32 {
    let t = tok.trim();
    if t.to_ascii_lowercase().starts_with("calc(") {
        return resolve_border_image_calc(t, source_len);
    }
    if let Some(p) = t.strip_suffix('%') {
        return p.trim().parse::<f32>().map_or(0.0, |v| (v / 100.0 * source_len).max(0.0));
    }
    let t = t.strip_suffix("px").unwrap_or(t);
    t.trim().parse::<f32>().map_or(0.0, |v| v.max(0.0))
}

/// Resolves one `border-image-width` token against its border width and
/// the border-image area size (`auto` uses the border width itself).
fn resolve_width_token(tok: &str, border_w: f32, area_len: f32) -> f32 {
    let t = tok.trim();
    if t.eq_ignore_ascii_case("auto") {
        return border_w.max(0.0);
    }
    if t.to_ascii_lowercase().starts_with("calc(") {
        return resolve_border_image_calc(t, area_len).max(0.0);
    }
    if let Some(p) = t.strip_suffix('%') {
        return p.trim().parse::<f32>().map_or(0.0, |v| (v / 100.0 * area_len).max(0.0));
    }
    if let Some(px) = t.strip_suffix("px") {
        return px.trim().parse::<f32>().map_or(0.0, |v| v.max(0.0));
    }
    // Plain number: multiple of the used border width.
    t.parse::<f32>().map_or(0.0, |v| (v * border_w).max(0.0))
}

/// Resolves one `border-image-outset` token (number = multiple of the
/// corresponding border-image width; length = px).
fn resolve_outset_token(tok: &str, image_w: f32) -> f32 {
    let t = tok.trim();
    if t.to_ascii_lowercase().starts_with("calc(") {
        return resolve_border_image_calc(t, image_w).max(0.0);
    }
    if let Some(px) = t.strip_suffix("px") {
        return px.trim().parse::<f32>().map_or(0.0, |v| v.max(0.0));
    }
    if t.ends_with('%') {
        return 0.0;
    }
    t.parse::<f32>().map_or(0.0, |v| (v * image_w).max(0.0))
}

/// Evaluates a simple `calc()` of `%`/`px`/unitless terms against `ref_len`.
fn resolve_border_image_calc(tok: &str, ref_len: f32) -> f32 {
    let inner = tok.trim().strip_prefix("calc(").and_then(|s| s.strip_suffix(')')).unwrap_or("");
    let mut total = 0.0f32;
    let mut sign = 1.0f32;
    let mut term = String::new();
    let flush = |term: &str, sign: f32, total: &mut f32| {
        let t = term.trim();
        if t.is_empty() {
            return;
        }
        let v = if let Some(p) = t.strip_suffix('%') {
            p.trim().parse::<f32>().unwrap_or(0.0) / 100.0 * ref_len
        } else if let Some(p) = t.strip_suffix("px") {
            p.trim().parse::<f32>().unwrap_or(0.0)
        } else {
            t.parse::<f32>().unwrap_or(0.0)
        };
        *total += sign * v;
    };
    for ch in inner.chars() {
        match ch {
            '+' | '-' => {
                flush(&term, sign, &mut total);
                term.clear();
                sign = if ch == '-' { -1.0 } else { 1.0 };
            }
            c => term.push(c),
        }
    }
    flush(&term, sign, &mut total);
    total
}

/// Paints one nine-patch region (image sub-rect stretched into `dest`, or
/// a gradient shader built over `dest`).
fn paint_border_image_region(
    canvas: &Canvas,
    spec: &BorderImageSpec,
    src: Rect,
    dest: Rect,
) {
    if dest.width() <= 0.0 || dest.height() <= 0.0 {
        return;
    }
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if let Some(img) = &spec.image {
        canvas.draw_image_rect(
            img,
            Some((&src, skia_safe::canvas::SrcRectConstraint::Strict)),
            dest,
            &paint,
        );
        return;
    }
    if let Some(grad) = &spec.gradient {
        if let Some(shader) = crate::gradient::create_gradient_shader(grad, dest) {
            paint.set_shader(shader);
            paint.set_dither(true);
            canvas.draw_rect(dest, &paint);
        }
    }
}

/// Tiles one edge region along its axis per the repeat mode (`stretch`
/// paints once; `repeat`/`round`/`space` tile the natural slice size).
fn paint_border_image_edge(
    canvas: &Canvas,
    spec: &BorderImageSpec,
    src: Rect,
    dest: Rect,
    horizontal: bool,
    mode: &str,
) {
    let (dest_len, src_len) = if horizontal {
        (dest.width(), src.width())
    } else {
        (dest.height(), src.height())
    };
    let (perp_dest, perp_src) = if horizontal {
        (dest.height(), src.height())
    } else {
        (dest.width(), src.width())
    };
    if dest_len <= 0.0 || perp_dest <= 0.0 || src_len <= 0.0 || perp_src <= 0.0 {
        return;
    }
    let natural = src_len * (perp_dest / perp_src);
    let placements: Vec<(f32, f32)> = match mode {
        "repeat" if natural > 0.0 => {
            let mut out = Vec::new();
            let mut at = 0.0f32;
            while at < dest_len && out.len() < 4096 {
                out.push((at, natural));
                at += natural;
            }
            out
        }
        "round" if natural > 0.0 => {
            let count = ((dest_len / natural).round() as usize).max(1);
            let tile = dest_len / count as f32;
            (0..count).map(|i| (i as f32 * tile, tile)).collect()
        }
        "space" if natural > 0.0 => {
            let count = (dest_len / natural).floor() as usize;
            if count == 0 {
                vec![(0.0, natural)]
            } else if count == 1 {
                vec![(0.0, natural)]
            } else {
                let gap = (dest_len - count as f32 * natural) / (count - 1) as f32;
                (0..count)
                    .map(|i| (i as f32 * (natural + gap), natural))
                    .collect()
            }
        }
        _ => vec![(0.0, dest_len)],
    };
    for (offset, tile_len) in placements {
        let tile_dest = if horizontal {
            Rect::from_xywh(dest.left() + offset, dest.top(), tile_len.min(dest_len - offset), dest.height())
        } else {
            Rect::from_xywh(dest.left(), dest.top() + offset, dest.width(), tile_len.min(dest_len - offset))
        };
        if tile_dest.width() <= 0.0 || tile_dest.height() <= 0.0 {
            continue;
        }
        // Map the (possibly clipped) tile back into source coordinates.
        let frac0 = if horizontal { offset / natural.max(f32::EPSILON) } else { offset / natural.max(f32::EPSILON) };
        let frac_len = if horizontal { tile_dest.width() } else { tile_dest.height() } / natural.max(f32::EPSILON);
        let tile_src = if horizontal {
            Rect::from_xywh(
                src.left() + frac0 * src_len,
                src.top(),
                frac_len * src_len,
                src.height(),
            )
        } else {
            Rect::from_xywh(
                src.left(),
                src.top() + frac0 * src_len,
                src.width(),
                frac_len * src_len,
            )
        };
        paint_border_image_region(canvas, spec, tile_src, tile_dest);
    }
}

/// Renders a CSS `border-image`: the source (url image or gradient) is
/// sliced into nine regions and painted into the border-image area
/// (`border_rect` expanded by `border-image-outset`), edges tiled per
/// `border-image-repeat`. Callers skip this entirely when no
/// `border-image-source` is set (zero hot-path cost).
pub fn render_border_image(
    canvas: &Canvas,
    rect: Rect,
    borders: &BorderSides,
    border_width: f32,
    spec: &BorderImageSpec,
) {
    if spec.image.is_none() && spec.gradient.is_none() {
        return;
    }
    let border_ws = [
        if borders.top.width > 0.0 { borders.top.width } else { border_width },
        if borders.right.width > 0.0 { borders.right.width } else { border_width },
        if borders.bottom.width > 0.0 { borders.bottom.width } else { border_width },
        if borders.left.width > 0.0 { borders.left.width } else { border_width },
    ];
    // Outset needs the resolved widths, widths need the area: widths'
    // percentages reference the area without outset first, then outset is
    // resolved against those widths (numbers) — matching CSS resolution.
    let width_tokens = expand_trbl(&split_border_image_tokens(spec.width.as_deref()), "1");
    let prelim_widths: [f32; 4] = [
        resolve_width_token(&width_tokens[0], border_ws[0], rect.height()),
        resolve_width_token(&width_tokens[1], border_ws[1], rect.width()),
        resolve_width_token(&width_tokens[2], border_ws[2], rect.height()),
        resolve_width_token(&width_tokens[3], border_ws[3], rect.width()),
    ];
    let outset_tokens = expand_trbl(&split_border_image_tokens(spec.outset.as_deref()), "0");
    let outset = [
        resolve_outset_token(&outset_tokens[0], prelim_widths[0]),
        resolve_outset_token(&outset_tokens[1], prelim_widths[1]),
        resolve_outset_token(&outset_tokens[2], prelim_widths[2]),
        resolve_outset_token(&outset_tokens[3], prelim_widths[3]),
    ];
    let area = Rect::from_ltrb(
        rect.left() - outset[3],
        rect.top() - outset[0],
        rect.right() + outset[1],
        rect.bottom() + outset[2],
    );
    let widths = [
        resolve_width_token(&width_tokens[0], border_ws[0], area.height()),
        resolve_width_token(&width_tokens[1], border_ws[1], area.width()),
        resolve_width_token(&width_tokens[2], border_ws[2], area.height()),
        resolve_width_token(&width_tokens[3], border_ws[3], area.width()),
    ];
    let widths = clamp_widths(area, widths);
    let [wt, wr, wb, wl] = widths;

    let (src_w, src_h) = match (&spec.image, &spec.gradient) {
        (Some(img), _) => (img.width() as f32, img.height() as f32),
        _ => (area.width().max(1.0), area.height().max(1.0)),
    };
    if src_w <= 0.0 || src_h <= 0.0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return;
    }
    let slice_tokens: Vec<String> = split_border_image_tokens(spec.slice.as_deref())
        .into_iter()
        .filter(|t| !t.eq_ignore_ascii_case("fill"))
        .collect();
    let slice = expand_trbl(&slice_tokens, "100%");
    let mut s = [
        resolve_slice_token(&slice[0], src_h),
        resolve_slice_token(&slice[1], src_w),
        resolve_slice_token(&slice[2], src_h),
        resolve_slice_token(&slice[3], src_w),
    ];
    // Opposing slices exceeding the source scale down proportionally.
    if s[1] + s[3] > src_w && s[1] + s[3] > 0.0 {
        let k = src_w / (s[1] + s[3]);
        s[1] *= k;
        s[3] *= k;
    }
    if s[0] + s[2] > src_h && s[0] + s[2] > 0.0 {
        let k = src_h / (s[0] + s[2]);
        s[0] *= k;
        s[2] *= k;
    }
    let [st, sr, sb, sl] = s;
    let src_rect = |l: f32, t: f32, r: f32, b: f32| Rect::from_ltrb(l, t, r, b);
    let (al, at, ar, ab) = (area.left(), area.top(), area.right(), area.bottom());
    let corners = [
        (src_rect(0.0, 0.0, sl, st), Rect::from_ltrb(al, at, al + wl, at + wt)),
        (src_rect(src_w - sr, 0.0, src_w, st), Rect::from_ltrb(ar - wr, at, ar, at + wt)),
        (src_rect(src_w - sr, src_h - sb, src_w, src_h), Rect::from_ltrb(ar - wr, ab - wb, ar, ab)),
        (src_rect(0.0, src_h - sb, sl, src_h), Rect::from_ltrb(al, ab - wb, al + wl, ab)),
    ];
    for (src_r, dest_r) in corners {
        paint_border_image_region(canvas, spec, src_r, dest_r);
    }
    let repeat_tokens = split_border_image_tokens(spec.repeat.as_deref());
    let (rep_h, rep_v) = match repeat_tokens.as_slice() {
        [] => ("stretch", "stretch"),
        [only] => (only.as_str(), only.as_str()),
        [h, v, ..] => (h.as_str(), v.as_str()),
    };
    // Top / bottom edges (horizontal axis).
    paint_border_image_edge(
        canvas, spec,
        src_rect(sl, 0.0, src_w - sr, st),
        Rect::from_ltrb(al + wl, at, ar - wr, at + wt),
        true, rep_h,
    );
    paint_border_image_edge(
        canvas, spec,
        src_rect(sl, src_h - sb, src_w - sr, src_h),
        Rect::from_ltrb(al + wl, ab - wb, ar - wr, ab),
        true, rep_h,
    );
    // Left / right edges (vertical axis).
    paint_border_image_edge(
        canvas, spec,
        src_rect(0.0, st, sl, src_h - sb),
        Rect::from_ltrb(al, at + wt, al + wl, ab - wb),
        false, rep_v,
    );
    paint_border_image_edge(
        canvas, spec,
        src_rect(src_w - sr, st, src_w, src_h - sb),
        Rect::from_ltrb(ar - wr, at + wt, ar, ab - wb),
        false, rep_v,
    );
    if spec.fill {
        paint_border_image_region(
            canvas, spec,
            src_rect(sl, st, src_w - sr, src_h - sb),
            Rect::from_ltrb(al + wl, at + wt, ar - wr, ab - wb),
        );
    }
}

/// Renders borders onto the canvas, entirely *inside* the border box (CSS
/// semantics). Uniform borders paint as a single ring; directional borders paint
/// the ring restricted to each side by the CSS join lines, so a corner is always
/// covered by the two sides meeting there instead of being left blank.
///
/// `rrect` must be the outer border edge of `rect` with `radii`.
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

    let widths = clamp_widths(rect, side_widths(borders));
    let Some(inner) = inset_rrect(rect, radii, widths) else {
        return;
    };

    // Uniform borders (same width, colour and style on all four sides) are a
    // single shape: painting the sides separately would show anti-aliasing seams
    // along the joins.
    if borders.is_uniform() {
        let side = borders.top;
        if side.style == BorderStyle::Solid {
            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            paint.set_color4f(side.color, None);
            canvas.draw_path(&ring_path(rrect, inner), &paint);
            return;
        }
        canvas.save();
        canvas.clip_rrect(rrect, ClipOp::Intersect, true);
        canvas.clip_rrect(inner, ClipOp::Difference, true);
        stroke_side(canvas, rect, radii, widths, &side);
        canvas.restore();
        return;
    }

    // Directional borders: the border ring, carved up by the four join lines.
    // Each corner is shared by both adjoining sides, so no gap can appear.
    let ring = ring_path(rrect, inner);

    for (edge, side) in BorderEdge::ALL.iter().zip([
        borders.top,
        borders.right,
        borders.bottom,
        borders.left,
    ]) {
        if !side.is_visible() {
            continue;
        }

        let Some(wedge) = side_wedge(rect, widths, *edge) else {
            continue;
        };
        let Some(region) = skia_safe::op(&ring, &wedge, PathOp::Intersect) else {
            continue;
        };
        if region.is_empty() {
            continue;
        }

        match side.style {
            BorderStyle::None | BorderStyle::Hidden => {}
            BorderStyle::Solid => {
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                paint.set_color4f(side.color, None);
                canvas.draw_path(&region, &paint);
            }
            _ => {
                canvas.save();
                canvas.clip_path(&region, ClipOp::Intersect, true);
                stroke_side(canvas, rect, radii, widths, &side);
                canvas.restore();
            }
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
    fn test_percentage_border_radii_use_shorter_side() {
        let mut style = Style::default();
        style.border_radius = Some(LengthPercentage::Percent(0.5));
        let radii = resolve_corner_radii_for_size(Some(&style), 200.0, 80.0);
        assert_eq!(radii, [40.0, 40.0, 40.0, 40.0]);

        style.border_top_left_radius = Some(LengthPercentage::Percent(0.25));
        let radii = resolve_corner_radii_for_size(Some(&style), 200.0, 80.0);
        assert_eq!(radii[0], 20.0);
        assert_eq!(radii[1], 40.0);
    }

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

    #[test]
    fn test_longhand_colors_override_shorthands() {
        let mut style = Style::default();
        style.border = Some("4px solid #4ade80".to_string());
        style.border_color = Some(Color::parse("#ec4899").unwrap());
        style.border_top_color = Some(Color::parse("#38bdf8").unwrap());

        let resolved = resolve_borders(Some(&style));
        // The base longhand wins over the `border` shorthand color...
        // (Expected colors go through `Color::parse` like the code path —
        // manual `255` division differs in the last float bit.)
        let expected_right = Color::parse("#ec4899").unwrap();
        assert_eq!(
            resolved.right.color,
            Color4f::new(
                expected_right.r,
                expected_right.g,
                expected_right.b,
                expected_right.a
            )
        );
        // ...and per-side longhands win as well.
        let expected_top = Color::parse("#38bdf8").unwrap();
        assert_eq!(
            resolved.top.color,
            Color4f::new(expected_top.r, expected_top.g, expected_top.b, expected_top.a)
        );

        let mut outline_style = Style::default();
        outline_style.outline = Some("4px solid #38bdf8".to_string());
        outline_style.outline_color = Some(Color::parse("#ec4899").unwrap());
        let outline = resolve_outline(Some(&outline_style)).unwrap();
        assert_eq!(
            outline.color,
            Color4f::new(
                expected_right.r,
                expected_right.g,
                expected_right.b,
                expected_right.a
            )
        );
    }

    // --- directional border geometry ---------------------------------------

    /// Box used by the coverage probes below: 300x200 at (20, 20).
    const PROBE_RECT: (f32, f32, f32, f32) = (20.0, 20.0, 320.0, 220.0);

    fn sides(widths: [f32; 4], style: BorderStyle, color: Color4f) -> BorderSides {
        let side = |width| BorderSide { width, color, style };
        BorderSides {
            top: side(widths[0]),
            right: side(widths[1]),
            bottom: side(widths[2]),
            left: side(widths[3]),
        }
    }

    /// Rasterizes `borders` and returns how much of the pixel at `(x, y)` was
    /// painted (the alpha channel of a transparent N32 surface).
    fn coverage(borders: &BorderSides, radii: [f32; 4], x: i32, y: i32) -> f32 {
        use skia_safe::surfaces;

        let mut surface = surfaces::raster_n32_premul((400, 300)).unwrap();
        let canvas = surface.canvas();
        let (l, t, r, b) = PROBE_RECT;
        let rect = Rect::from_ltrb(l, t, r, b);
        let rrect = RRect::new_rect_radii(rect, &radii.map(|rad| Point::new(rad, rad)));
        render_borders(canvas, rect, rrect, borders, radii);
        surface.peek_pixels().unwrap().get_alpha_f((x, y))
    }

    #[test]
    fn test_directional_borders_cover_rounded_corners() {
        let borders = sides([8.0; 4], BorderStyle::Solid, Color4f::new(1.0, 0.5, 0.0, 1.0));
        let radii = [24.0; 4];

        // Mid-band points at 45° on each corner: these used to be left blank
        // because the per-side strokes stopped where the corner arcs begin.
        for (x, y) in [(28, 28), (311, 28), (311, 211), (28, 211)] {
            let alpha = coverage(&borders, radii, x, y);
            assert!(alpha > 0.75, "corner pixel ({x}, {y}) not covered (alpha {alpha})");
        }

        // Still nothing outside the border box.
        assert_eq!(coverage(&borders, radii, 22, 22), 0.0);

        // And the ring is hollow.
        assert_eq!(coverage(&borders, radii, 170, 120), 0.0);
    }

    #[test]
    fn test_single_side_border_wraps_rounded_corners() {
        let borders = sides([0.0, 0.0, 6.0, 0.0], BorderStyle::Solid, Color4f::new(1.0, 0.0, 0.0, 1.0));
        let radii = [24.0; 4];

        // The bottom border follows both bottom corner arcs.
        assert!(coverage(&borders, radii, 28, 211) > 0.5);
        assert!(coverage(&borders, radii, 311, 211) > 0.5);
        // It is at full thickness along the straight part of the edge.
        assert!(coverage(&borders, radii, 170, 217) > 0.9);
        // The sides that were not styled stay empty, corners included.
        assert_eq!(coverage(&borders, radii, 28, 28), 0.0);
        assert_eq!(coverage(&borders, radii, 311, 28), 0.0);
        assert_eq!(coverage(&borders, radii, 21, 120), 0.0);
    }

    #[test]
    fn test_square_corners_covered_by_adjacent_sides() {
        let borders = sides([8.0; 4], BorderStyle::Solid, Color4f::new(0.2, 0.9, 1.0, 1.0));

        // With no radius every corner belongs to both adjoining sides.
        for (x, y) in [(22, 22), (317, 22), (317, 217), (22, 217)] {
            assert!(coverage(&borders, [0.0; 4], x, y) > 0.9, "corner ({x}, {y}) not covered");
        }
    }

    #[test]
    fn test_uniform_border_paints_inside_the_border_box() {
        let borders = sides([8.0; 4], BorderStyle::Solid, Color4f::new(1.0, 1.0, 1.0, 1.0));

        // CSS borders live inside the border box: the outer 8px are painted...
        assert!(coverage(&borders, [0.0; 4], 23, 23) > 0.9);
        assert!(coverage(&borders, [0.0; 4], 21, 120) > 0.9);
        // ... and nothing sticks out beyond the box.
        assert_eq!(coverage(&borders, [0.0; 4], 18, 18), 0.0);
        assert_eq!(coverage(&borders, [0.0; 4], 170, 120), 0.0);
    }

    #[test]
    fn test_border_image_gradient_nine_patch() {
        use skia_safe::surfaces;
        let mut surface = surfaces::raster_n32_premul((200, 200)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_xywh(20.0, 20.0, 160.0, 120.0);
        let borders = sides([10.0; 4], BorderStyle::Solid, Color4f::new(0.0, 0.0, 0.0, 1.0));
        let grad = crate::gradient::parse_gradient("linear-gradient(to right, red, blue)").unwrap();
        let spec = BorderImageSpec {
            gradient: Some(grad),
            slice: Some("10".to_string()),
            width: Some("10px".to_string()),
            ..Default::default()
        };
        render_border_image(canvas, rect, &borders, 10.0, &spec);
        let px = surface.peek_pixels().unwrap();
        // Top edge painted; center stays transparent (no `fill`).
        assert!(px.get_alpha_f((100, 24)) > 0.9, "top edge must paint");
        assert_eq!(px.get_alpha_f((100, 80)), 0.0, "center must stay empty without fill");
        assert!(px.get_alpha_f((24, 24)) > 0.9, "corner must paint");
    }

    #[test]
    fn test_double_border_paints_two_bands_inside() {
        // `double` = two lines of w/3 separated by a w/3 gap, all inside the box.
        let borders = sides([9.0; 4], BorderStyle::Double, Color4f::new(1.0, 1.0, 1.0, 1.0));

        assert!(coverage(&borders, [0.0; 4], 21, 120) > 0.9, "inner line missing");
        assert_eq!(coverage(&borders, [0.0; 4], 24, 120), 0.0, "gap should be empty");
        assert!(coverage(&borders, [0.0; 4], 27, 120) > 0.9, "outer line missing");
    }

    #[test]
    fn test_column_rule_positions_centered_in_gaps() {
        // 3 columns, 24px gaps, 960px content: rules at gap centers.
        let pos = column_rule_positions(960.0, 24.0, 3);
        assert_eq!(pos.len(), 2);
        assert!((pos[0] - 316.0).abs() < 0.01, "{pos:?}");
        assert!((pos[1] - 644.0).abs() < 0.01, "{pos:?}");
        assert!(column_rule_positions(960.0, 24.0, 1).is_empty());
    }

    #[test]
    fn test_column_rule_paints_vertical_lines() {
        use skia_safe::surfaces;
        let mut surface = surfaces::raster_n32_premul((320, 120)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_xywh(10.0, 10.0, 300.0, 100.0);
        let style = Style {
            column_count: Some("3".to_string()),
            column_gap: Some(LengthPercentage::Points(24.0)),
            column_rule_width: Some("3px".to_string()),
            column_rule_style: Some(BorderStyle::Solid),
            column_rule_color: Some(Color::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        paint_column_rules(canvas, rect, Some(&style));
        let px = surface.peek_pixels().unwrap();
        // Column width = (300 - 48)/3 = 84; gap centers at 10+84+12=106 and
        // 10+2*84+36=214.
        assert!(px.get_alpha_f((106, 60)) > 0.9, "first rule must paint");
        assert!(px.get_alpha_f((214, 60)) > 0.9, "second rule must paint");
        assert_eq!(px.get_alpha_f((60, 60)), 0.0, "column interior stays empty");
    }

    #[test]
    fn test_column_rule_none_style_paints_nothing() {
        use skia_safe::surfaces;
        let mut surface = surfaces::raster_n32_premul((200, 100)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_xywh(10.0, 10.0, 180.0, 80.0);
        let style = Style {
            column_count: Some("2".to_string()),
            column_rule_width: Some("3px".to_string()),
            column_rule_style: Some(BorderStyle::None),
            ..Default::default()
        };
        assert!(resolve_column_rule(Some(&style)).is_none());
        paint_column_rules(canvas, rect, Some(&style));
        let px = surface.peek_pixels().unwrap();
        assert_eq!(px.get_alpha_f((100, 50)), 0.0);
    }

    #[test]
    fn test_column_rule_clipped_around_spanner() {
        use skia_safe::surfaces;
        // Segment math: band in the middle splits; band past an edge trims.
        assert_eq!(
            subtract_y_bands(0.0, 100.0, &[(40.0, 60.0)]),
            vec![(0.0, 40.0), (60.0, 100.0)]
        );
        assert_eq!(subtract_y_bands(0.0, 100.0, &[(0.0, 30.0)]), vec![(30.0, 100.0)]);
        assert!(subtract_y_bands(0.0, 100.0, &[(0.0, 100.0)]).is_empty());

        let mut surface = surfaces::raster_n32_premul((320, 120)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_xywh(10.0, 10.0, 300.0, 100.0);
        let style = Style {
            column_count: Some("3".to_string()),
            column_gap: Some(LengthPercentage::Points(24.0)),
            column_rule_width: Some("3px".to_string()),
            column_rule_style: Some(BorderStyle::Solid),
            column_rule_color: Some(Color::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        // Spanner covers the full width between y=50 and y=70.
        let spanner = Rect::from_xywh(10.0, 50.0, 300.0, 20.0);
        paint_column_rules_excluding(canvas, rect, Some(&style), &[spanner]);
        let px = surface.peek_pixels().unwrap();
        // Rule x=106: painted above and below the spanner, not through it.
        assert!(px.get_alpha_f((106, 30)) > 0.9, "above spanner must paint");
        assert!(px.get_alpha_f((106, 90)) > 0.9, "below spanner must paint");
        assert_eq!(px.get_alpha_f((106, 60)), 0.0, "through spanner must be clipped");
    }

    #[test]
    fn test_hr_ua_rule_paints_center_line() {
        use skia_safe::surfaces;
        let mut surface = surfaces::raster_n32_premul((200, 40)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_xywh(10.0, 10.0, 180.0, 20.0);
        paint_hr_ua_rule(canvas, rect, Some(Color4f::new(1.0, 0.0, 0.0, 1.0)));
        let px = surface.peek_pixels().unwrap();
        assert!(px.get_alpha_f((100, 20)) > 0.9, "center line must paint");
        assert_eq!(px.get_alpha_f((100, 12)), 0.0, "off-line stays empty");
    }

    #[test]
    fn test_fieldset_legend_cutout_clears_top_border_segment_only() {
        use skia_safe::surfaces;
        let mut surface = surfaces::raster_n32_premul((300, 160)).unwrap();
        let canvas = surface.canvas();
        let rect = Rect::from_xywh(20.0, 20.0, 260.0, 120.0);
        let borders = sides([2.0; 4], BorderStyle::Solid, Color4f::new(0.75, 0.75, 0.75, 1.0));
        let radii = [2.0; 4];
        // Legend straddling the top edge around x=40..110.
        let legend = Rect::from_xywh(40.0, 12.0, 70.0, 18.0);
        canvas.save();
        cutout_top_border_behind_legend(canvas, rect, legend, 2.0, 4.0);
        render_borders(canvas, rect, RRect::new_rect_xy(rect, 2.0, 2.0), &borders, radii);
        canvas.restore();
        let px = surface.peek_pixels().unwrap();
        // Top border behind legend is clipped away...
        assert_eq!(px.get_alpha_f((75, 20)), 0.0, "top border behind legend must be cut");
        // ...while the same top border outside the legend survives.
        assert!(px.get_alpha_f((200, 20)) > 0.8, "top border outside legend must survive");
        // Left/bottom borders untouched.
        assert!(px.get_alpha_f((20, 80)) > 0.8, "left border must survive");
        assert!(px.get_alpha_f((150, 139)) > 0.8, "bottom border must survive");
    }

    #[test]
    fn test_fieldset_legend_cutout_preserves_opaque_scene_background() {
        use skia_safe::surfaces;
        let mut surface = surfaces::raster_n32_premul((300, 160)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::from_rgb(20, 40, 200));
        let rect = Rect::from_xywh(20.0, 20.0, 260.0, 120.0);
        let borders = sides([2.0; 4], BorderStyle::Solid, Color4f::new(0.9, 0.1, 0.1, 1.0));
        let radii = [2.0; 4];
        let legend = Rect::from_xywh(40.0, 12.0, 70.0, 18.0);
        canvas.save();
        cutout_top_border_behind_legend(canvas, rect, legend, 2.0, 4.0);
        render_borders(canvas, rect, RRect::new_rect_xy(rect, 2.0, 2.0), &borders, radii);
        canvas.restore();
        let px = surface.peek_pixels().unwrap();
        let cut_color = px.get_color((75, 20));
        assert_eq!(cut_color.a(), 255, "cutout must not punch a transparent hole");
        assert!(
            cut_color.b() > 180 && cut_color.r() < 40,
            "cutout must preserve blue scene background, got {:?}",
            cut_color
        );
        let border_color = px.get_color((200, 20));
        assert!(
            border_color.r() > 180 && border_color.b() < 60,
            "top border outside legend must remain red, got {:?}",
            border_color
        );
    }
}
