//! `<ticker>` node — seamless scrolling text belt.
//!
//! Port of `packages/core/src/nodes/ticker.ts`. The TS node builds a DOM
//! track with two identical copies and translates it by
//! `(elementTime * speed) % halfTrack`. This port reproduces that motion
//! with Skia: item widths are measured with the same HarfBuzz shaping used
//! for layout (`create_paragraph(...).max_intrinsic_width()`), a period of
//! one full copy (items + separators + gaps) is computed, and enough copies
//! are painted to cover the node rect at `offset = (t * speed) % period`.

use std::collections::HashMap;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use skia_safe::{Canvas, Color4f, Point, Rect};

use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, TextRenderParams};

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

fn parse_color_opt(s: &str) -> Option<Color4f> {
    j2v_types::values::Color::from_hex(s)
        .or_else(|| j2v_types::values::Color::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

pub fn ticker_items(attrs: &HashMap<String, serde_json::Value>) -> Vec<String> {
    attrs
        .get("items")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(|s| s.to_string()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

fn measure_text(
    text: &str,
    font_family: &str,
    font_size: f32,
    font_weight: u16,
    letter_spacing: Option<f32>,
    font_registry: &FontRegistry,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let params = TextRenderParams {
        text,
        font_family,
        font_size,
        font_weight,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        letter_spacing,
        ..Default::default()
    };
    create_paragraph(&params, font_registry, 100_000.0).max_intrinsic_width()
}

/// Width of one seamless loop copy: every item followed by a gap, with a
/// separator + gap between items when a separator is set.
#[allow(clippy::too_many_arguments)]
pub fn ticker_period(
    items: &[String],
    separator: &str,
    gap: f32,
    font_family: &str,
    font_size: f32,
    font_weight: u16,
    letter_spacing: Option<f32>,
    font_registry: &FontRegistry,
) -> f32 {
    if items.is_empty() {
        return 0.0;
    }
    let sep_w = measure_text(
        separator,
        font_family,
        font_size,
        font_weight,
        letter_spacing,
        font_registry,
    );
    let mut period = 0.0;
    for item in items {
        period += measure_text(
            item,
            font_family,
            font_size,
            font_weight,
            letter_spacing,
            font_registry,
        );
        period += gap;
        if !separator.is_empty() {
            period += sep_w + gap;
        }
    }
    period.max(0.0)
}

/// Belt offset in px for `direction` at `element_time` (mirrors the TS
/// `translateX` computation: distance mod one copy).
pub fn ticker_offset(element_time: f64, speed: f32, period: f32, direction: &str) -> f32 {
    if !period.is_finite() || period <= 0.0 || !speed.is_finite() || speed < 0.0 {
        return 0.0;
    }
    let distance = ((element_time.max(0.0) as f32 * speed) % period + period) % period;
    if direction == "right" {
        distance - period
    } else {
        -distance
    }
}

/// Renders a `<ticker>` node into `rect` (local node space).
pub fn render_ticker_node(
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
    let items = ticker_items(attrs);
    if items.is_empty() {
        return;
    }

    let speed = attr_f64(attrs, "speed").map(|v| v as f32).unwrap_or(80.0).max(0.0);
    let gap = attr_f64(attrs, "gap").map(|v| v as f32).unwrap_or(48.0).max(0.0);
    let separator = attr_str(attrs, "separator").unwrap_or("•");
    let direction = attr_str(attrs, "direction").unwrap_or("left");

    let font_size = style
        .and_then(|s| s.font_size.clone())
        .map(|s| match s {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => (h * p).max(8.0),
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(h).max(8.0),
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        })
        .unwrap_or(24.0);
    let font_weight = style
        .and_then(|s| s.font_weight)
        .map(|x| x.to_u16())
        .unwrap_or(400);
    let font_family = style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or("Google Sans");
    let base_color = style
        .and_then(|s| s.color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .or_else(|| attr_str(attrs, "color").and_then(parse_color_opt))
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
    let sep_color = Color4f::new(
        base_color.r,
        base_color.g,
        base_color.b,
        base_color.a * 0.55,
    );
    let letter_spacing = style.and_then(|s| s.letter_spacing_px());

    let period = ticker_period(
        &items,
        separator,
        gap,
        font_family,
        font_size,
        font_weight,
        letter_spacing,
        font_registry,
    );
    if !period.is_finite() || period <= 0.0 {
        return;
    }

    let element_time = active_state.local_time.max(0.0);
    let start_x = ticker_offset(element_time, speed, period, direction);
    // Single-line vertical centering (matches `align-items: center`).
    let text_y = ((h - font_size * 1.2) / 2.0).max(0.0);

    canvas.save();
    canvas.clip_rect(Rect::from_wh(w, h), skia_safe::ClipOp::Intersect, true);

    let sep_w = measure_text(
        separator,
        font_family,
        font_size,
        font_weight,
        letter_spacing,
        font_registry,
    );

    let mut copy_x = start_x;
    // Guard against pathological zero-period loops; one extra copy covers
    // rounding at the right edge.
    let mut copies = 0;
    while copy_x < w && copies < 64 {
        let mut x = copy_x;
        for (i, item) in items.iter().enumerate() {
            let item_w = measure_text(
                item,
                font_family,
                font_size,
                font_weight,
                letter_spacing,
                font_registry,
            );
            // Skip fully off-screen spans but still advance.
            if x + item_w > 0.0 && x < w {
                let params = TextRenderParams {
                    text: item,
                    font_family,
                    font_size,
                    font_weight,
                    color: base_color,
                    text_align: skia_safe::textlayout::TextAlign::Left,
                    letter_spacing,
                    ..Default::default()
                };
                render_cached_paragraph_or_create(
                    canvas,
                    Point::new(x, text_y),
                    &format!("ticker_item_{i}"),
                    &params,
                    font_registry,
                    item_w + 20.0,
                    paragraph_cache,
                );
            }
            x += item_w + gap;
            if !separator.is_empty() {
                if x + sep_w > 0.0 && x < w {
                    let sep_params = TextRenderParams {
                        text: separator,
                        font_family,
                        font_size,
                        font_weight,
                        color: sep_color,
                        text_align: skia_safe::textlayout::TextAlign::Left,
                        letter_spacing,
                        ..Default::default()
                    };
                    render_cached_paragraph_or_create(
                        canvas,
                        Point::new(x, text_y),
                        "ticker_sep",
                        &sep_params,
                        font_registry,
                        sep_w + 20.0,
                        paragraph_cache,
                    );
                }
                x += sep_w + gap;
            }
        }
        copy_x += period;
        copies += 1;
        // Static layouts (speed 0) need exactly the copies that cover `w`;
        // the loop condition already handles that.
    }

    canvas.restore();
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
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "ticker"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "ticker".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    fn render_pixels(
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
        render_ticker_node(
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

    fn demo_attrs() -> HashMap<String, serde_json::Value> {
        attrs(&[
            ("items", serde_json::json!(["BREAKING", "LIVE", "UPDATE"])),
            ("speed", serde_json::json!(80.0)),
            ("direction", serde_json::json!("left")),
            ("gap", serde_json::json!(48.0)),
            ("separator", serde_json::json!("•")),
        ])
    }

    #[test]
    fn test_period_positive_and_offset_wraps() {
        let fonts = FontRegistry::new();
        let items = vec!["A".to_string(), "B".to_string(), "C".to_string()];
        let period = ticker_period(&items, "•", 48.0, "Google Sans", 24.0, 400, None, &fonts);
        assert!(period > 100.0, "period must span items+gaps, got {period}");
        // Offset wraps at the period and starts at zero.
        assert_eq!(ticker_offset(0.0, 80.0, period, "left"), 0.0);
        let one_period_t = period as f64 / 80.0;
        assert!((ticker_offset(one_period_t, 80.0, period, "left") - 0.0).abs() < 0.5);
        // Right direction mirrors left.
        assert!((ticker_offset(0.0, 80.0, period, "right") + period).abs() < 1e-3);
    }

    #[test]
    fn test_belt_scrolls_and_is_deterministic() {
        let a = demo_attrs();
        let t0 = render_pixels(480, 64, &a, 0.0);
        let t1 = render_pixels(480, 64, &a, 1.0);
        assert!(t0.iter().any(|&v| v > 0), "ticker must draw text");
        assert_ne!(t0, t1, "belt must scroll with time");
        let t1b = render_pixels(480, 64, &a, 1.0);
        assert_eq!(t1, t1b);
    }

    #[test]
    fn test_right_direction_and_empty_separator() {
        let mut a = demo_attrs();
        a.insert("direction".to_string(), serde_json::json!("right"));
        let px = render_pixels(480, 64, &a, 0.5);
        assert!(px.iter().any(|&v| v > 0));

        let mut b = demo_attrs();
        b.insert("separator".to_string(), serde_json::json!(""));
        let px2 = render_pixels(480, 64, &b, 0.5);
        assert!(px2.iter().any(|&v| v > 0));
    }

    #[test]
    fn test_empty_items_is_noop() {
        let a = attrs(&[("items", serde_json::json!([]))]);
        let px = render_pixels(200, 64, &a, 1.0);
        assert!(px.iter().all(|&v| v == 0));
        let b = HashMap::new();
        let px2 = render_pixels(200, 64, &b, 1.0);
        assert!(px2.iter().all(|&v| v == 0));
    }
}
