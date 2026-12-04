//! `<progress>` node — linear / circular / radial / segmented progress bars.
//!
//! Port of `packages/core/src/nodes/progress.ts`. Evaluation
//! (`evaluate_progress_ratio`) is byte-parity with the TS helper: same
//! defaults (`from 0`, `to 100`, `min 0`, `max 100`, easing `easeInOut`),
//! same delay/fillDuration windowing, same clamping. Rendering uses Skia
//! primitives (rounded rects, stroked arcs, per-segment rects) with optional
//! horizontal gradient fills and percentage labels.

use std::collections::HashMap;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use skia_safe::{
    gradient::{Colors, Gradient, Interpolation},
    Canvas, Color4f, Paint, PaintStyle, PathBuilder, Point, RRect, Rect,
};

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

fn attr_bool(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<bool> {
    attrs.get(key).and_then(|v| v.as_bool())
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

// ---------------------------------------------------------------------------
// JS-parity easing (mirrors packages/core/src/animation/easing.ts)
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

fn parse_cubic_bezier(name: &str) -> Option<[f32; 4]> {
    let s = name.trim();
    if !s.to_lowercase().starts_with("cubic-bezier(") || !s.ends_with(')') {
        return None;
    }
    let inner = &s[13..s.len() - 1];
    let parts: Vec<&str> = inner.split(',').collect();
    if parts.len() != 4 {
        return None;
    }
    let mut out = [0.0f32; 4];
    for (i, p) in parts.iter().enumerate() {
        out[i] = p.trim().parse::<f32>().ok()?;
    }
    if out[0] < 0.0 || out[0] > 1.0 || out[2] < 0.0 || out[2] > 1.0 {
        return None;
    }
    Some(out)
}

fn parse_steps(name: &str) -> Option<(usize, bool)> {
    let s = name.trim();
    if !s.to_lowercase().starts_with("steps(") || !s.ends_with(')') {
        return None;
    }
    let inner = &s[6..s.len() - 1];
    let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
    let n: usize = parts.first()?.parse().ok()?;
    if n < 1 {
        return None;
    }
    let is_start = parts
        .get(1)
        .map(|p| p.eq_ignore_ascii_case("start") || p.eq_ignore_ascii_case("jump-start"))
        .unwrap_or(false);
    Some((n, is_start))
}

/// JS `getEasing` equivalent. Unknown names fall back to `easeInOut`,
/// exactly like the TS node.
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
            if let Some([x1, y1, x2, y2]) = parse_cubic_bezier(other) {
                solve_cubic_bezier(x1, y1, x2, y2, t)
            } else if let Some((n, is_start)) = parse_steps(other) {
                if t <= 0.0 {
                    0.0
                } else if t >= 1.0 {
                    1.0
                } else if is_start {
                    ((t * n as f32).floor() + 1.0) / n as f32
                } else {
                    (t * n as f32).floor() / n as f32
                }
            } else {
                // Fallback: easeInOut
                if t < 0.5 {
                    2.0 * t * t
                } else {
                    -1.0 + (4.0 - 2.0 * t) * t
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Evaluation (parity with evaluateProgressRatio)
// ---------------------------------------------------------------------------

/// 0..1 fill ratio at `local_time` seconds into the node. `node_duration`
/// is the resolved node lifespan (resolvedEnd - resolvedStart).
pub fn evaluate_progress_ratio(
    local_time: f64,
    attrs: &HashMap<String, serde_json::Value>,
    node_duration: f64,
) -> f32 {
    let min = attr_f64(attrs, "min").unwrap_or(0.0);
    let max = attr_f64(attrs, "max").unwrap_or(100.0);
    let span = (max - min).max(0.0001);

    // Explicit static value wins over animation.
    if let Some(v) = attr_f64(attrs, "value") {
        return ((v - min) / span).clamp(0.0, 1.0) as f32;
    }

    let from = attr_f64(attrs, "from").unwrap_or(0.0);
    let to = attr_f64(attrs, "to").unwrap_or(100.0);
    let delay = parse_time_secs_attr(attrs, "delay").unwrap_or(0.0);
    let anim_duration = parse_time_secs_attr(attrs, "fillDuration")
        .unwrap_or_else(|| (node_duration - delay).max(0.01));

    if local_time <= delay {
        return ((from - min) / span).clamp(0.0, 1.0) as f32;
    }
    if local_time >= delay + anim_duration {
        return ((to - min) / span).clamp(0.0, 1.0) as f32;
    }

    let raw_t = ((local_time - delay) / anim_duration).clamp(0.0, 1.0) as f32;
    let easing = attr_str(attrs, "easing").unwrap_or("easeInOut");
    let eased = js_ease(easing, raw_t);
    let current = from + (to - from) * eased as f64;
    ((current - min) / span).clamp(0.0, 1.0) as f32
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

fn parse_color_or(s: &str, fallback: Color4f) -> Color4f {
    parse_color_opt(s).unwrap_or(fallback)
}

fn gradient_colors(attrs: &HashMap<String, serde_json::Value>) -> Option<Vec<Color4f>> {
    let arr = attrs.get("gradient")?.as_array()?;
    if arr.len() < 2 {
        return None;
    }
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        let s = v.as_str()?;
        out.push(parse_color_opt(s)?);
    }
    Some(out)
}

fn horizontal_gradient_shader(colors: &[Color4f], x0: f32, x1: f32, y: f32) -> Option<skia_safe::Shader> {
    if colors.len() < 2 {
        return None;
    }
    let colors_spec = Colors::new_evenly_spaced(
        colors,
        skia_safe::TileMode::Clamp,
        Some(skia_safe::ColorSpace::new_srgb()),
    );
    let grad = Gradient::new(colors_spec, Interpolation::from_flags(1));
    skia_safe::gradient::shaders::linear_gradient(
        (Point::new(x0, y), Point::new(x1, y)),
        &grad,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn draw_percent_text(
    canvas: &Canvas,
    origin: Point,
    text: &str,
    color: Color4f,
    font_size: f32,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    cache_key: &str,
    layout_width: f32,
) {
    let params = TextRenderParams {
        text,
        font_family: "Google Sans",
        font_size,
        font_weight: 700,
        color,
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    render_cached_paragraph_or_create(
        canvas,
        origin,
        cache_key,
        &params,
        font_registry,
        layout_width,
        paragraph_cache,
    );
}

/// Renders a `<progress>` node into `rect` (local node space).
#[allow(clippy::too_many_arguments)]
pub fn render_progress_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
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
    let ratio = evaluate_progress_ratio(active_state.local_time, attrs, node_duration);

    let mode = attr_str(attrs, "mode").unwrap_or("linear");
    let color = parse_color_or(
        attr_str(attrs, "color").unwrap_or("#38bdf8"),
        Color4f::new(0.22, 0.74, 0.97, 1.0),
    );
    let track_color = attr_str(attrs, "trackColor")
        .and_then(parse_color_opt)
        .unwrap_or(Color4f::new(1.0, 1.0, 1.0, 0.12));
    let thickness = attr_f64(attrs, "thickness").map(|v| v as f32).unwrap_or_else(|| {
        if mode == "linear" {
            h
        } else {
            8.0
        }
    }).max(1.0);
    let radius = attr_f64(attrs, "radius").map(|v| v as f32).unwrap_or(4.0).max(0.0);
    let show_value = attr_bool(attrs, "showValue").unwrap_or(false);
    let grad_colors = gradient_colors(attrs);

    match mode {
        "circular" | "radial" => {
            let size = w.min(h);
            if size <= 0.0 {
                return;
            }
            let cx = size / 2.0;
            let cy = size / 2.0;
            let r = (size / 2.0 - thickness / 2.0).max(2.0);
            let oval = Rect::from_xywh(cx - r, cy - r, r * 2.0, r * 2.0);

            // Track ring.
            let mut track_paint = Paint::default();
            track_paint.set_style(PaintStyle::Stroke);
            track_paint.set_stroke_width(thickness);
            track_paint.set_color4f(track_color, None);
            track_paint.set_anti_alias(true);
            canvas.draw_circle(Point::new(cx, cy), r, &track_paint);

            // Progress arc.
            if ratio > 0.001 {
                let start_angle = attr_f64(attrs, "startAngle").map(|v| v as f32).unwrap_or(-90.0);
                let clockwise = attr_bool(attrs, "clockwise").unwrap_or(true);
                let mut sweep = ratio * 360.0;
                if !clockwise {
                    sweep = -sweep;
                }
                // A full 360 sweep leaves a seam in some backends; draw a
                // complete ring instead.
                if ratio >= 0.999 {
                    let mut full = Paint::default();
                    full.set_style(PaintStyle::Stroke);
                    full.set_stroke_width(thickness);
                    full.set_stroke_cap(skia_safe::paint::Cap::Round);
                    full.set_anti_alias(true);
                    if let Some(ref colors) = grad_colors {
                        if let Some(shader) =
                            horizontal_gradient_shader(colors, cx - r, cx + r, cy)
                        {
                            full.set_shader(shader);
                        } else {
                            full.set_color4f(color, None);
                        }
                    } else {
                        full.set_color4f(color, None);
                    }
                    canvas.draw_circle(Point::new(cx, cy), r, &full);
                } else {
                    let mut builder = PathBuilder::new();
                    builder.add_arc(oval, start_angle, sweep);
                    let path = builder.detach();
                    let mut paint = Paint::default();
                    paint.set_style(PaintStyle::Stroke);
                    paint.set_stroke_width(thickness);
                    paint.set_stroke_cap(skia_safe::paint::Cap::Round);
                    paint.set_anti_alias(true);
                    if let Some(ref colors) = grad_colors {
                        if let Some(shader) =
                            horizontal_gradient_shader(colors, cx - r, cx + r, cy)
                        {
                            paint.set_shader(shader);
                        } else {
                            paint.set_color4f(color, None);
                        }
                    } else {
                        paint.set_color4f(color, None);
                    }
                    canvas.draw_path(&path, &paint);
                }
            }

            if show_value {
                let label = format!("{}%", (ratio * 100.0).round() as i64);
                let font_size = (size * 0.22).clamp(10.0, 64.0);
                // Center via a full-width paragraph; origin covers the ring box.
                let params = TextRenderParams {
                    text: &label,
                    font_family: "Google Sans",
                    font_size,
                    font_weight: 700,
                    color,
                    text_align: skia_safe::textlayout::TextAlign::Center,
                    ..Default::default()
                };
                render_cached_paragraph_or_create(
                    canvas,
                    Point::new(0.0, cy - font_size * 0.6),
                    "progress_value_center",
                    &params,
                    font_registry,
                    size.max(1.0),
                    paragraph_cache,
                );
            }
        }
        "segmented" => {
            let count = attr_f64(attrs, "segments").map(|v| v as i64).unwrap_or(5).clamp(2, 100) as usize;
            let gap = attr_f64(attrs, "gap").map(|v| v as f32).unwrap_or(4.0).max(0.0);
            let total_gaps = (count.saturating_sub(1)) as f32 * gap;
            let seg_w = ((w - total_gaps) / count as f32).max(2.0);
            let bar_h = thickness.min(h);
            let bar_y = (h - bar_h) / 2.0;

            let fill_shader = grad_colors.as_ref().and_then(|colors| {
                horizontal_gradient_shader(colors, 0.0, w, bar_y + bar_h / 2.0)
            });

            for i in 0..count {
                let x = i as f32 * (seg_w + gap);
                let is_filled = ratio * count as f32 > i as f32;
                let seg_rect = Rect::from_xywh(x, bar_y, seg_w, bar_h);
                let rrect = RRect::new_rect_xy(seg_rect, radius.min(seg_w / 2.0), radius.min(bar_h / 2.0));
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Fill);
                paint.set_anti_alias(true);
                if is_filled {
                    if let Some(ref shader) = fill_shader {
                        paint.set_shader(shader.clone());
                    } else {
                        paint.set_color4f(color, None);
                    }
                } else {
                    paint.set_color4f(track_color, None);
                }
                canvas.draw_rrect(rrect, &paint);
            }

            if show_value {
                let label = format!("{}%", (ratio * 100.0).round() as i64);
                draw_percent_text(
                    canvas,
                    Point::new(w + 12.0, bar_y + bar_h / 2.0 - 9.0),
                    &label,
                    color,
                    14.0,
                    font_registry,
                    paragraph_cache,
                    "progress_value_seg",
                    120.0,
                );
            }
        }
        _ => {
            // linear (default)
            let bar_h = thickness.min(h);
            let bar_y = (h - bar_h) / 2.0;

            let mut track_paint = Paint::default();
            track_paint.set_style(PaintStyle::Fill);
            track_paint.set_color4f(track_color, None);
            track_paint.set_anti_alias(true);
            let track_rrect = RRect::new_rect_xy(
                Rect::from_xywh(0.0, bar_y, w, bar_h),
                radius.min(bar_h / 2.0),
                radius.min(bar_h / 2.0),
            );
            canvas.draw_rrect(track_rrect, &track_paint);

            let fill_w = (w * ratio).clamp(0.0, w);
            if fill_w > 0.5 {
                let mut fill_paint = Paint::default();
                fill_paint.set_style(PaintStyle::Fill);
                fill_paint.set_anti_alias(true);
                if let Some(ref colors) = grad_colors {
                    if let Some(shader) =
                        horizontal_gradient_shader(colors, 0.0, w, bar_y + bar_h / 2.0)
                    {
                        fill_paint.set_shader(shader);
                    } else {
                        fill_paint.set_color4f(color, None);
                    }
                } else {
                    fill_paint.set_color4f(color, None);
                }
                let fill_rrect = RRect::new_rect_xy(
                    Rect::from_xywh(0.0, bar_y, fill_w, bar_h),
                    radius.min(bar_h / 2.0),
                    radius.min(bar_h / 2.0),
                );
                canvas.draw_rrect(fill_rrect, &fill_paint);
            }

            if show_value {
                let label = format!("{}%", (ratio * 100.0).round() as i64);
                draw_percent_text(
                    canvas,
                    Point::new(w + 12.0, bar_y + bar_h / 2.0 - 9.0),
                    &label,
                    color,
                    14.0,
                    font_registry,
                    paragraph_cache,
                    "progress_value_lin",
                    120.0,
                );
            }
        }
    }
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

    fn active<'a>(
        local_time: f64,
        resolved: &'a j2v_timeline::types::ResolvedNode,
    ) -> ActiveNodeState<'a> {
        ActiveNodeState {
            node: resolved,
            local_time,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        }
    }

    fn resolved_node() -> j2v_timeline::types::ResolvedNode {
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "progress"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "progress".to_string(),
            resolved_start: 0.0,
            resolved_end: 2.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    fn render_pixels(
        w: i32,
        h: i32,
        rect: Rect,
        attrs_map: &HashMap<String, serde_json::Value>,
        local_time: f64,
    ) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let fonts = FontRegistry::new();
        let resolved = resolved_node();
        let st = active(local_time, &resolved);
        render_progress_node(canvas, rect, attrs_map, None, &st, &fonts, None);
        read_rgba(&mut surface)
    }

    #[test]
    fn test_ratio_linear_from_to() {
        let a = attrs(&[
            ("from", serde_json::json!(0.0)),
            ("to", serde_json::json!(100.0)),
            ("fillDuration", serde_json::json!("2s")),
            ("easing", serde_json::json!("linear")),
        ]);
        assert_eq!(evaluate_progress_ratio(0.0, &a, 2.0), 0.0);
        assert!((evaluate_progress_ratio(1.0, &a, 2.0) - 0.5).abs() < 1e-6);
        assert_eq!(evaluate_progress_ratio(2.0, &a, 2.0), 1.0);
        assert_eq!(evaluate_progress_ratio(3.0, &a, 2.0), 1.0);
    }

    #[test]
    fn test_ratio_static_value_and_min_max() {
        let a = attrs(&[
            ("value", serde_json::json!(25.0)),
            ("min", serde_json::json!(0.0)),
            ("max", serde_json::json!(200.0)),
        ]);
        assert!((evaluate_progress_ratio(0.0, &a, 3.0) - 0.125).abs() < 1e-6);
        // Clamping above max.
        let b = attrs(&[("value", serde_json::json!(999.0))]);
        assert_eq!(evaluate_progress_ratio(0.0, &b, 3.0), 1.0);
    }

    #[test]
    fn test_ratio_delay_window() {
        let a = attrs(&[
            ("from", serde_json::json!(0.0)),
            ("to", serde_json::json!(100.0)),
            ("delay", serde_json::json!("1s")),
            ("fillDuration", serde_json::json!("1s")),
            ("easing", serde_json::json!("linear")),
        ]);
        assert_eq!(evaluate_progress_ratio(0.5, &a, 3.0), 0.0);
        assert!((evaluate_progress_ratio(1.5, &a, 3.0) - 0.5).abs() < 1e-6);
        assert_eq!(evaluate_progress_ratio(2.0, &a, 3.0), 1.0);
    }

    #[test]
    fn test_all_modes_draw_and_differ_over_time() {
        for mode in ["linear", "circular", "radial", "segmented"] {
            let a = attrs(&[
                ("mode", serde_json::json!(mode)),
                ("from", serde_json::json!(0.0)),
                ("to", serde_json::json!(100.0)),
                ("fillDuration", serde_json::json!("2s")),
                ("easing", serde_json::json!("linear")),
                ("color", serde_json::json!("#38bdf8")),
            ]);
            let rect = Rect::from_xywh(10.0, 10.0, 200.0, 60.0);
            let early = render_pixels(240, 100, rect, &a, 0.1);
            let late = render_pixels(240, 100, rect, &a, 1.9);
            assert_ne!(early, late, "mode {mode} must animate");
            assert!(
                late.iter().any(|&v| v > 0),
                "mode {mode} must draw something"
            );
            // Determinism.
            let again = render_pixels(240, 100, rect, &a, 1.9);
            assert_eq!(late, again, "mode {mode} must be deterministic");
        }
    }

    #[test]
    fn test_gradient_and_show_value_render() {
        let a = attrs(&[
            ("mode", serde_json::json!("linear")),
            ("from", serde_json::json!(0.0)),
            ("to", serde_json::json!(100.0)),
            ("fillDuration", serde_json::json!("2s")),
            ("gradient", serde_json::json!(["#38bdf8", "#6366f1"])),
            ("showValue", serde_json::json!(true)),
        ]);
        let px = render_pixels(320, 80, Rect::from_xywh(10.0, 20.0, 200.0, 20.0), &a, 1.0);
        assert!(px.iter().any(|&v| v > 0));
    }

    #[test]
    fn test_segmented_count_and_static_value() {
        let a = attrs(&[
            ("mode", serde_json::json!("segmented")),
            ("segments", serde_json::json!(5)),
            ("value", serde_json::json!(60.0)),
        ]);
        let px = render_pixels(260, 80, Rect::from_xywh(10.0, 20.0, 200.0, 20.0), &a, 0.0);
        assert!(px.iter().any(|&v| v > 0));
        // Empty rect is a no-op (no panic).
        let empty = render_pixels(64, 64, Rect::from_xywh(0.0, 0.0, 0.0, 10.0), &a, 0.0);
        assert!(empty.iter().all(|&v| v == 0));
    }
}
