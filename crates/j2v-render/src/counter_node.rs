//! `<counter>` node — animated numbers with formatting.
//!
//! Port of `packages/core/src/nodes/counter.ts`. `evaluate_counter_value`
//! and `format_counter_number` are parity ports of the TS helpers: same
//! keyframe semantics, same `delay`/`rollDuration` windowing, same default
//! easing (`easeOutCubic`), same `standard` / `compact` / `timer` /
//! `currency` / `percentage` formatting rules.

use std::collections::HashMap;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use skia_safe::{Canvas, Color4f, Point, Rect};

use crate::fonts::FontRegistry;
use crate::text::{render_cached_paragraph_or_create, TextRenderParams};

// ---------------------------------------------------------------------------
// Attr helpers
// ---------------------------------------------------------------------------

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

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn parse_time_secs_attr(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| {
        if let Some(n) = v.as_f64() {
            Some(n)
        } else {
            v.as_str()
                .map(|s| j2v_animation::interpolate::parse_time_secs(s, 30.0) as f64)
        }
    })
}

fn parse_time_secs_value(v: &serde_json::Value) -> f64 {
    if let Some(n) = v.as_f64() {
        n
    } else if let Some(s) = v.as_str() {
        j2v_animation::interpolate::parse_time_secs(s, 30.0) as f64
    } else {
        0.0
    }
}

// ---------------------------------------------------------------------------
// JS-parity easing (mirrors packages/core/src/animation/easing.ts,
// default easeOutCubic for counters)
// ---------------------------------------------------------------------------

fn bounce_out(t: f32) -> f32 {
    let n1 = 7.5625;
    let d1 = 2.75;
    if t < 1.0 / d1 {
        n1 * t * t
    } else if t < 2.0 / d1 {
        let t = t - 1.5 / d1;
        n1 * t * t + 0.75
    } else if t < 2.5 / d1 {
        let t = t - 2.25 / d1;
        n1 * t * t + 0.9375
    } else {
        let t = t - 2.625 / d1;
        n1 * t * t + 0.984375
    }
}

fn solve_cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let mut t = x;
    for _ in 0..6 {
        let cx = 3.0 * (1.0 - t).powi(2) * t * x1 + 3.0 * (1.0 - t) * t.powi(2) * x2 + t.powi(3);
        let dx = 3.0 * (1.0 - t).powi(2) * x1 + 6.0 * (1.0 - t) * t * (x2 - x1)
            + 3.0 * t.powi(2) * (1.0 - x2);
        if dx.abs() < 1e-6 {
            break;
        }
        t = (t - (cx - x) / dx).clamp(0.0, 1.0);
    }
    3.0 * (1.0 - t).powi(2) * t * y1 + 3.0 * (1.0 - t) * t.powi(2) * y2 + t.powi(3)
}

fn js_ease(name: &str, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    // Parameterized springs delegate to the shared solver. Bare "spring"
    // keeps the legacy formula below for bit-compatible renders.
    if name.trim().to_ascii_lowercase().starts_with("spring(") {
        return j2v_animation::Easing::parse(name).evaluate(t);
    }
    match name {
        "linear" => t,
        "easeIn" => t * t,
        "easeOut" => t * (2.0 - t),
        "easeInOut" | "ease" => {
            if t < 0.5 {
                2.0 * t * t
            } else {
                -1.0 + (4.0 - 2.0 * t) * t
            }
        }
        "easeInCubic" => t * t * t,
        "easeOutCubic" => {
            let u = t - 1.0;
            u * u * u + 1.0
        }
        "easeInOutCubic" => {
            if t < 0.5 {
                4.0 * t * t * t
            } else {
                (t - 1.0) * (2.0 * t - 2.0) * (2.0 * t - 2.0) + 1.0
            }
        }
        "easeInBack" => {
            let s = 1.70158;
            t * t * ((s + 1.0) * t - s)
        }
        "easeOutBack" => {
            let s = 1.70158;
            let u = t - 1.0;
            u * u * ((s + 1.0) * u + s) + 1.0
        }
        "easeInOutBack" => {
            let s = 1.70158 * 1.525;
            let mut u = t * 2.0;
            if u < 1.0 {
                0.5 * (u * u * ((s + 1.0) * u - s))
            } else {
                u -= 2.0;
                0.5 * (u * u * ((s + 1.0) * u + s) + 2.0)
            }
        }
        "easeInElastic" => {
            if t <= 0.0 {
                0.0
            } else if t >= 1.0 {
                1.0
            } else {
                -(2.0f32.powf(10.0 * (t - 1.0)))
                    * (((t - 1.0) - 0.075) * (2.0 * std::f32::consts::PI) / 0.3).sin()
            }
        }
        "easeOutElastic" => {
            if t <= 0.0 {
                0.0
            } else if t >= 1.0 {
                1.0
            } else {
                2.0f32.powf(-10.0 * t)
                    * (((t - 0.075) * (2.0 * std::f32::consts::PI) / 0.3).sin())
                    + 1.0
            }
        }
        "easeInBounce" => 1.0 - bounce_out(1.0 - t),
        "easeOutBounce" => bounce_out(t),
        "easeInOutBounce" => {
            if t < 0.5 {
                (1.0 - bounce_out(1.0 - 2.0 * t)) * 0.5
            } else {
                (1.0 + bounce_out(2.0 * t - 1.0)) * 0.5
            }
        }
        "spring" => 1.0 - (t * 4.5 * std::f32::consts::PI).cos() * (-t * 6.0).exp(),
        other => {
            let s = other.trim();
            if s.to_lowercase().starts_with("cubic-bezier(") && s.ends_with(')') {
                let inner = &s[13..s.len() - 1];
                let parts: Vec<&str> = inner.split(',').collect();
                if parts.len() == 4 {
                    if let (Ok(x1), Ok(y1), Ok(x2), Ok(y2)) = (
                        parts[0].trim().parse::<f32>(),
                        parts[1].trim().parse::<f32>(),
                        parts[2].trim().parse::<f32>(),
                        parts[3].trim().parse::<f32>(),
                    ) {
                        if (0.0..=1.0).contains(&x1) && (0.0..=1.0).contains(&x2) {
                            return solve_cubic_bezier(x1, y1, x2, y2, t);
                        }
                    }
                }
            }
            if s.to_lowercase().starts_with("steps(") && s.ends_with(')') {
                let inner = &s[6..s.len() - 1];
                let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
                if let Ok(n) = parts.first().unwrap_or(&"0").parse::<usize>() {
                    if n >= 1 {
                        let is_start = parts
                            .get(1)
                            .map(|p| p.eq_ignore_ascii_case("start") || p.eq_ignore_ascii_case("jump-start"))
                            .unwrap_or(false);
                        if t <= 0.0 {
                            return 0.0;
                        } else if t >= 1.0 {
                            return 1.0;
                        } else if is_start {
                            return ((t * n as f32).floor() + 1.0) / n as f32;
                        } else {
                            return (t * n as f32).floor() / n as f32;
                        }
                    }
                }
            }
            // Counter fallback: easeOutCubic (TS default).
            let u = t - 1.0;
            u * u * u + 1.0
        }
    }
}

// ---------------------------------------------------------------------------
// Evaluation (parity with evaluateCounterValue)
// ---------------------------------------------------------------------------

pub fn evaluate_counter_value(
    local_time: f64,
    attrs: &HashMap<String, serde_json::Value>,
    node_duration: f64,
) -> f64 {
    // 1. Multi-stage keyframes.
    if let Some(kf_val) = attrs.get("keyframes") {
        if let Some(arr) = kf_val.as_array() {
            if !arr.is_empty() {
                let default_easing =
                    attr_str(attrs, "easing").unwrap_or("easeOutCubic").to_string();
                let mut sorted: Vec<(f64, f64, String)> = arr
                    .iter()
                    .filter_map(|k| {
                        let time_v = k.get("time")?;
                        let value = k.get("value")?.as_f64()?;
                        let easing = k
                            .get("easing")
                            .and_then(|e| e.as_str())
                            .unwrap_or(&default_easing)
                            .to_string();
                        Some((parse_time_secs_value(time_v), value, easing))
                    })
                    .collect();
                sorted.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

                if !sorted.is_empty() {
                    if local_time <= sorted[0].0 {
                        return sorted[0].1;
                    }
                    let last = sorted[sorted.len() - 1].clone();
                    if local_time >= last.0 {
                        return last.1;
                    }
                    for w in sorted.windows(2) {
                        let (t0, v0, _) = &w[0];
                        let (t1, v1, e1) = &w[1];
                        if local_time >= *t0 && local_time <= *t1 {
                            let span = t1 - t0;
                            let seg_t = if span > 0.0 {
                                ((local_time - t0) / span).clamp(0.0, 1.0) as f32
                            } else {
                                1.0
                            };
                            let eased = js_ease(e1, seg_t) as f64;
                            return v0 + (v1 - v0) * eased;
                        }
                    }
                    return last.1;
                }
            }
        }
    }

    // 2. Standard from -> to interpolation.
    let from = attr_f64(attrs, "from").unwrap_or(0.0);
    let to = attr_f64(attrs, "to").unwrap_or(100.0);
    let delay = parse_time_secs_attr(attrs, "delay").unwrap_or(0.0);
    let anim_duration = parse_time_secs_attr(attrs, "rollDuration")
        .unwrap_or_else(|| (node_duration - delay).max(0.01));

    if local_time <= delay {
        return from;
    }
    if local_time >= delay + anim_duration {
        return to;
    }
    let raw_t = ((local_time - delay) / anim_duration).clamp(0.0, 1.0) as f32;
    let easing = attr_str(attrs, "easing").unwrap_or("easeOutCubic");
    let eased = js_ease(easing, raw_t) as f64;
    from + (to - from) * eased
}

// ---------------------------------------------------------------------------
// Formatting (parity with formatCounterNumber)
// ---------------------------------------------------------------------------

/// JS `Number.toFixed` equivalent: round half up (Rust's `{:.n$}` rounds
/// half to even, so `(1.25).toFixed(1)` is `"1.3"` in JS but `"1.2"` with
/// native Rust formatting). All inputs here are non-negative.
fn js_to_fixed(value: f64, decimals: usize) -> String {
    let factor = 10f64.powi(decimals as i32);
    let rounded = ((value * factor) + 0.5).floor() / factor;
    let rounded = if rounded == 0.0 { 0.0 } else { rounded };
    format!("{:.d$}", rounded, d = decimals)
}

fn insert_thousand_seps(int_part: &str, sep: &str) -> String {
    if sep.is_empty() || int_part.len() <= 3 {
        return int_part.to_string();
    }
    let mut out = String::with_capacity(int_part.len() + int_part.len() / 3);
    let mut count = 0;
    for c in int_part.chars().rev() {
        if count == 3 {
            out.push_str(sep);
            count = 0;
        }
        out.push(c);
        count += 1;
    }
    out.chars().rev().collect()
}

pub fn format_counter_number(
    value: f64,
    attrs: &HashMap<String, serde_json::Value>,
) -> String {
    let format = attr_str(attrs, "format").unwrap_or("standard");
    let decimal_sep = attr_str(attrs, "decimalSeparator").unwrap_or(".");
    let thousand_sep = attr_str(attrs, "thousandSeparator").unwrap_or(",");
    let mut prefix = attr_str(attrs, "prefix").unwrap_or("").to_string();
    let mut suffix = attr_str(attrs, "suffix").unwrap_or("").to_string();

    // Timer format (MM:SS or HH:MM:SS).
    if format == "timer" {
        let total_sec = value.floor().max(0.0) as i64;
        let hours = total_sec / 3600;
        let minutes = (total_sec % 3600) / 60;
        let seconds = total_sec % 60;
        let time_str = if hours > 0 {
            format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
        } else {
            format!("{:02}:{:02}", minutes, seconds)
        };
        return format!("{}{}{}", prefix, time_str, suffix);
    }

    // Compact abbreviation (1.5M, 42.5k).
    if format == "compact" {
        let decimals = attr_f64(attrs, "decimals").map(|d| d as usize);
        let abs = value.abs();
        let sign = if value < 0.0 { "-" } else { "" };
        let mut compact = if abs >= 1_000_000_000.0 {
            format!("{}B", js_to_fixed(abs / 1_000_000_000.0, decimals.unwrap_or(1)))
        } else if abs >= 1_000_000.0 {
            format!("{}M", js_to_fixed(abs / 1_000_000.0, decimals.unwrap_or(1)))
        } else if abs >= 1_000.0 {
            format!("{}k", js_to_fixed(abs / 1_000.0, decimals.unwrap_or(1)))
        } else {
            js_to_fixed(abs, decimals.unwrap_or(0))
        };
        if decimal_sep != "." {
            compact = compact.replace('.', decimal_sep);
        }
        return format!("{}{}{}{}", prefix, sign, compact, suffix);
    }

    if format == "currency" {
        if attr_str(attrs, "prefix").is_none() {
            prefix = "$".to_string();
        }
    } else if format == "percentage" && attr_str(attrs, "suffix").is_none() {
        suffix = "%".to_string();
    }

    let decimals = attr_f64(attrs, "decimals").map(|d| d.clamp(0.0, 10.0) as usize).unwrap_or_else(|| {
        if format == "currency" {
            2
        } else {
            let to = attr_f64(attrs, "to").unwrap_or(100.0);
            let from = attr_f64(attrs, "from").unwrap_or(0.0);
            if to.fract() == 0.0 && from.fract() == 0.0 {
                0
            } else {
                1
            }
        }
    });

    let fixed = js_to_fixed(value.abs(), decimals);
    let (int_part, dec_part) = match fixed.split_once('.') {
        Some((i, d)) => (i.to_string(), Some(d.to_string())),
        None => (fixed, None),
    };
    let grouped = insert_thousand_seps(&int_part, thousand_sep);
    let sign = if value < 0.0 { "-" } else { "" };
    let number = match (dec_part, decimals) {
        (Some(d), n) if n > 0 => format!("{}{}{}", grouped, decimal_sep, d),
        _ => grouped,
    };
    format!("{}{}{}{}", prefix, sign, number, suffix)
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// Renders a `<counter>` node into `rect` (local node space).
pub fn render_counter_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    let node_duration = (active_state.node.resolved_end - active_state.node.resolved_start)
        .max(0.01);
    let value = evaluate_counter_value(active_state.local_time, attrs, node_duration);
    let text = format_counter_number(value, attrs);
    if text.is_empty() {
        return;
    }

    let font_size = style
        .and_then(|s| s.font_size.clone())
        .map(|s| match s {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => (h * p).max(8.0),
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(h).max(8.0),
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        })
        .unwrap_or(32.0);
    let font_weight = style
        .and_then(|s| s.font_weight)
        .map(|x| x.to_u16())
        .unwrap_or(700);
    let font_family = style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or("Google Sans");
    let color = style
        .and_then(|s| s.color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
    let align = match style.and_then(|s| s.text_align) {
        Some(j2v_types::style::TextAlign::Center) => skia_safe::textlayout::TextAlign::Center,
        Some(j2v_types::style::TextAlign::Right) => skia_safe::textlayout::TextAlign::Right,
        Some(j2v_types::style::TextAlign::Justify) => skia_safe::textlayout::TextAlign::Justify,
        _ => skia_safe::textlayout::TextAlign::Left,
    };

    let params = TextRenderParams {
        text: &text,
        font_family,
        font_size,
        font_weight,
        font_style: style.and_then(|s| s.font_style),
        color,
        text_align: align,
        line_height: style.and_then(|s| s.line_height_val()),
        letter_spacing: style.and_then(|s| s.letter_spacing_px()),
        word_spacing: style.and_then(|s| s.word_spacing_px()),
        direction: style.and_then(|s| s.direction),
        text_transform: style.and_then(|s| s.text_transform),
        white_space: style.and_then(|s| s.white_space),
        ..Default::default()
    };
    // Static cache key is safe: the paragraph hash covers text + font params.
    render_cached_paragraph_or_create(
        canvas,
        Point::new(0.0, 0.0),
        "counter_value",
        &params,
        font_registry,
        w.max(1.0),
        paragraph_cache,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    fn read_rgba(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let (w, h) = (surface.width(), surface.height());
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row_bytes = (w * 4) as usize;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        assert!(surface.read_pixels(&info, &mut buf, row_bytes, (0, 0)));
        buf
    }

    fn resolved_node() -> j2v_timeline::types::ResolvedNode {
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "counter"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "counter".to_string(),
            resolved_start: 0.0,
            resolved_end: 2.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    fn render_text_pixels(
        w: i32,
        h: i32,
        attrs_map: &HashMap<String, serde_json::Value>,
        local_time: f64,
    ) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let fonts = FontRegistry::new();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_counter_node(
            canvas,
            Rect::from_xywh(0.0, 0.0, w as f32, h as f32),
            attrs_map,
            None,
            &st,
            &fonts,
            None,
        );
        read_rgba(&mut surface)
    }

    #[test]
    fn test_interpolates_standard_values() {
        let a = attrs(&[
            ("from", serde_json::json!(0.0)),
            ("to", serde_json::json!(100.0)),
            ("rollDuration", serde_json::json!("2s")),
            ("easing", serde_json::json!("linear")),
        ]);
        assert_eq!(evaluate_counter_value(0.0, &a, 2.0), 0.0);
        assert_eq!(evaluate_counter_value(1.0, &a, 2.0), 50.0);
        assert_eq!(evaluate_counter_value(2.0, &a, 2.0), 100.0);
        assert_eq!(evaluate_counter_value(3.0, &a, 2.0), 100.0);
    }

    #[test]
    fn test_multi_stage_keyframes() {
        let a = attrs(&[(
            "keyframes",
            serde_json::json!([
                {"time": "0s", "value": 0, "easing": "linear"},
                {"time": "1s", "value": 50, "easing": "linear"},
                {"time": "3s", "value": 250, "easing": "linear"}
            ]),
        )]);
        assert_eq!(evaluate_counter_value(0.0, &a, 3.0), 0.0);
        assert_eq!(evaluate_counter_value(0.5, &a, 3.0), 25.0);
        assert_eq!(evaluate_counter_value(1.0, &a, 3.0), 50.0);
        assert_eq!(evaluate_counter_value(2.0, &a, 3.0), 150.0);
        assert_eq!(evaluate_counter_value(3.0, &a, 3.0), 250.0);
    }

    #[test]
    fn test_format_currency_compact_timer() {
        assert_eq!(
            format_counter_number(142500.5, &attrs(&[("format", serde_json::json!("currency"))])),
            "$142,500.50"
        );
        assert_eq!(
            format_counter_number(
                1000000.0,
                &attrs(&[
                    ("format", serde_json::json!("currency")),
                    ("prefix", serde_json::json!("€"))
                ])
            ),
            "€1,000,000.00"
        );
        assert_eq!(
            format_counter_number(
                1250.0,
                &attrs(&[
                    ("format", serde_json::json!("compact")),
                    ("decimals", serde_json::json!(1))
                ])
            ),
            "1.3k"
        );
        assert_eq!(
            format_counter_number(
                45200000.0,
                &attrs(&[
                    ("format", serde_json::json!("compact")),
                    ("decimals", serde_json::json!(1)),
                    ("suffix", serde_json::json!(" users"))
                ])
            ),
            "45.2M users"
        );
        assert_eq!(
            format_counter_number(
                2500000000.0,
                &attrs(&[
                    ("format", serde_json::json!("compact")),
                    ("decimals", serde_json::json!(2))
                ])
            ),
            "2.50B"
        );
        assert_eq!(
            format_counter_number(75.0, &attrs(&[("format", serde_json::json!("timer"))])),
            "01:15"
        );
        assert_eq!(
            format_counter_number(3665.0, &attrs(&[("format", serde_json::json!("timer"))])),
            "01:01:05"
        );
    }

    #[test]
    fn test_format_separators_prefix_suffix() {
        let a = attrs(&[
            ("decimalSeparator", serde_json::json!(",")),
            ("thousandSeparator", serde_json::json!(".")),
            ("decimals", serde_json::json!(2)),
        ]);
        assert_eq!(format_counter_number(1234567.89, &a), "1.234.567,89");
        let b = attrs(&[
            ("prefix", serde_json::json!("$")),
            ("from", serde_json::json!(0)),
            ("to", serde_json::json!(500)),
        ]);
        assert_eq!(format_counter_number(500.0, &b), "$500");
        let c = attrs(&[("format", serde_json::json!("percentage"))]);
        assert_eq!(format_counter_number(42.0, &c), "42%");
    }

    #[test]
    fn test_render_animates_and_is_deterministic() {
        let a = attrs(&[
            ("from", serde_json::json!(0.0)),
            ("to", serde_json::json!(500.0)),
            ("rollDuration", serde_json::json!("2s")),
            ("easing", serde_json::json!("linear")),
            ("prefix", serde_json::json!("$")),
        ]);
        let early = render_text_pixels(400, 80, &a, 0.1);
        let late = render_text_pixels(400, 80, &a, 1.9);
        assert_ne!(early, late, "counter text must change over time");
        assert!(late.iter().any(|&v| v > 0));
        let again = render_text_pixels(400, 80, &a, 1.9);
        assert_eq!(late, again);
    }
}
