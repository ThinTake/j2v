//! HTML Phase 3 static form chrome: `<meter>` gauge, plus shared
//! boolean-attribute helpers (`open`/`disabled`) for `<details>`,
//! `<dialog>`, and `<button>` used by the painter and layout bridge.

use std::collections::HashMap;

use j2v_types::style::Style;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, PathBuilder, Point, RRect, Rect};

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
}
