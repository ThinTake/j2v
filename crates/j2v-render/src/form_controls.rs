//! HTML Phase 3 static form chrome: `<meter>` gauge, plus shared
//! boolean-attribute helpers (`open`/`disabled`) for `<details>`,
//! `<dialog>`, and `<button>` used by the painter and layout bridge.

use std::collections::HashMap;

use j2v_types::style::Style;
use j2v_timeline::types::ResolvedNode;
use skia_safe::{
    Canvas, Color4f, Paint, PaintCap, PaintJoin, PaintStyle, PathBuilder, Point, RRect, Rect,
};

/// Present and not `false`/`"false"` (HTML boolean attribute semantics).
pub fn attr_truthy(attrs: &HashMap<String, serde_json::Value>, key: &str) -> bool {
    j2v_types::computed::attr_is_truthy(attrs, key)
}

pub fn is_open(attrs: &HashMap<String, serde_json::Value>) -> bool {
    attr_truthy(attrs, "open")
}

pub fn is_disabled(attrs: &HashMap<String, serde_json::Value>) -> bool {
    attr_truthy(attrs, "disabled")
}

/// `<button disabled>` dims the whole box to half opacity.
pub fn button_opacity_factor(attrs: &HashMap<String, serde_json::Value>) -> f32 {
    if is_disabled(attrs) {
        0.5
    } else {
        1.0
    }
}

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| {
        if let Some(n) = v.as_f64() {
            Some(n)
        } else if let Some(s) = v.as_str() {
            s.trim().parse::<f64>().ok()
        } else {
            None
        }
    })
}

/// Normalized `<meter>` inputs after HTML clamping.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSpec {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub low: f64,
    pub high: f64,
    pub optimum: f64,
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if !v.is_finite() {
        return lo;
    }
    v.clamp(lo, hi)
}

impl MeterSpec {
    pub fn from_attrs(attrs: &HashMap<String, serde_json::Value>) -> Self {
        let min = attr_f64(attrs, "min").filter(|v| v.is_finite()).unwrap_or(0.0);
        let mut max = attr_f64(attrs, "max").filter(|v| v.is_finite()).unwrap_or(1.0);
        if max < min {
            max = min;
        }
        let value = clamp(
            attr_f64(attrs, "value").filter(|v| v.is_finite()).unwrap_or(0.0),
            min,
            max,
        );
        let low = clamp(
            attr_f64(attrs, "low").filter(|v| v.is_finite()).unwrap_or(min),
            min,
            max,
        );
        let high = clamp(
            attr_f64(attrs, "high").filter(|v| v.is_finite()).unwrap_or(max),
            min,
            max,
        );
        let optimum = clamp(
            attr_f64(attrs, "optimum")
                .filter(|v| v.is_finite())
                .unwrap_or((min + max) / 2.0),
            min,
            max,
        );
        Self {
            value,
            min,
            max,
            low,
            high,
            optimum,
        }
    }

    /// `(value - min) / (max - min)` clamped to `[0, 1]`.
    pub fn ratio(&self) -> f32 {
        if self.max <= self.min {
            return 0.0;
        }
        ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) as f32
    }

    fn region_of(&self, v: f64) -> i32 {
        if v < self.low {
            0
        } else if v > self.high {
            2
        } else {
            1
        }
    }

    /// HTML sub-optimal band distance: 0 = optimum region, 1 = one band
    /// away, 2 = two bands away.
    pub fn band_distance(&self) -> u32 {
        let optimum_region = self.region_of(self.optimum);
        let value_region = self.region_of(self.value);
        (optimum_region - value_region).unsigned_abs()
    }
}

/// Convenience ratio used by tests/callers that only have attrs.
pub fn meter_fill_ratio(attrs: &HashMap<String, serde_json::Value>) -> f32 {
    MeterSpec::from_attrs(attrs).ratio()
}

pub const METER_COLOR_OPTIMUM: Color4f = Color4f::new(0x22 as f32 / 255.0, 0xc5 as f32 / 255.0, 0x5e as f32 / 255.0, 1.0);
pub const METER_COLOR_WARNING: Color4f = Color4f::new(0xf5 as f32 / 255.0, 0x9e as f32 / 255.0, 0x0b as f32 / 255.0, 1.0);
pub const METER_COLOR_CRITICAL: Color4f = Color4f::new(0xef as f32 / 255.0, 0x44 as f32 / 255.0, 0x44 as f32 / 255.0, 1.0);

pub fn meter_band_color(spec: &MeterSpec) -> Color4f {
    match spec.band_distance() {
        0 => METER_COLOR_OPTIMUM,
        1 => METER_COLOR_WARNING,
        _ => METER_COLOR_CRITICAL,
    }
}

fn parse_color(s: &str) -> Option<Color4f> {
    j2v_types::values::Color::parse(s).map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

/// Fill color: author `attrs.color`, else author `style.color` (the
/// computed pass leaves `<meter>` color unset unless authored), else band.
pub fn meter_fill_color(
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
) -> Color4f {
    if let Some(c) = attrs.get("color").and_then(|v| v.as_str()).and_then(parse_color) {
        return c;
    }
    if let Some(c) = style.and_then(|s| s.color) {
        return Color4f::new(c.r, c.g, c.b, c.a);
    }
    meter_band_color(&MeterSpec::from_attrs(attrs))
}

/// Paints a crisp disclosure triangle (`▸` closed, `▾` open) centered at
/// `(cx, cy)` with the given size. No text shaping, so no font lock needed.
pub fn paint_disclosure_triangle(canvas: &Canvas, cx: f32, cy: f32, size: f32, open: bool, color: Color4f) {
    if size <= 0.0 || !cx.is_finite() || !cy.is_finite() {
        return;
    }
    let half_w = size * 0.5;
    let half_h = size * 0.32;
    let mut builder = PathBuilder::new();
    if open {
        builder.move_to(Point::new(cx - half_w, cy - half_h));
        builder.line_to(Point::new(cx + half_w, cy - half_h));
        builder.line_to(Point::new(cx, cy + half_h));
    } else {
        builder.move_to(Point::new(cx - half_h, cy - half_w));
        builder.line_to(Point::new(cx - half_h, cy + half_w));
        builder.line_to(Point::new(cx + half_h, cy));
    }
    builder.close();
    let path = builder.detach();
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Fill);
    paint.set_color4f(color, None);
    canvas.draw_path(&path, &paint);
}

/// Renders `<meter>` into `rect` (local node space): track + clamped fill.
/// `attrs` is the painter's (possibly animation-evaluated) map, so
/// property animations on `attrs.value` move the fill.
pub fn render_meter_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 || !w.is_finite() || !h.is_finite() {
        return;
    }
    let spec = MeterSpec::from_attrs(attrs);
    let ratio = spec.ratio();
    let radius = style
        .and_then(|s| s.border_radius.clone())
        .map(|r| crate::borders::resolve_radius(r, w, h))
        .unwrap_or(8.0)
        .clamp(0.0, (h / 2.0).min(w / 2.0));

    // Track: author background-color if set, else neutral track grey.
    let track = style
        .and_then(|s| s.background_color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or_else(|| Color4f::new(0xE5 as f32 / 255.0, 0xE7 as f32 / 255.0, 0xEB as f32 / 255.0, 1.0));
    let mut track_paint = Paint::default();
    track_paint.set_anti_alias(true);
    track_paint.set_style(PaintStyle::Fill);
    track_paint.set_color4f(track, None);
    canvas.draw_rrect(RRect::new_rect_xy(rect, radius, radius), &track_paint);

    let fill_w = w * ratio;
    if fill_w > 0.5 {
        let fill_rect = Rect::from_xywh(rect.left(), rect.top(), fill_w, h);
        let fill_radius = radius.min(fill_w / 2.0);
        let mut fill_paint = Paint::default();
        fill_paint.set_anti_alias(true);
        fill_paint.set_style(PaintStyle::Fill);
        fill_paint.set_color4f(meter_fill_color(attrs, style), None);
        canvas.draw_rrect(
            RRect::new_rect_xy(fill_rect, fill_radius, fill_radius),
            &fill_paint,
        );
    }
}

// ---------------------------------------------------------------------------
// HTML Phase 4: static form-control mockups (`<input>`, `<textarea>`,
// `<select>`/`<option>`/`<optgroup>`, `<output>`). All driven by static
// `attrs` + author `Style`; light defaults apply only when unset.
// ---------------------------------------------------------------------------

pub const CONTROL_ACCENT: Color4f =
    Color4f::new(0x25 as f32 / 255.0, 0x63 as f32 / 255.0, 0xeb as f32 / 255.0, 1.0);
pub const CONTROL_BORDER_COLOR: Color4f =
    Color4f::new(0x76 as f32 / 255.0, 0x76 as f32 / 255.0, 0x76 as f32 / 255.0, 1.0);
pub const CONTROL_TEXT_COLOR: Color4f =
    Color4f::new(0x11 as f32 / 255.0, 0x11 as f32 / 255.0, 0x11 as f32 / 255.0, 1.0);
pub const CONTROL_PLACEHOLDER_COLOR: Color4f =
    Color4f::new(0x88 as f32 / 255.0, 0x88 as f32 / 255.0, 0x88 as f32 / 255.0, 1.0);
const CONTROL_WHITE: Color4f = Color4f::new(1.0, 1.0, 1.0, 1.0);
const CONTROL_BUTTON_BG: Color4f =
    Color4f::new(0xf0 as f32 / 255.0, 0xf0 as f32 / 255.0, 0xf0 as f32 / 255.0, 1.0);
const CONTROL_TRACK: Color4f =
    Color4f::new(0xe5 as f32 / 255.0, 0xe7 as f32 / 255.0, 0xeb as f32 / 255.0, 1.0);

/// String form of an attr (`"x"`, `42`, `true`); `None` when absent/null.
pub fn attr_string_value(
    attrs: &HashMap<String, serde_json::Value>,
    key: &str,
) -> Option<String> {
    match attrs.get(key) {
        Some(serde_json::Value::String(s)) => Some(s.clone()),
        Some(serde_json::Value::Number(n)) => Some(match n.as_i64() {
            Some(i) => i.to_string(),
            None => match n.as_f64() {
                // `42.0` displays as `42`, matching how authors write values.
                Some(f) if f.is_finite() && f.fract() == 0.0 && f.abs() < 1e15 => {
                    (f as i64).to_string()
                }
                Some(f) => f.to_string(),
                None => n.to_string(),
            },
        }),
        Some(serde_json::Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// `<input type>` lower-cased; absent/empty defaults to `"text"`.
pub fn input_type(attrs: &HashMap<String, serde_json::Value>) -> String {
    match attr_string_value(attrs, "type") {
        Some(t) if !t.trim().is_empty() => t.trim().to_ascii_lowercase(),
        _ => "text".to_string(),
    }
}

pub fn is_checked(attrs: &HashMap<String, serde_json::Value>) -> bool {
    attr_truthy(attrs, "checked")
}

/// One `•` per character of the (password) value.
pub fn password_mask(value: &str) -> String {
    "\u{2022}".repeat(value.chars().count())
}

/// Label for `button`/`submit`/`reset` inputs: authored `value` wins,
/// else the type default (`Submit` / `Reset` / empty).
pub fn button_label(attrs: &HashMap<String, serde_json::Value>) -> String {
    if attrs.contains_key("value") {
        return attr_string_value(attrs, "value").unwrap_or_default();
    }
    match input_type(attrs).as_str() {
        "submit" => "Submit".to_string(),
        "reset" => "Reset".to_string(),
        _ => String::new(),
    }
}

/// Intrinsic `<input>` size by `type` (unknown types fall back to text).
pub fn input_intrinsic_size(attrs: &HashMap<String, serde_json::Value>) -> (f32, f32) {
    match input_type(attrs).as_str() {
        "checkbox" | "radio" => (16.0, 16.0),
        "range" => (140.0, 20.0),
        "color" => (44.0, 24.0),
        "button" | "submit" | "reset" => {
            let label_w = button_label(attrs).chars().count() as f32 * 8.0 + 32.0;
            (label_w.max(80.0), 32.0)
        }
        "hidden" => (0.0, 0.0),
        _ => (180.0, 32.0),
    }
}

/// Intrinsic `<textarea>` size: `cols × 11px` wide (default 20 → 220) and
/// `rows × 40px` high (default 2 → 80).
pub fn textarea_intrinsic_size(attrs: &HashMap<String, serde_json::Value>) -> (f32, f32) {
    let cols = attr_f64(attrs, "cols")
        .filter(|v| v.is_finite())
        .unwrap_or(20.0)
        .clamp(1.0, 200.0);
    let rows = attr_f64(attrs, "rows")
        .filter(|v| v.is_finite())
        .unwrap_or(2.0)
        .clamp(1.0, 100.0);
    (cols as f32 * 11.0, rows as f32 * 40.0)
}

/// `(value - min) / (max - min)` for `<input type=range>`, clamped to
/// `[0, 1]` (`min` default 0, `max` default 100, value default `min`).
pub fn range_ratio(attrs: &HashMap<String, serde_json::Value>) -> f32 {
    let min = attr_f64(attrs, "min").filter(|v| v.is_finite()).unwrap_or(0.0);
    let max = attr_f64(attrs, "max").filter(|v| v.is_finite()).unwrap_or(100.0);
    if max <= min {
        return 0.0;
    }
    let value = attr_f64(attrs, "value")
        .filter(|v| v.is_finite())
        .unwrap_or(min)
        .clamp(min, max);
    ((value - min) / (max - min)).clamp(0.0, 1.0) as f32
}

/// Center x of the range thumb inside a track of `track_width` starting at
/// `track_left`, given the thumb radius (thumb stays inside the track).
pub fn range_thumb_center(track_left: f32, track_width: f32, thumb_radius: f32, ratio: f32) -> f32 {
    let travel = (track_width - thumb_radius * 2.0).max(0.0);
    track_left + thumb_radius + ratio.clamp(0.0, 1.0) * travel
}

/// Display text for a text-like `<input>`: `(text, is_placeholder)`.
/// Password values are bullet-masked; placeholders are never masked.
pub fn resolve_input_text(attrs: &HashMap<String, serde_json::Value>) -> (String, bool) {
    let value = attr_string_value(attrs, "value").unwrap_or_default();
    if !value.is_empty() {
        if input_type(attrs) == "password" {
            return (password_mask(&value), false);
        }
        return (value, false);
    }
    match attr_string_value(attrs, "placeholder") {
        Some(p) => (p, true),
        None => (String::new(), false),
    }
}

/// Display text for `<textarea>`: `(text, is_placeholder)` —
/// `content`, else `value`, else `placeholder`.
pub fn resolve_textarea_text(
    attrs: &HashMap<String, serde_json::Value>,
    content: Option<&str>,
) -> (String, bool) {
    if let Some(c) = content {
        if !c.is_empty() {
            return (c.to_string(), false);
        }
    }
    let value = attr_string_value(attrs, "value").unwrap_or_default();
    if !value.is_empty() {
        return (value, false);
    }
    match attr_string_value(attrs, "placeholder") {
        Some(p) => (p, true),
        None => (String::new(), false),
    }
}

/// Display text for `<output>`: `content`, else `attrs.value`.
pub fn resolve_output_text(
    attrs: &HashMap<String, serde_json::Value>,
    content: Option<&str>,
) -> String {
    if let Some(c) = content {
        if !c.is_empty() {
            return c.to_string();
        }
    }
    attr_string_value(attrs, "value").unwrap_or_default()
}

fn collect_options<'a>(nodes: &'a [ResolvedNode], out: &mut Vec<&'a ResolvedNode>) {
    for node in nodes {
        if node.tag.eq_ignore_ascii_case("option") {
            out.push(node);
        } else {
            collect_options(&node.children, out);
        }
    }
}

fn option_text(node: &ResolvedNode) -> String {
    if let Some(c) = node.node.content.as_deref() {
        if !c.is_empty() {
            return c.to_string();
        }
    }
    attr_string_value(&node.node.attrs, "label")
        .or_else(|| attr_string_value(&node.node.attrs, "value"))
        .unwrap_or_default()
}

fn option_value(node: &ResolvedNode) -> String {
    attr_string_value(&node.node.attrs, "value").unwrap_or_else(|| option_text(node))
}

/// Text a `<select>` displays: first `<option selected>`, else the option
/// matching `select.attrs.value`, else the first option — searching
/// recursively inside `<optgroup>` children.
pub fn select_selected_text(
    select_attrs: &HashMap<String, serde_json::Value>,
    children: &[ResolvedNode],
) -> String {
    let mut options = Vec::new();
    collect_options(children, &mut options);
    let Some(first) = options.first() else {
        return String::new();
    };
    if let Some(selected) = options
        .iter()
        .find(|o| attr_truthy(&o.node.attrs, "selected"))
    {
        return option_text(selected);
    }
    if let Some(want) = attr_string_value(select_attrs, "value") {
        if let Some(matched) = options.iter().find(|o| option_value(o) == want) {
            return option_text(matched);
        }
    }
    option_text(first)
}

fn accent_color(attrs: &HashMap<String, serde_json::Value>, style: Option<&Style>) -> Color4f {
    if let Some(c) = attrs
        .get("color")
        .and_then(|v| v.as_str())
        .and_then(parse_color)
    {
        return c;
    }
    style
        .and_then(|s| s.color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(CONTROL_ACCENT)
}

fn author_bg(style: Option<&Style>) -> Option<Color4f> {
    style
        .and_then(|s| s.background_color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

fn author_has_border(style: Option<&Style>) -> bool {
    crate::borders::resolve_borders(style).has_border()
        || style.and_then(|s| s.border_width_px()).unwrap_or(0.0) > 0.0
}

fn control_radius(style: Option<&Style>, w: f32, h: f32, default: f32) -> f32 {
    style
        .and_then(|s| s.border_radius.clone())
        .map(|r| crate::borders::resolve_radius(r, w, h))
        .unwrap_or(default)
        .clamp(0.0, (w.min(h) / 2.0).max(0.0))
}

fn fill_paint(color: Color4f) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Fill);
    paint.set_color4f(color, None);
    paint
}

/// Visible author border widths `[top, right, bottom, left]` (0 when a side
/// has no visible border). Fills inset by these so they never paint over a
/// border the painter's box decoration already drew.
fn visible_border_insets(style: Option<&Style>) -> [f32; 4] {
    let borders = crate::borders::resolve_borders(style);
    let side = |s: crate::borders::BorderSide| if s.is_visible() { s.width.max(0.0) } else { 0.0 };
    [side(borders.top), side(borders.right), side(borders.bottom), side(borders.left)]
}

/// Fills `rect` (when `fill` is set) and strokes the default 1px border —
/// skipped when the author style already carries a border (the painter's
/// box decoration drew it) or paints its own background layer.
fn paint_fill_border(
    canvas: &Canvas,
    rect: Rect,
    style: Option<&Style>,
    fill: Option<Color4f>,
    default_radius: f32,
) {
    let radius = control_radius(style, rect.width(), rect.height(), default_radius);
    if let Some(color) = fill {
        let insets = visible_border_insets(style);
        let fill_rect = Rect::from_ltrb(
            rect.left() + insets[3],
            rect.top() + insets[0],
            (rect.right() - insets[1]).max(rect.left() + insets[3]),
            (rect.bottom() - insets[2]).max(rect.top() + insets[0]),
        );
        let fill_radius = (radius - insets.iter().copied().fold(0.0f32, f32::max)).max(0.0);
        canvas.draw_rrect(
            RRect::new_rect_xy(fill_rect, fill_radius, fill_radius),
            &fill_paint(color),
        );
    }
    if !author_has_border(style) {
        let inset = Rect::from_ltrb(
            rect.left() + 0.5,
            rect.top() + 0.5,
            rect.right() - 0.5,
            rect.bottom() - 0.5,
        );
        let r = (radius - 0.5).max(0.0);
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_style(PaintStyle::Stroke);
        paint.set_stroke_width(1.0);
        paint.set_color4f(CONTROL_BORDER_COLOR, None);
        canvas.draw_rrect(RRect::new_rect_xy(inset, r, r), &paint);
    }
}

/// Default-fill resolution: author `background_color`, else nothing when a
/// gradient/image background is authored (painter drew it), else `default`.
fn resolved_fill(style: Option<&Style>, default: Color4f) -> Option<Color4f> {
    if let Some(bg) = author_bg(style) {
        return Some(bg);
    }
    let layered = style.is_some_and(|s| s.background.is_some() || s.background_image.is_some());
    if layered {
        None
    } else {
        Some(default)
    }
}

fn lp_px(lp: &j2v_types::values::LengthPercentage, basis: f32) -> f32 {
    match lp {
        j2v_types::values::LengthPercentage::Points(p) => *p,
        j2v_types::values::LengthPercentage::Percent(p) => p * basis,
        j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(basis),
        j2v_types::values::LengthPercentage::Relative(_) => 0.0,
    }
}

/// Content-box rect for control text: border inset + author padding when
/// set (per side), else the control's default padding.
fn control_inner_rect(rect: Rect, style: Option<&Style>, default_pad: [f32; 4], extra_right: f32) -> Rect {
    let (w, h) = (rect.width(), rect.height());
    let shorthand = style.and_then(|s| s.padding.as_ref()).map(|p| p.resolve(w));
    let side = |longhand: Option<j2v_types::values::LengthPercentage>,
                shorthand_side: Option<f32>,
                basis: f32,
                fallback: f32| {
        if let Some(lp) = longhand {
            lp_px(&lp, basis)
        } else if let Some(v) = shorthand_side {
            v
        } else {
            fallback
        }
    };
    let pad = [
        side(style.and_then(|s| s.padding_top.clone()), shorthand.map(|p| p[0]), h, default_pad[0]),
        side(style.and_then(|s| s.padding_right.clone()), shorthand.map(|p| p[1]), w, default_pad[1]),
        side(style.and_then(|s| s.padding_bottom.clone()), shorthand.map(|p| p[2]), h, default_pad[2]),
        side(style.and_then(|s| s.padding_left.clone()), shorthand.map(|p| p[3]), w, default_pad[3]),
    ];
    let borders = crate::borders::resolve_borders(style);
    let inset = |side_border: crate::borders::BorderSide| {
        if side_border.is_visible() {
            side_border.width.max(0.0)
        } else if author_has_border(style) {
            0.0
        } else {
            1.0
        }
    };
    let left = rect.left() + inset(borders.left) + pad[3];
    let top = rect.top() + inset(borders.top) + pad[0];
    let right = rect.right() - inset(borders.right) - pad[1] - extra_right;
    let bottom = rect.bottom() - inset(borders.bottom) - pad[2];
    Rect::from_ltrb(left, top, right.max(left), bottom.max(top))
}

#[allow(clippy::too_many_arguments)]
fn paint_control_text(
    canvas: &Canvas,
    inner: Rect,
    text: &str,
    color: Color4f,
    style: Option<&Style>,
    center_x: bool,
    center_y: bool,
    font_registry: &crate::fonts::FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    node_key: &str,
) {
    if text.is_empty() || inner.width() <= 0.0 || inner.height() <= 0.0 {
        return;
    }
    let font_size = style
        .and_then(|s| s.font_size.clone())
        .map(|lp| match lp {
            j2v_types::values::LengthPercentage::Points(p) => p,
            _ => 14.0,
        })
        .unwrap_or(14.0);
    let params = crate::text::TextRenderParams {
        text,
        font_family: style.and_then(|s| s.font_family.as_deref()).unwrap_or("Google Sans"),
        font_size,
        font_weight: style.and_then(|s| s.font_weight).map(|w| w.to_u16()).unwrap_or(400),
        font_style: style.and_then(|s| s.font_style),
        color,
        text_align: if center_x {
            skia_safe::textlayout::TextAlign::Center
        } else {
            skia_safe::textlayout::TextAlign::Left
        },
        line_height: style.and_then(|s| s.line_height_val()),
        direction: style.and_then(|s| s.direction),
        ..Default::default()
    };
    let placement = crate::text::TextBoxPlacement {
        rect: inner,
        align_x: crate::text::BoxAlignX::Stretch,
        align_y: if center_y {
            crate::text::BoxAlignY::Center
        } else {
            crate::text::BoxAlignY::Start
        },
    };
    crate::text::render_cached_paragraph_in_box(
        canvas,
        node_key,
        &params,
        font_registry,
        inner.width().max(1.0),
        placement,
        paragraph_cache,
    );
}

fn text_color(style: Option<&Style>) -> Color4f {
    style
        .and_then(|s| s.color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(CONTROL_TEXT_COLOR)
}

/// Renders an `<input>` mockup into `rect`. `attrs` is the painter's
/// (possibly animation-evaluated) map, so e.g. a range `value` animates.
#[allow(clippy::too_many_arguments)]
pub fn render_input_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    font_registry: &crate::fonts::FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    node_key: &str,
) {
    let typ = input_type(attrs);
    if typ == "hidden" {
        return;
    }
    let (w, h) = (rect.width(), rect.height());
    if w <= 0.0 || h <= 0.0 || !w.is_finite() || !h.is_finite() {
        return;
    }
    match typ.as_str() {
        "checkbox" => {
            let checked = is_checked(attrs);
            let fill = if checked {
                Some(accent_color(attrs, style))
            } else {
                resolved_fill(style, CONTROL_WHITE)
            };
            paint_fill_border(canvas, rect, style, fill, 4.0);
            if checked {
                let mut builder = PathBuilder::new();
                builder.move_to(Point::new(rect.left() + w * 0.25, rect.top() + h * 0.54));
                builder.line_to(Point::new(rect.left() + w * 0.44, rect.top() + h * 0.72));
                builder.line_to(Point::new(rect.left() + w * 0.75, rect.top() + h * 0.30));
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                paint.set_style(PaintStyle::Stroke);
                paint.set_stroke_width((w.min(h) * 0.14).max(1.5));
                paint.set_stroke_cap(PaintCap::Round);
                paint.set_stroke_join(PaintJoin::Round);
                paint.set_color4f(CONTROL_WHITE, None);
                canvas.draw_path(&builder.detach(), &paint);
            }
        }
        "radio" => {
            let checked = is_checked(attrs);
            let cx = rect.left() + w / 2.0;
            let cy = rect.top() + h / 2.0;
            let r = w.min(h) / 2.0;
            if let Some(fill) = resolved_fill(style, CONTROL_WHITE) {
                let inset = visible_border_insets(style).into_iter().fold(0.0f32, f32::max);
                canvas.draw_circle(Point::new(cx, cy), (r - inset).max(0.0), &fill_paint(fill));
            }
            let mut ring = Paint::default();
            ring.set_anti_alias(true);
            ring.set_style(PaintStyle::Stroke);
            if checked {
                let ring_w = (r * 0.22).max(1.5);
                ring.set_stroke_width(ring_w);
                ring.set_color4f(accent_color(attrs, style), None);
                canvas.draw_circle(Point::new(cx, cy), (r - ring_w / 2.0).max(0.0), &ring);
                canvas.draw_circle(Point::new(cx, cy), r * 0.25, &fill_paint(accent_color(attrs, style)));
            } else if !author_has_border(style) {
                ring.set_stroke_width(1.0);
                ring.set_color4f(CONTROL_BORDER_COLOR, None);
                canvas.draw_circle(Point::new(cx, cy), (r - 0.5).max(0.0), &ring);
            }
        }
        "range" => {
            let ratio = range_ratio(attrs);
            let cy = rect.top() + h / 2.0;
            let track_h = (h * 0.25).clamp(2.0, 6.0).min(h);
            let thumb_r = (h * 0.35).clamp(4.0, 9.0).min(w / 2.0).min(h / 2.0);
            let track = author_bg(style).unwrap_or(CONTROL_TRACK);
            canvas.draw_rrect(
                RRect::new_rect_xy(
                    Rect::from_xywh(rect.left(), cy - track_h / 2.0, w, track_h),
                    track_h / 2.0,
                    track_h / 2.0,
                ),
                &fill_paint(track),
            );
            let thumb_cx = range_thumb_center(rect.left(), w, thumb_r, ratio);
            let filled_w = (thumb_cx - rect.left() + thumb_r).min(w);
            if filled_w > 0.5 {
                canvas.draw_rrect(
                    RRect::new_rect_xy(
                        Rect::from_xywh(rect.left(), cy - track_h / 2.0, filled_w, track_h),
                        track_h / 2.0,
                        track_h / 2.0,
                    ),
                    &fill_paint(accent_color(attrs, style)),
                );
            }
            canvas.draw_circle(Point::new(thumb_cx, cy), thumb_r, &fill_paint(CONTROL_WHITE));
            let mut rim = Paint::default();
            rim.set_anti_alias(true);
            rim.set_style(PaintStyle::Stroke);
            rim.set_stroke_width(1.5);
            rim.set_color4f(accent_color(attrs, style), None);
            canvas.draw_circle(Point::new(thumb_cx, cy), (thumb_r - 0.75).max(0.0), &rim);
        }
        "color" => {
            let swatch = attr_string_value(attrs, "value")
                .as_deref()
                .and_then(parse_color)
                .or_else(|| author_bg(style))
                .unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0));
            paint_fill_border(canvas, rect, style, Some(swatch), 4.0);
        }
        "button" | "submit" | "reset" => {
            paint_fill_border(canvas, rect, style, resolved_fill(style, CONTROL_BUTTON_BG), 4.0);
            let inner = control_inner_rect(rect, style, [4.0, 12.0, 4.0, 12.0], 0.0);
            paint_control_text(
                canvas,
                inner,
                &button_label(attrs),
                text_color(style),
                style,
                true,
                true,
                font_registry,
                paragraph_cache,
                node_key,
            );
        }
        _ => {
            paint_fill_border(canvas, rect, style, resolved_fill(style, CONTROL_WHITE), 4.0);
            let (text, is_placeholder) = resolve_input_text(attrs);
            let color = if is_placeholder {
                CONTROL_PLACEHOLDER_COLOR
            } else {
                text_color(style)
            };
            let inner = control_inner_rect(rect, style, [4.0, 8.0, 4.0, 8.0], 0.0);
            paint_control_text(
                canvas,
                inner,
                &text,
                color,
                style,
                false,
                true,
                font_registry,
                paragraph_cache,
                node_key,
            );
        }
    }
}

/// Renders a `<textarea>` mockup: padded multi-line text box.
#[allow(clippy::too_many_arguments)]
pub fn render_textarea_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    content: Option<&str>,
    style: Option<&Style>,
    font_registry: &crate::fonts::FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    node_key: &str,
) {
    let (w, h) = (rect.width(), rect.height());
    if w <= 0.0 || h <= 0.0 || !w.is_finite() || !h.is_finite() {
        return;
    }
    paint_fill_border(canvas, rect, style, resolved_fill(style, CONTROL_WHITE), 4.0);
    let (text, is_placeholder) = resolve_textarea_text(attrs, content);
    let color = if is_placeholder {
        CONTROL_PLACEHOLDER_COLOR
    } else {
        text_color(style)
    };
    let inner = control_inner_rect(rect, style, [8.0, 8.0, 8.0, 8.0], 0.0);
    paint_control_text(
        canvas,
        inner,
        &text,
        color,
        style,
        false,
        false,
        font_registry,
        paragraph_cache,
        node_key,
    );
}

/// Renders a `<select>` mockup: dropdown box, selected-option text, and a
/// right-aligned chevron. `<option>`/`<optgroup>` children are data only.
#[allow(clippy::too_many_arguments)]
pub fn render_select_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    children: &[ResolvedNode],
    font_registry: &crate::fonts::FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    node_key: &str,
) {
    let (w, h) = (rect.width(), rect.height());
    if w <= 0.0 || h <= 0.0 || !w.is_finite() || !h.is_finite() {
        return;
    }
    paint_fill_border(canvas, rect, style, resolved_fill(style, CONTROL_WHITE), 4.0);
    let color = text_color(style);
    let text = select_selected_text(attrs, children);
    let inner = control_inner_rect(rect, style, [4.0, 8.0, 4.0, 8.0], 24.0);
    paint_control_text(
        canvas,
        inner,
        &text,
        color,
        style,
        false,
        true,
        font_registry,
        paragraph_cache,
        node_key,
    );
    let chevron_cx = (rect.right() - 14.0).max(rect.left() + 10.0);
    paint_disclosure_triangle(canvas, chevron_cx, rect.top() + h / 2.0, 10.0, false, color);
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    fn spec(pairs: &[(&str, serde_json::Value)]) -> MeterSpec {
        MeterSpec::from_attrs(&attrs(pairs))
    }

    #[test]
    fn meter_optimum_region_is_green() {
        // Default optimum (mid); value in middle band.
        let s = spec(&[("value", serde_json::json!(0.5))]);
        assert_eq!(s.band_distance(), 0);
        assert_eq!(meter_band_color(&s), METER_COLOR_OPTIMUM);
        assert!((s.ratio() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn meter_one_band_away_is_amber() {
        // Optimum high (0.9), value in middle band -> one band away.
        let s = spec(&[
            ("value", serde_json::json!(0.5)),
            ("low", serde_json::json!(0.2)),
            ("high", serde_json::json!(0.8)),
            ("optimum", serde_json::json!(0.9)),
        ]);
        assert_eq!(s.band_distance(), 1);
        assert_eq!(meter_band_color(&s), METER_COLOR_WARNING);
    }

    #[test]
    fn meter_two_bands_away_is_red() {
        // Optimum low, value in high band -> two bands away.
        let s = spec(&[
            ("value", serde_json::json!(0.9)),
            ("low", serde_json::json!(0.2)),
            ("high", serde_json::json!(0.8)),
            ("optimum", serde_json::json!(0.1)),
        ]);
        assert_eq!(s.band_distance(), 2);
        assert_eq!(meter_band_color(&s), METER_COLOR_CRITICAL);
    }

    #[test]
    fn meter_clamps_out_of_range_values() {
        let over = spec(&[("value", serde_json::json!(999.0)), ("max", serde_json::json!(10.0))]);
        assert_eq!(over.value, 10.0);
        assert_eq!(over.ratio(), 1.0);
        let under = spec(&[("value", serde_json::json!(-5.0))]);
        assert_eq!(under.value, 0.0);
        assert_eq!(under.ratio(), 0.0);
        // max < min collapses to min (HTML normalization).
        let inverted = spec(&[
            ("value", serde_json::json!(1.0)),
            ("min", serde_json::json!(5.0)),
            ("max", serde_json::json!(2.0)),
        ]);
        assert_eq!(inverted.max, 5.0);
        assert_eq!(inverted.ratio(), 0.0);
        // String numbers parse too (attrs often arrive as strings).
        let s = spec(&[("value", serde_json::json!("0.25"))]);
        assert!((s.ratio() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn meter_animatable_value_changes_ratio_and_band() {
        // The painter feeds animation-evaluated attrs here; different
        // evaluated values must move both ratio and band color.
        let bands = [
            ("low", serde_json::json!(0.2)),
            ("high", serde_json::json!(0.8)),
            ("optimum", serde_json::json!(0.1)),
        ];
        let mut early_pairs: Vec<(&str, serde_json::Value)> = bands.to_vec();
        early_pairs.push(("value", serde_json::json!(0.1)));
        let mut late_pairs: Vec<(&str, serde_json::Value)> = bands.to_vec();
        late_pairs.push(("value", serde_json::json!(0.5)));
        let early = attrs(&early_pairs);
        let late = attrs(&late_pairs);
        assert!((meter_fill_ratio(&early) - 0.1).abs() < 1e-6);
        assert!((meter_fill_ratio(&late) - 0.5).abs() < 1e-6);
        assert_eq!(
            meter_band_color(&MeterSpec::from_attrs(&early)),
            METER_COLOR_OPTIMUM
        );
        assert_eq!(
            meter_band_color(&MeterSpec::from_attrs(&late)),
            METER_COLOR_WARNING
        );
    }

    #[test]
    fn meter_author_color_override_wins() {
        let a = attrs(&[
            ("value", serde_json::json!(0.5)),
            ("color", serde_json::json!("#123456")),
        ]);
        let c = meter_fill_color(&a, None);
        assert!((c.r - 0x12 as f32 / 255.0).abs() < 1e-4);
        assert!((c.g - 0x34 as f32 / 255.0).abs() < 1e-4);
        assert!((c.b - 0x56 as f32 / 255.0).abs() < 1e-4);
    }

    #[test]
    fn meter_renders_optimum_and_warning_pixels() {
        let render = |pairs: &[(&str, serde_json::Value)]| -> Vec<u8> {
            let mut surface = surfaces::raster_n32_premul((160, 60)).unwrap();
            let canvas = surface.canvas();
            canvas.clear(skia_safe::Color::TRANSPARENT);
            render_meter_node(
                canvas,
                Rect::from_xywh(10.0, 20.0, 120.0, 16.0),
                &attrs(pairs),
                None,
            );
            let (w, h) = (surface.width(), surface.height());
            let info = skia_safe::ImageInfo::new(
                (w, h),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Unpremul,
                None,
            );
            let mut buf = vec![0u8; (w * h * 4) as usize];
            assert!(surface.read_pixels(&info, &mut buf, (w * 4) as usize, (0, 0)));
            buf
        };
        let px = |buf: &[u8], x: usize, y: usize| -> [u8; 4] {
            let i = (y * 160 + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };
        // Green fill at value 0.5 covers x=40 (rect 10..130, fill to 70).
        let green = render(&[("value", serde_json::json!(0.5))]);
        let p = px(&green, 40, 28);
        assert!(p[1] > 150 && p[0] < 120, "expected green fill, got {p:?}");
        // Amber: optimum low region, value in middle band.
        let amber = render(&[
            ("value", serde_json::json!(0.5)),
            ("low", serde_json::json!(0.2)),
            ("high", serde_json::json!(0.8)),
            ("optimum", serde_json::json!(0.1)),
        ]);
        let p = px(&amber, 40, 28);
        assert!(p[0] > 180 && p[1] > 100 && p[2] < 100, "expected amber fill, got {p:?}");
        assert_ne!(green, amber);
    }

    #[test]
    fn open_disabled_truthiness() {
        assert!(!is_open(&attrs(&[])));
        assert!(is_open(&attrs(&[("open", serde_json::json!(true))])));
        assert!(is_open(&attrs(&[("open", serde_json::json!("open"))])));
        assert!(!is_open(&attrs(&[("open", serde_json::json!(false))])));
        assert!(!is_open(&attrs(&[("open", serde_json::json!("false"))])));
        assert!(!is_open(&attrs(&[("open", serde_json::json!("FALSE"))])));
        assert_eq!(button_opacity_factor(&attrs(&[("disabled", serde_json::json!(true))])), 0.5);
        assert_eq!(button_opacity_factor(&attrs(&[("disabled", serde_json::json!("false"))])), 1.0);
        assert_eq!(button_opacity_factor(&attrs(&[])), 1.0);
    }

    // --- Phase 4: <input> sizing / masking / range / checked / hidden ---

    #[test]
    fn phase4_input_intrinsic_size_by_type() {
        let size = |pairs: &[(&str, serde_json::Value)]| input_intrinsic_size(&attrs(pairs));
        for t in ["text", "email", "url", "search", "number", "tel", "date", "password"] {
            assert_eq!(size(&[("type", serde_json::json!(t))]), (180.0, 32.0), "{t}");
        }
        assert_eq!(size(&[]), (180.0, 32.0), "absent type defaults to text");
        assert_eq!(size(&[("type", serde_json::json!("TEXT"))]), (180.0, 32.0), "case-insensitive");
        assert_eq!(size(&[("type", serde_json::json!("bogus"))]), (180.0, 32.0), "unknown falls back to text");
        assert_eq!(size(&[("type", serde_json::json!("checkbox"))]), (16.0, 16.0));
        assert_eq!(size(&[("type", serde_json::json!("radio"))]), (16.0, 16.0));
        assert_eq!(size(&[("type", serde_json::json!("range"))]), (140.0, 20.0));
        assert_eq!(size(&[("type", serde_json::json!("color"))]), (44.0, 24.0));
        assert_eq!(size(&[("type", serde_json::json!("hidden"))]), (0.0, 0.0));
        // Buttons: sensible minimum, growing with the label.
        assert_eq!(size(&[("type", serde_json::json!("button"))]), (80.0, 32.0));
        let submit = size(&[("type", serde_json::json!("submit"))]);
        assert!(submit.0 >= 80.0 && submit.1 == 32.0, "submit default label sizes the box: {submit:?}");
        let long = size(&[
            ("type", serde_json::json!("button")),
            ("value", serde_json::json!("A very long button label here")),
        ]);
        assert!(long.0 > 160.0, "long label widens the button: {long:?}");
        assert_eq!(input_type(&attrs(&[("type", serde_json::json!(" HiDdEn "))])), "hidden");
    }

    #[test]
    fn phase4_password_bullet_masking() {
        assert_eq!(password_mask("secret"), "\u{2022}".repeat(6));
        assert_eq!(password_mask(""), "");
        assert_eq!(password_mask("pä55"), "\u{2022}".repeat(4), "counts chars, not bytes");
        let (text, is_ph) = resolve_input_text(&attrs(&[
            ("type", serde_json::json!("password")),
            ("value", serde_json::json!("hunter2")),
            ("placeholder", serde_json::json!("Password")),
        ]));
        assert_eq!(text, "\u{2022}".repeat(7));
        assert!(!is_ph);
        // Empty password shows the placeholder unmasked, muted.
        let (text, is_ph) = resolve_input_text(&attrs(&[
            ("type", serde_json::json!("password")),
            ("placeholder", serde_json::json!("Password")),
        ]));
        assert_eq!((text.as_str(), is_ph), ("Password", true));
    }

    #[test]
    fn phase4_range_ratio_and_thumb_math() {
        let ratio = |pairs: &[(&str, serde_json::Value)]| range_ratio(&attrs(pairs));
        assert!((ratio(&[("value", serde_json::json!(25.0))]) - 0.25).abs() < 1e-6);
        assert!((ratio(&[
            ("min", serde_json::json!(10.0)),
            ("max", serde_json::json!(20.0)),
            ("value", serde_json::json!(15.0)),
        ]) - 0.5)
            .abs()
            < 1e-6);
        assert_eq!(ratio(&[("value", serde_json::json!(999.0))]), 1.0, "clamped high");
        assert_eq!(ratio(&[("value", serde_json::json!(-5.0))]), 0.0, "clamped low");
        assert_eq!(ratio(&[("value", serde_json::json!("50"))]), 0.5, "string numbers parse");
        assert_eq!(
            ratio(&[
                ("min", serde_json::json!(5.0)),
                ("max", serde_json::json!(2.0)),
                ("value", serde_json::json!(5.0)),
            ]),
            0.0,
            "max <= min collapses to 0"
        );
        // Thumb center interpolates between the inset track ends.
        assert_eq!(range_thumb_center(0.0, 140.0, 7.0, 0.0), 7.0);
        assert_eq!(range_thumb_center(0.0, 140.0, 7.0, 1.0), 133.0);
        assert!((range_thumb_center(0.0, 140.0, 7.0, 0.25) - 38.5).abs() < 1e-6);
    }

    #[test]
    fn phase4_checked_truthiness() {
        assert!(is_checked(&attrs(&[("checked", serde_json::json!(true))])));
        assert!(is_checked(&attrs(&[("checked", serde_json::json!("checked"))])));
        assert!(!is_checked(&attrs(&[])));
        assert!(!is_checked(&attrs(&[("checked", serde_json::json!(false))])));
        assert!(!is_checked(&attrs(&[("checked", serde_json::json!("false"))])));
    }

    #[test]
    fn phase4_textarea_sizing_and_text_resolution() {
        let size = |pairs: &[(&str, serde_json::Value)]| textarea_intrinsic_size(&attrs(pairs));
        assert_eq!(size(&[]), (220.0, 80.0), "defaults");
        assert_eq!(
            size(&[("cols", serde_json::json!(40.0)), ("rows", serde_json::json!(5.0))]),
            (440.0, 200.0)
        );
        assert_eq!(size(&[("cols", serde_json::json!("10"))]).0, 110.0, "string cols parse");
        assert!(size(&[("cols", serde_json::json!(30.0))]).0 > size(&[]).0);
        assert!(size(&[("rows", serde_json::json!(4.0))]).1 > size(&[]).1);

        let (text, is_ph) = resolve_textarea_text(
            &attrs(&[("value", serde_json::json!("from value"))]),
            Some("from content"),
        );
        assert_eq!((text.as_str(), is_ph), ("from content", false), "content wins over value");
        let (text, is_ph) = resolve_textarea_text(&attrs(&[("value", serde_json::json!("v"))]), None);
        assert_eq!((text.as_str(), is_ph), ("v", false));
        let (text, is_ph) = resolve_textarea_text(
            &attrs(&[("placeholder", serde_json::json!("Write…"))]),
            Some(""),
        );
        assert_eq!((text.as_str(), is_ph), ("Write…", true));
    }

    fn rn(
        tag: &str,
        pairs: &[(&str, serde_json::Value)],
        content: Option<&str>,
        children: Vec<ResolvedNode>,
    ) -> ResolvedNode {
        ResolvedNode {
            id: None,
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: tag.to_string(),
                attrs: attrs(pairs),
                content: content.map(str::to_string),
                ..Default::default()
            },
            children,
            resolved_attr_times: Default::default(),
        }
    }

    fn option(text: &str, pairs: &[(&str, serde_json::Value)]) -> ResolvedNode {
        rn("option", pairs, Some(text), vec![])
    }

    #[test]
    fn phase4_select_selected_option_resolution() {
        // First option with truthy `selected` wins.
        let children = vec![
            option("Apple", &[]),
            option("Banana", &[("selected", serde_json::json!(true))]),
            option("Cherry", &[("selected", serde_json::json!(true))]),
        ];
        assert_eq!(select_selected_text(&attrs(&[]), &children), "Banana");
        assert_eq!(
            select_selected_text(&attrs(&[("value", serde_json::json!("Cherry"))]), &children),
            "Banana",
            "selected beats select value match"
        );
        // Nested <optgroup><option selected> is found recursively.
        let grouped = vec![
            option("Apple", &[]),
            rn(
                "optgroup",
                &[("label", serde_json::json!("Fruit"))],
                None,
                vec![option("Pear", &[("selected", serde_json::json!("selected"))])],
            ),
        ];
        assert_eq!(select_selected_text(&attrs(&[]), &grouped), "Pear");
        // Matching `select.attrs.value` (against option value attr) next.
        let valued = vec![
            option("Apple", &[("value", serde_json::json!("a"))]),
            option("Banana", &[("value", serde_json::json!("b"))]),
        ];
        assert_eq!(
            select_selected_text(&attrs(&[("value", serde_json::json!("b"))]), &valued),
            "Banana"
        );
        // Fallback: first option; no options: empty.
        assert_eq!(select_selected_text(&attrs(&[]), &valued), "Apple");
        assert_eq!(select_selected_text(&attrs(&[]), &[]), "");
        // `selected="false"` does not count.
        let falsy = vec![
            option("Apple", &[("selected", serde_json::json!("false"))]),
            option("Banana", &[]),
        ];
        assert_eq!(select_selected_text(&attrs(&[]), &falsy), "Apple");
    }

    #[test]
    fn phase4_output_text_resolution() {
        assert_eq!(resolve_output_text(&attrs(&[]), Some("42")), "42");
        assert_eq!(
            resolve_output_text(&attrs(&[("value", serde_json::json!(42.0))]), None),
            "42"
        );
        assert_eq!(
            resolve_output_text(&attrs(&[("value", serde_json::json!("from value"))]), Some("from content")),
            "from content",
            "content wins over value"
        );
        assert_eq!(resolve_output_text(&attrs(&[]), None), "");
    }

    #[test]
    fn phase4_render_pixels_checkbox_radio_range_color_hidden_select() {
        let registry = crate::fonts::FontRegistry::new();
        let render_input = |pairs: &[(&str, serde_json::Value)], rect: Rect| -> Vec<u8> {
            let mut surface = surfaces::raster_n32_premul((220, 80)).unwrap();
            let canvas = surface.canvas();
            canvas.clear(skia_safe::Color::TRANSPARENT);
            render_input_node(canvas, rect, &attrs(pairs), None, &registry, None, "test-input");
            let info = skia_safe::ImageInfo::new(
                (220, 80),
                skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Unpremul,
                None,
            );
            let mut buf = vec![0u8; 220 * 80 * 4];
            assert!(surface.read_pixels(&info, &mut buf, 220 * 4, (0, 0)));
            buf
        };
        let px = |buf: &[u8], x: usize, y: usize| -> [u8; 4] {
            let i = (y * 220 + x) * 4;
            [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
        };
        // Checkbox: checked center is accent blue, unchecked is white.
        let rect = Rect::from_xywh(20.0, 20.0, 16.0, 16.0);
        let checked = render_input(
            &[
                ("type", serde_json::json!("checkbox")),
                ("checked", serde_json::json!(true)),
            ],
            rect,
        );
        let p = px(&checked, 21, 28);
        assert!(p[2] > 180 && p[0] < 120, "checked checkbox accent at (21,28), got {p:?}");
        let unchecked = render_input(&[("type", serde_json::json!("checkbox"))], rect);
        let p = px(&unchecked, 28, 28);
        assert!(p[0] > 240 && p[1] > 240 && p[2] > 240, "unchecked checkbox white center, got {p:?}");
        // Radio: checked center dot is accent, unchecked is white.
        let rect = Rect::from_xywh(20.0, 20.0, 16.0, 16.0);
        let checked =
            render_input(&[("type", serde_json::json!("radio")), ("checked", serde_json::json!(true))], rect);
        let p = px(&checked, 28, 28);
        assert!(p[2] > 180 && p[0] < 120, "checked radio dot at center, got {p:?}");
        let unchecked = render_input(&[("type", serde_json::json!("radio"))], rect);
        let p = px(&unchecked, 28, 28);
        assert!(p[0] > 240 && p[1] > 240, "unchecked radio white center, got {p:?}");
        // Range: filled portion reaches x=120 only at ratio 0.75 (rect x 10..150).
        let rect = Rect::from_xywh(10.0, 30.0, 140.0, 20.0);
        let low = render_input(
            &[("type", serde_json::json!("range")), ("value", serde_json::json!(25.0))],
            rect,
        );
        let p = px(&low, 100, 40);
        assert!(p[0] > 200 && p[1] > 200, "range 0.25 track grey at x=100, got {p:?}");
        let high = render_input(
            &[("type", serde_json::json!("range")), ("value", serde_json::json!(75.0))],
            rect,
        );
        let p = px(&high, 100, 40);
        assert!(p[2] > 180 && p[0] < 120, "range 0.75 filled accent at x=100, got {p:?}");
        // Color swatch takes the parsed value color.
        let rect = Rect::from_xywh(20.0, 20.0, 44.0, 24.0);
        let buf = render_input(
            &[("type", serde_json::json!("color")), ("value", serde_json::json!("#ff0000"))],
            rect,
        );
        let p = px(&buf, 42, 32);
        assert!(p[0] > 200 && p[1] < 80 && p[2] < 80, "red swatch center, got {p:?}");
        // Hidden renders nothing at all.
        let buf = render_input(
            &[("type", serde_json::json!("hidden")), ("value", serde_json::json!("x"))],
            Rect::from_xywh(20.0, 20.0, 180.0, 32.0),
        );
        assert!(buf.iter().all(|&v| v == 0), "hidden input must paint nothing");
        // Select chevron paints dark pixels near the right edge.
        let mut surface = surfaces::raster_n32_premul((220, 80)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let children = vec![option("Apple", &[])];
        render_select_node(
            canvas,
            Rect::from_xywh(10.0, 20.0, 180.0, 32.0),
            &attrs(&[]),
            None,
            &children,
            &registry,
            None,
            "test-select",
        );
        let info = skia_safe::ImageInfo::new(
            (220, 80),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let mut buf = vec![0u8; 220 * 80 * 4];
        assert!(surface.read_pixels(&info, &mut buf, 220 * 4, (0, 0)));
        // Chevron center x = 190-14 = 176, cy = 36.
        let p = px(&buf, 176, 36);
        assert!(p[0] < 100 && p[1] < 100 && p[2] < 100, "dark chevron at (176,36), got {p:?}");
    }
}
