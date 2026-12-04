//! `<cursor>` node — animated pointer with waypoints, click ripples, badges.
//!
//! Port of `packages/core/src/nodes/cursor.ts`. [`evaluate_cursor`] is a
//! faithful port of the TS `evaluateCursor`: same waypoint resolution and
//! sorting, same hold/dwell intervals, same quadratic-bezier `curve` arcs,
//! same click/doubleClick/mouseDown/mouseUp scales, same ripple expansion,
//! same output rounding.
//!
//! Pointer art comes from the Bibata cursor set (vendored under
//! `assets/cursors/`, same shapes the user supplied in `/tmp/Bibata/`).
//! At render time the SVG's body fill (`#000`) is replaced with the
//! `color` attr and its outline (`#fff` fills/strokes) with the `border`
//! attr, so icons follow whatever colors are set in styles/attrs —
//! exactly like the TS node interpolates its inline SVG colors.
//! Multi-color loader segments (`left_ptr_watch`, `wait`) keep their
//! brand colors; only the black/white shells are recolored.

use std::collections::HashMap;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use kurbo::Rect as KurboRect;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect};

use crate::fonts::FontRegistry;
use crate::svg::SvgCache;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, TextRenderParams};

// ---------------------------------------------------------------------------
// Embedded Bibata pointer art
// ---------------------------------------------------------------------------

const SVG_DEFAULT: &str = include_str!("../assets/cursors/left_ptr.svg");
const SVG_POINTER: &str = include_str!("../assets/cursors/hand-point-finger.svg");
const SVG_TEXT: &str = include_str!("../assets/cursors/text.svg");
const SVG_GRAB: &str = include_str!("../assets/cursors/hand.svg");
const SVG_GRABBING: &str = include_str!("../assets/cursors/grabbing.svg");
const SVG_MOVE: &str = include_str!("../assets/cursors/move.svg");
const SVG_PENCIL: &str = include_str!("../assets/cursors/pencil.svg");
const SVG_QUESTION: &str = include_str!("../assets/cursors/question_arrow.svg");
const SVG_WAIT: &str = include_str!("../assets/cursors/wait-01.svg");
const SVG_WATCH: &str = include_str!("../assets/cursors/left_ptr_watch-01.svg");

/// Hotspot (click point) of each cursor glyph in 256-unit viewBox coords.
///
/// The icon is drawn so this point lands exactly on the waypoint `(x, y)`.
/// Sharing one anchor also centers the click ripple on the visual tip and
/// keeps all glyphs mutually aligned (tips coincide when waypoints match).
///
/// Tip vertices were extracted from the Bibata path endpoints (sharp
/// corners for arrows/pencil, fingertip apex for the hand, ink centers
/// for tip-less glyphs). Note `question_arrow.svg` ships only the "?"
/// glyph (no arrow), so — like the spinner and I-beam — it anchors at
/// its ink center.
pub fn cursor_hotspot(cursor_type: &str) -> (f32, f32) {
    match cursor_type {
        "default" => (60.0, 23.0),
        "pointer" => (114.0, 30.0),
        "text" => (128.0, 128.0),
        "grab" => (127.0, 128.0),
        "grabbing" => (128.0, 128.0),
        "move" => (127.0, 128.0),
        "pencil" => (43.0, 216.0),
        "question" => (115.0, 127.0),
        "wait" => (128.0, 128.0),
        "watch" => (82.0, 28.0),
        _ => (60.0, 23.0),
    }
}

/// Maps a cursor `type` to its Bibata source art. The six JS types map to
/// the closest Bibata glyph; `move`/`pencil`/`question`/`wait`/`watch`
/// are extra types supported by the Rust renderer only.
pub fn cursor_svg_source(cursor_type: &str) -> Option<&'static str> {
    match cursor_type {
        "default" => Some(SVG_DEFAULT),
        "pointer" => Some(SVG_POINTER),
        "text" => Some(SVG_TEXT),
        "grab" => Some(SVG_GRAB),
        "grabbing" => Some(SVG_GRABBING),
        "move" => Some(SVG_MOVE),
        "pencil" => Some(SVG_PENCIL),
        "question" => Some(SVG_QUESTION),
        "wait" => Some(SVG_WAIT),
        "watch" => Some(SVG_WATCH),
        "none" => None,
        _ => Some(SVG_DEFAULT),
    }
}

/// Normalizes a user-supplied color to a canonical CSS string for SVG
/// injection (`#rrggbb` opaque, `rgba(...)` otherwise). Falls back to
/// `fallback` when unparseable.
fn normalize_css_color(input: &str, fallback: &str) -> String {
    let parsed = J2vColor::from_hex(input).or_else(|| J2vColor::from_rgb_str(input));
    match parsed {
        Some(c) => {
            let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
            if c.a >= 0.999 {
                format!("#{:02x}{:02x}{:02x}", r, g, b)
            } else {
                format!("rgba({},{},{},{})", r, g, b, c.a)
            }
        }
        None => fallback.to_string(),
    }
}

/// Recolors Bibata shell colors to follow the styled colors: black body
/// fills take `color`, white outlines take `border`. Accent segments
/// (loader blades etc.) are left untouched.
///
/// Implemented with placeholder tokens so a styled color that itself looks
/// like a shell color (e.g. `color = #ffffff`) can never collide with a
/// later replacement pass.
pub fn recolor_cursor_svg(svg: &str, color: &str, border: &str) -> String {
    const BODY: &str = "\u{E000}CURSOR_BODY\u{E001}";
    const EDGE: &str = "\u{E000}CURSOR_EDGE\u{E001}";
    let mut out = svg.to_string();
    // Longest match first: `#000000` before `#000`, etc.
    for from in ["=\"#000000\"", "=\"#000\""] {
        out = out.replace(from, &format!("=\"{BODY}\""));
    }
    for from in ["=\"#ffffff\"", "=\"#FFFFFF\"", "=\"#fff\"", "=\"#FFF\""] {
        out = out.replace(from, &format!("=\"{EDGE}\""));
    }
    out = out.replace(BODY, color);
    out = out.replace(EDGE, border);
    out
}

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

fn parse_time_secs_value(v: &serde_json::Value) -> f64 {
    if let Some(n) = v.as_f64() {
        n
    } else if let Some(s) = v.as_str() {
        j2v_animation::interpolate::parse_time_secs(s, 30.0) as f64
    } else {
        0.0
    }
}

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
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
            // Cursor fallback: easeInOut (TS getEasing default).
            if t < 0.5 {
                2.0 * t * t
            } else {
                -1.0 + (4.0 - 2.0 * t) * t
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Waypoint evaluation (parity with evaluateCursor)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct ResolvedWaypoint {
    time: f64,
    x: Option<f64>,
    y: Option<f64>,
    cursor_type: Option<String>,
    curve: Option<f64>,
    easing: Option<String>,
    hold: Option<f64>,
    action: Option<String>,
    click_duration: f64,
    ripple_color: Option<String>,
}

#[derive(Debug, Clone)]
struct SpatialWaypoint {
    arrive_time: f64,
    depart_time: f64,
    x: f64,
    y: f64,
    curve: f64,
    easing: Option<String>,
}

/// Evaluated cursor state at `local_time` (mirrors TS `EvaluatedCursor`).
#[derive(Debug, Clone)]
pub struct EvaluatedCursor {
    pub x: f64,
    pub y: f64,
    pub cursor_type: String,
    pub click_scale: f64,
    pub ripple_scale: f64,
    pub ripple_opacity: f64,
    pub ripple_color: String,
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn resolve_target_anchor(rect: &KurboRect, anchor: &str) -> (f32, f32) {
    let x0 = rect.x0 as f32;
    let y0 = rect.y0 as f32;
    let x1 = rect.x1 as f32;
    let y1 = rect.y1 as f32;
    let w = rect.width() as f32;
    let h = rect.height() as f32;
    match anchor.to_ascii_lowercase().as_str() {
        "top-left" | "topleft" => (x0, y0),
        "top" => (x0 + w * 0.5, y0),
        "top-right" | "topright" => (x1, y0),
        "left" => (x0, y0 + h * 0.5),
        "center" => (x0 + w * 0.5, y0 + h * 0.5),
        "right" => (x1, y0 + h * 0.5),
        "bottom-left" | "bottomleft" => (x0, y1),
        "bottom" => (x0 + w * 0.5, y1),
        "bottom-right" | "bottomright" => (x1, y1),
        _ => (x0 + w * 0.5, y0 + h * 0.5),
    }
}

fn parse_coord_value(v: Option<&serde_json::Value>, base: f32) -> Option<f64> {
    if let Some(v) = v {
        if let Some(n) = v.as_f64() {
            return Some(n);
        } else if let Some(s) = v.as_str() {
            let trimmed = s.trim();
            if let Some(p) = trimmed.strip_suffix('%') {
                if let Ok(pct) = p.trim().parse::<f64>() {
                    return Some((base as f64) * (pct / 100.0));
                }
            }
            return trimmed.parse::<f64>().ok();
        }
    }
    None
}

fn attr_offset_from_value(wp: &serde_json::Value) -> Option<(f32, f32)> {
    if let Some(arr) = wp.get("offset").and_then(|v| v.as_array()) {
        if arr.len() >= 2 {
            let dx = arr[0].as_f64().unwrap_or(0.0) as f32;
            let dy = arr[1].as_f64().unwrap_or(0.0) as f32;
            return Some((dx, dy));
        }
    }
    let dx = wp.get("offsetX").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    let dy = wp.get("offsetY").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
    if dx != 0.0 || dy != 0.0 {
        Some((dx, dy))
    } else {
        None
    }
}

fn resolve_waypoint_coords(
    wp: &serde_json::Value,
    node_bounds: Option<&HashMap<String, KurboRect>>,
) -> (Option<f64>, Option<f64>) {
    if let Some(target_val) = wp.get("target").and_then(|v| v.as_str()) {
        let target_id = target_val.trim_start_matches('#').trim();
        if let Some(target_rect) = node_bounds.and_then(|m| m.get(target_id)) {
            let anchor = wp.get("anchor").and_then(|v| v.as_str()).unwrap_or("center");
            let (ax, ay) = resolve_target_anchor(target_rect, anchor);
            let (dx, dy) = attr_offset_from_value(wp).unwrap_or((0.0, 0.0));
            return (Some((ax + dx) as f64), Some((ay + dy) as f64));
        }
    }
    let x = parse_coord_value(wp.get("x"), 1920.0);
    let y = parse_coord_value(wp.get("y"), 1080.0);
    (x, y)
}

pub fn evaluate_cursor(
    waypoints: &[serde_json::Value],
    local_time: f64,
    default_type: &str,
    default_ripple_color: &str,
) -> EvaluatedCursor {
    evaluate_cursor_with_bounds(waypoints, local_time, default_type, default_ripple_color, None, None, 0.0)
}

pub fn evaluate_cursor_with_bounds(
    waypoints: &[serde_json::Value],
    local_time: f64,
    default_type: &str,
    default_ripple_color: &str,
    node_bounds: Option<&HashMap<String, KurboRect>>,
    resolved_attr_times: Option<&HashMap<String, f64>>,
    node_start: f64,
) -> EvaluatedCursor {
    if waypoints.is_empty() {
        return EvaluatedCursor {
            x: 0.0,
            y: 0.0,
            cursor_type: default_type.to_string(),
            click_scale: 1.0,
            ripple_scale: 0.0,
            ripple_opacity: 0.0,
            ripple_color: default_ripple_color.to_string(),
        };
    }

    // 1. Resolve and sort by time.
    // When the timeline has pre-resolved nested `waypoints.{i}.time` values
    // (scene-relative seconds), prefer them and rebase to node-local by
    // subtracting `node_start`. Absolute `"1.5s"` entries were stored as
    // `node_start + 1.5`, so this subtraction restores node-local timing and
    // keeps `@word:` anchors consistent. Falls back to legacy parsing when
    // no pre-resolved map is available (preserves all existing unit tests).
    let mut resolved: Vec<ResolvedWaypoint> = waypoints
        .iter()
        .enumerate()
        .map(|(i, wp)| {
            let time = if let Some(map) = resolved_attr_times {
                if let Some(&scene_secs) = map.get(&format!("waypoints.{i}.time")) {
                    scene_secs - node_start
                } else {
                    wp.get("time").map(parse_time_secs_value).unwrap_or(0.0)
                }
            } else {
                wp.get("time").map(parse_time_secs_value).unwrap_or(0.0)
            };
            let hold = wp.get("hold").map(parse_time_secs_value);
            let click_duration = wp
                .get("clickDuration")
                .map(parse_time_secs_value)
                .unwrap_or(0.3);
            let (x, y) = resolve_waypoint_coords(wp, node_bounds);
            ResolvedWaypoint {
                time,
                x,
                y,
                cursor_type: wp
                    .get("type")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                curve: wp.get("curve").and_then(|v| v.as_f64()),
                easing: wp
                    .get("easing")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                hold,
                action: wp
                    .get("action")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
                click_duration,
                ripple_color: wp
                    .get("rippleColor")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string()),
            }
        })
        .collect();
    resolved.sort_by(|a, b| a.time.partial_cmp(&b.time).unwrap_or(std::cmp::Ordering::Equal));

    // 2. Spatial intervals with arrive/depart (hold/dwell).
    let mut spatial: Vec<SpatialWaypoint> = Vec::new();
    for wp in &resolved {
        if let (Some(x), Some(y)) = (wp.x, wp.y) {
            let hold_dur = wp.hold.unwrap_or_else(|| {
                if wp.action.as_deref() == Some("click")
                    || wp.action.as_deref() == Some("doubleClick")
                {
                    if wp.click_duration != 0.0 {
                        wp.click_duration
                    } else {
                        0.3
                    }
                } else {
                    0.0
                }
            });
            spatial.push(SpatialWaypoint {
                arrive_time: wp.time,
                depart_time: wp.time + hold_dur,
                x,
                y,
                curve: wp.curve.unwrap_or(0.0),
                easing: wp.easing.clone(),
            });
        } else if let Some(last) = spatial.last_mut() {
            let hold_dur = wp.hold.unwrap_or_else(|| {
                if wp.action.as_deref() == Some("click")
                    || wp.action.as_deref() == Some("doubleClick")
                {
                    if wp.click_duration != 0.0 {
                        wp.click_duration
                    } else {
                        0.3
                    }
                } else {
                    0.0
                }
            });
            if hold_dur > 0.0 {
                last.depart_time = last.depart_time.max(wp.time + hold_dur);
            }
        }
    }

    let (mut x, mut y) = (0.0, 0.0);
    if spatial.len() == 1 {
        x = spatial[0].x;
        y = spatial[0].y;
    } else if spatial.len() > 1 {
        if local_time <= spatial[0].arrive_time {
            x = spatial[0].x;
            y = spatial[0].y;
        } else if local_time >= spatial[spatial.len() - 1].depart_time {
            let last = &spatial[spatial.len() - 1];
            x = last.x;
            y = last.y;
        } else {
            for i in 0..spatial.len() {
                let p0 = spatial[i].clone();
                if local_time >= p0.arrive_time && local_time <= p0.depart_time {
                    x = p0.x;
                    y = p0.y;
                    break;
                }
                if i < spatial.len() - 1 {
                    let p1 = spatial[i + 1].clone();
                    if local_time > p0.depart_time && local_time < p1.arrive_time {
                        let seg = (p1.arrive_time - p0.depart_time).max(0.0001);
                        let raw = ((local_time - p0.depart_time) / seg).clamp(0.0, 1.0);
                        let eased =
                            js_ease(p1.easing.as_deref().unwrap_or("easeInOut"), raw as f32)
                                .clamp(0.0, 1.0) as f64;
                        if p1.curve != 0.0 {
                            let mx = (p0.x + p1.x) / 2.0;
                            let my = (p0.y + p1.y) / 2.0;
                            let dx = p1.x - p0.x;
                            let dy = p1.y - p0.y;
                            let cx = mx - dy * p1.curve;
                            let cy = my + dx * p1.curve;
                            let u = 1.0 - eased;
                            x = u * u * p0.x + 2.0 * u * eased * cx + eased * eased * p1.x;
                            y = u * u * p0.y + 2.0 * u * eased * cy + eased * eased * p1.y;
                        } else {
                            x = p0.x + (p1.x - p0.x) * eased;
                            y = p0.y + (p1.y - p0.y) * eased;
                        }
                        break;
                    }
                }
            }
        }
    }

    // 3. Active cursor type.
    let mut active_type = default_type.to_string();
    for wp in &resolved {
        if wp.time <= local_time {
            if let Some(ref t) = wp.cursor_type {
                active_type = t.clone();
            }
        }
    }

    // 4. Click / action state.
    let mut click_scale = 1.0;
    let mut ripple_scale = 0.0;
    let mut ripple_opacity = 0.0;
    let mut active_ripple = default_ripple_color.to_string();
    for wp in &resolved {
        let action = match wp.action.as_deref() {
            Some(a) => a,
            None => continue,
        };
        let start = wp.time;
        let dur = if wp.click_duration != 0.0 {
            wp.click_duration
        } else {
            0.3
        };
        if action == "click" && local_time >= start && local_time < start + dur {
            let progress = (local_time - start) / dur;
            if progress < 0.35 {
                click_scale = 1.0 - 0.18 * (progress / 0.35);
            } else {
                click_scale = 0.82 + 0.18 * ((progress - 0.35) / 0.65);
            }
            ripple_scale = 0.2 + progress * 2.3;
            ripple_opacity = (1.0 - progress).max(0.0);
            if let Some(ref rc) = wp.ripple_color {
                active_ripple = rc.clone();
            }
            break;
        }
        if action == "doubleClick" && local_time >= start && local_time < start + dur {
            let total = (local_time - start) / dur;
            let sub = (total * 2.0) % 1.0;
            if sub < 0.35 {
                click_scale = 1.0 - 0.18 * (sub / 0.35);
            } else {
                click_scale = 0.82 + 0.18 * ((sub - 0.35) / 0.65);
            }
            ripple_scale = 0.2 + sub * 2.3;
            ripple_opacity = (1.0 - sub).max(0.0);
            if let Some(ref rc) = wp.ripple_color {
                active_ripple = rc.clone();
            }
            break;
        }
        if action == "mouseDown" && local_time >= start {
            click_scale = 0.85;
        }
        if action == "mouseUp" && local_time >= start {
            click_scale = 1.0;
        }
    }

    EvaluatedCursor {
        x: round2(x),
        y: round2(y),
        cursor_type: active_type,
        click_scale: (click_scale * 1000.0).round() / 1000.0,
        ripple_scale: round2(ripple_scale),
        ripple_opacity: round2(ripple_opacity),
        ripple_color: active_ripple,
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// Renders a `<cursor>` node (local node space). `scene_origin` maps the
/// scene-px waypoint coordinates into local px (see callout docs).
#[allow(clippy::too_many_arguments)]
pub fn render_cursor_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    scene_origin: Option<(f32, f32)>,
    node_bounds: Option<&HashMap<String, KurboRect>>,
    font_registry: &FontRegistry,
    svg_cache: &SvgCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let color_raw = attr_str(attrs, "color").unwrap_or("#ffffff");
    let border_raw = attr_str(attrs, "border").unwrap_or("#000000");
    let size = attr_f64(attrs, "size").map(|v| v as f32).unwrap_or(28.0).max(1.0);
    let default_type = attr_str(attrs, "type").unwrap_or("default");
    let default_ripple = attr_str(attrs, "rippleColor").unwrap_or("rgba(56, 189, 248, 0.5)");

    let waypoints: Vec<serde_json::Value> = attrs
        .get("waypoints")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let effective_waypoints: Vec<serde_json::Value> = if waypoints.is_empty() {
        if attrs.get("target").is_some() || attrs.get("x").is_some() || attrs.get("y").is_some() {
            let mut wp = serde_json::Map::new();
            wp.insert("time".to_string(), serde_json::json!("0s"));
            if let Some(target) = attrs.get("target") {
                wp.insert("target".to_string(), target.clone());
            }
            if let Some(anchor) = attrs.get("anchor") {
                wp.insert("anchor".to_string(), anchor.clone());
            }
            if let Some(offset) = attrs.get("offset") {
                wp.insert("offset".to_string(), offset.clone());
            }
            if let Some(x) = attrs.get("x") {
                wp.insert("x".to_string(), x.clone());
            }
            if let Some(y) = attrs.get("y") {
                wp.insert("y".to_string(), y.clone());
            }
            vec![serde_json::Value::Object(wp)]
        } else {
            Vec::new()
        }
    } else {
        waypoints
    };
    let ev = evaluate_cursor_with_bounds(
        &effective_waypoints,
        active_state.local_time,
        default_type,
        default_ripple,
        node_bounds,
        Some(&active_state.node.resolved_attr_times),
        active_state.node.resolved_start,
    );

    let (ox, oy) = scene_origin.unwrap_or((0.0, 0.0));
    let cx = ev.x as f32 - ox;
    let cy = ev.y as f32 - oy;

    // 1. Click ripple: 44px circle centered on the cursor point.
    if ev.ripple_opacity > 0.001 {
        if let Some(mut rc) = parse_color_opt(&ev.ripple_color) {
            rc.a *= ev.ripple_opacity as f32;
            let mut p = Paint::default();
            p.set_style(PaintStyle::Fill);
            p.set_color4f(rc, None);
            p.set_anti_alias(true);
            canvas.draw_circle(
                Point::new(cx, cy),
                22.0 * ev.ripple_scale as f32,
                &p,
            );
        }
    }

    // 2. Pointer icon (recolored Bibata art), scaled by click dip.
    if ev.cursor_type != "none" {
        if let Some(src) = cursor_svg_source(&ev.cursor_type) {
            let color = normalize_css_color(color_raw, "#ffffff");
            let border = normalize_css_color(border_raw, "#000000");
            let recolored = recolor_cursor_svg(src, &color, &border);
            let key = format!("cursor:{}:{}:{}", ev.cursor_type, color, border);
            if let Ok(tree) = svg_cache.get_or_parse_str(&key, &recolored) {
                let s = size * ev.click_scale as f32;
                // Hotspot anchoring: the glyph's click point lands exactly
                // on the waypoint. This centers the ripple on the visual
                // tip and keeps every icon mutually aligned.
                let (hx, hy) = cursor_hotspot(&ev.cursor_type);
                let (dx, dy) = (cx - hx * s / 256.0, cy - hy * s / 256.0);
                // Note: the Bibata SVGs carry baked drop-shadow filters, but
                // the native usvg renderer ignores filter primitives, so
                // icons draw as clean vector shapes (verified in tests).
                crate::svg::render_usvg_tree(
                    canvas,
                    &tree,
                    Rect::from_xywh(dx, dy, s, s),
                    j2v_types::style::ObjectFit::Contain,
                );
            }
        }
    }

    // 3. Optional multiplayer user badge (pill at +14/+18 like the TS node).
    let user_name = attrs
        .get("user")
        .and_then(|u| u.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("");
    if !user_name.is_empty() {
        let badge_color = attrs
            .get("user")
            .and_then(|u| u.get("color"))
            .and_then(|c| c.as_str())
            .unwrap_or("#3b82f6");
        let bg = parse_color_opt(badge_color)
            .unwrap_or_else(|| Color4f::new(0.23, 0.51, 0.96, 1.0));
        let badge_params = TextRenderParams {
            text: user_name,
            font_family: "Google Sans",
            font_size: 12.0,
            font_weight: 600,
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            // Centered so the +8px wrap slack spreads evenly and the pill
            // padding stays symmetric like the TS badge (padding 3px 8px).
            text_align: skia_safe::textlayout::TextAlign::Center,
            ..Default::default()
        };
        let probe = create_paragraph(&badge_params, font_registry, 100_000.0);
        let content_w = (probe.max_intrinsic_width() + 8.0).max(1.0);
        let sized = create_paragraph(&badge_params, font_registry, content_w);
        let pill_w = (content_w + 16.0).max(24.0);
        let pill_h = sized.height() + 6.0;
        let pill = Rect::from_xywh(cx + 14.0, cy + 18.0, pill_w, pill_h);
        let mut bg_paint = Paint::default();
        bg_paint.set_style(PaintStyle::Fill);
        bg_paint.set_color4f(bg, None);
        bg_paint.set_anti_alias(true);
        canvas.draw_rrect(RRect::new_rect_xy(pill, 12.0, 12.0), &bg_paint);
        render_cached_paragraph_or_create(
            canvas,
            Point::new(cx + 14.0 + 8.0, cy + 18.0 + 3.0),
            "cursor_badge",
            &badge_params,
            font_registry,
            content_w,
            paragraph_cache,
        );
    }

    let _ = style;
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn wp(json: serde_json::Value) -> Vec<serde_json::Value> {
        json.as_array().cloned().unwrap_or_default()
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
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "cursor"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "cursor".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: std::collections::HashMap::new(),
        }
    }

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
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
        let svgs = SvgCache::new();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_cursor_node(
            canvas,
            Rect::from_xywh(0.0, 0.0, w as f32, h as f32),
            attrs_map,
            None,
            &st,
            None,
            None,
            &fonts,
            &svgs,
            None,
        );
        read_rgba(&mut surface)
    }

    #[test]
    fn test_bezier_curve_midpoint_matches_js() {
        // Mirrors cursor.test.ts: p0=(0,0), p1=(100,100), curve=0.5 →
        // control=(0,100), midpoint at t=0.5 is (25,75).
        let w = wp(serde_json::json!([
            {"time": "0s", "x": 0, "y": 0, "easing": "linear"},
            {"time": "1s", "x": 100, "y": 100, "curve": 0.5, "easing": "linear"}
        ]));
        let p0 = evaluate_cursor(&w, 0.0, "default", "rgba(56, 189, 248, 0.5)");
        assert_eq!((p0.x, p0.y), (0.0, 0.0));
        let p1 = evaluate_cursor(&w, 1.0, "default", "rgba(56, 189, 248, 0.5)");
        assert_eq!((p1.x, p1.y), (100.0, 100.0));
        let mid = evaluate_cursor(&w, 0.5, "default", "rgba(56, 189, 248, 0.5)");
        assert_eq!((mid.x, mid.y), (25.0, 75.0));
    }

    #[test]
    fn test_click_dip_and_ripple_matches_js() {
        let w = wp(serde_json::json!([
            {"time": "0s", "x": 200, "y": 300},
            {"time": "1s", "action": "click", "clickDuration": "0.4s", "rippleColor": "rgba(255, 0, 0, 0.5)"}
        ]));
        let pre = evaluate_cursor(&w, 0.5, "default", "rgba(56, 189, 248, 0.5)");
        assert_eq!(pre.click_scale, 1.0);
        assert_eq!(pre.ripple_opacity, 0.0);
        // t=1.1 → progress 0.25: dip scale = 1-0.18*(0.25/0.35) ≈ 0.871.
        let click = evaluate_cursor(&w, 1.1, "default", "rgba(56, 189, 248, 0.5)");
        assert!(click.click_scale < 1.0, "scale={}", click.click_scale);
        assert!((click.click_scale - 0.871).abs() < 0.001, "scale={}", click.click_scale);
        assert!(click.ripple_opacity > 0.0);
        assert!(click.ripple_scale > 0.0);
        assert_eq!(click.ripple_color, "rgba(255, 0, 0, 0.5)");
        let post = evaluate_cursor(&w, 1.5, "default", "rgba(56, 189, 248, 0.5)");
        assert_eq!(post.click_scale, 1.0);
        assert_eq!(post.ripple_opacity, 0.0);
    }

    #[test]
    fn test_type_switching_matches_js() {
        let w = wp(serde_json::json!([
            {"time": "0s", "x": 0, "y": 0, "type": "default"},
            {"time": "1s", "x": 100, "y": 100, "type": "pointer"},
            {"time": "2s", "x": 200, "y": 200, "type": "grab"},
            {"time": "3s", "x": 300, "y": 300, "type": "text"}
        ]));
        assert_eq!(evaluate_cursor(&w, 0.5, "default", "x").cursor_type, "default");
        assert_eq!(evaluate_cursor(&w, 1.2, "default", "x").cursor_type, "pointer");
        assert_eq!(evaluate_cursor(&w, 2.5, "default", "x").cursor_type, "grab");
        assert_eq!(evaluate_cursor(&w, 3.1, "default", "x").cursor_type, "text");
    }

    #[test]
    fn test_hold_pins_position_matches_js() {
        let w = wp(serde_json::json!([
            {"time": "0s", "x": 0, "y": 0, "easing": "linear"},
            {"time": "1s", "x": 100, "y": 100, "hold": "0.5s", "easing": "linear"},
            {"time": "1.1s", "action": "click", "clickDuration": "0.3s"},
            {"time": "2.5s", "x": 200, "y": 200, "easing": "linear"}
        ]));
        let hold = evaluate_cursor(&w, 1.2, "default", "x");
        assert_eq!((hold.x, hold.y), (100.0, 100.0));
        let moving = evaluate_cursor(&w, 2.0, "default", "x");
        assert_eq!((moving.x, moving.y), (150.0, 150.0));
    }

    #[test]
    fn test_empty_waypoints_default() {
        let ev = evaluate_cursor(&[], 3.0, "grab", "rgba(1,2,3,0.5)");
        assert_eq!((ev.x, ev.y), (0.0, 0.0));
        assert_eq!(ev.cursor_type, "grab");
        assert_eq!(ev.click_scale, 1.0);
    }

    #[test]
    fn test_recolor_white_body_survives() {
        // Regression: color=#ffffff must survive as the body fill even
        // though it textually matches the shell-outline pattern.
        let out = recolor_cursor_svg(SVG_DEFAULT, "#ffffff", "#000000");
        assert!(out.contains("fill=\"#ffffff\""), "body must stay white");
        assert!(out.contains("stroke=\"#000000\""), "outline must be black");
        // Original shell spellings must be gone (placeholders too).
        for token in ["fill=\"#000\"", "fill=\"#fff\"", "stroke=\"#fff\"", "\u{E000}"] {
            assert!(!out.contains(token), "shell token {token:?} must be gone");
        }
        let white_body = out.matches("fill=\"#ffffff\"").count();
        assert!(white_body >= 1, "body fill missing");
        let black_edge = out.matches("#000000").count();
        assert!(black_edge >= 1, "edge color missing");
    }

    #[test]
    fn test_recolor_follows_style_colors() {
        let out = recolor_cursor_svg(SVG_DEFAULT, "#38bdf8", "#0f172a");
        assert!(out.contains("fill=\"#38bdf8\""), "body must take color");
        assert!(out.contains("stroke=\"#0f172a\""), "outline must take border");
        assert!(!out.contains("#000"), "no raw black may remain");
        assert!(!out.contains("#fff"), "no raw white may remain");
        // Loader blades keep brand colors.
        let wait = recolor_cursor_svg(SVG_WAIT, "#38bdf8", "#0f172a");
        assert!(wait.contains("#F05024"), "accent segments must be preserved");
    }

    #[test]
    fn test_all_icon_types_parse_and_draw() {
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        for t in [
            "default", "pointer", "text", "grab", "grabbing", "move", "pencil", "question",
            "wait", "watch",
        ] {
            let src = cursor_svg_source(t).expect("mapped");
            let recolored = recolor_cursor_svg(src, "#ffffff", "#000000");
            let tree = crate::svg::parse_svg_str(&recolored);
            assert!(tree.is_ok(), "type {t} must parse");
            // Full render path incl. badge.
            let a = attrs(&[
                ("type", serde_json::json!(t)),
                ("color", serde_json::json!("#ffffff")),
                ("border", serde_json::json!("#000000")),
                (
                    "waypoints",
                    serde_json::json!([{"time": "0s", "x": 100, "y": 80}]),
                ),
                (
                    "user",
                    serde_json::json!({"name": "Sarah", "color": "#10b981"}),
                ),
            ]);
            let mut surface = surfaces::raster_n32_premul((320, 240)).unwrap();
            let canvas = surface.canvas();
            canvas.clear(skia_safe::Color::TRANSPARENT);
            let resolved = resolved_node();
            let st = ActiveNodeState {
                node: &resolved,
                local_time: 0.5,
                progress: 0.1,
                enter_progress: 1.0,
                exit_progress: 0.0,
            };
            render_cursor_node(
                canvas,
                Rect::from_xywh(0.0, 0.0, 320.0, 240.0),
                &a,
                None,
                &st,
                None,
                None,
                &fonts,
                &svgs,
                None,
            );
            let px = read_rgba(&mut surface);
            assert!(px.iter().any(|&v| v > 0), "type {t} must draw something");
        }
    }

    #[test]
    fn test_cursor_moves_over_time_and_is_deterministic() {
        let a = attrs(&[
            ("type", serde_json::json!("default")),
            (
                "waypoints",
                serde_json::json!([
                    {"time": "0s", "x": 50, "y": 100, "easing": "linear"},
                    {"time": "2s", "x": 250, "y": 100, "easing": "linear"}
                ]),
            ),
        ]);
        // t=1.0 linear midpoint → (150, 100), matching cursor.test.ts math.
        let w = a["waypoints"].as_array().cloned().unwrap();
        let mid = evaluate_cursor(&w, 1.0, "default", "x");
        assert_eq!((mid.x, mid.y), (150.0, 100.0));
        let p0 = render_pixels(400, 300, &a, 0.0);
        let p1 = render_pixels(400, 300, &a, 1.0);
        assert_ne!(p0, p1, "cursor must move between frames");
        assert_eq!(p1, render_pixels(400, 300, &a, 1.0));
    }

    #[test]
    fn test_none_type_draws_no_pointer_but_keeps_ripple() {
        let a = attrs(&[
            ("type", serde_json::json!("none")),
            (
                "waypoints",
                serde_json::json!([
                    {"time": "0s", "x": 100, "y": 100},
                    {"time": "0.5s", "action": "click", "clickDuration": "0.4s"}
                ]),
            ),
        ]);
        // Mid-click: ripple visible even with no pointer art.
        let px = render_pixels(320, 240, &a, 0.6);
        assert!(px.iter().any(|&v| v > 0));
    }

    #[test]
    fn test_hotspots_in_viewbox_and_centered_symmetrics() {
        for t in [
            "default", "pointer", "text", "grab", "grabbing", "move", "pencil", "question",
            "wait", "watch",
        ] {
            let (hx, hy) = cursor_hotspot(t);
            assert!(
                (0.0..=256.0).contains(&hx) && (0.0..=256.0).contains(&hy),
                "{t} hotspot out of viewBox"
            );
        }
        // Symmetric glyphs anchor at ink center.
        for t in ["text", "move", "wait"] {
            let (hx, hy) = cursor_hotspot(t);
            assert!((hx - 128.0).abs() < 2.0 && (hy - 128.0).abs() < 2.0, "{t}");
        }
        // Unknown types fall back to the default arrow tip.
        assert_eq!(cursor_hotspot("bogus"), cursor_hotspot("default"));
    }

    /// Scans the topmost opaque pixel in a vertical band around `x`.
    fn topmost_ink(buf: &[u8], w: i32, h: i32, x: i32, half_band: i32) -> Option<i32> {
        for y in 0..h {
            for dx in -half_band..=half_band {
                let xx = x + dx;
                if xx < 0 || xx >= w {
                    continue;
                }
                if buf[((y * w + xx) * 4 + 3) as usize] > 16 {
                    return Some(y);
                }
            }
        }
        None
    }

    #[test]
    fn test_top_tip_family_shares_one_height() {
        // Top-tip arrows rendered with tips at the same waypoint must put
        // their topmost ink at the same height (mutual tip alignment).
        let mut tops = Vec::new();
        for t in ["default", "pointer", "watch"] {
            let a = attrs(&[
                ("type", serde_json::json!(t)),
                ("color", serde_json::json!("#ffffff")),
                ("border", serde_json::json!("#000000")),
                ("size", serde_json::json!(256.0)),
                (
                    "waypoints",
                    serde_json::json!([{"time": "0s", "x": 160, "y": 120}]),
                ),
            ]);
            let px = render_pixels(480, 400, &a, 0.0);
            let top = topmost_ink(&px, 480, 400, 160, 4).expect("tip ink");
            tops.push(top);
        }
        let spread = tops.iter().max().unwrap() - tops.iter().min().unwrap();
        assert!(spread <= 8, "arrow tips must align, tops={tops:?}");
        // And the tips must sit at (not far above/below) the waypoint:
        // path tip + half stroke (~8 viewBox units at size 256).
        for top in &tops {
            assert!((top - 112).abs() <= 10, "tip near waypoint, top={top}");
        }
    }

    /// Scans the bottommost opaque pixel in a vertical band around `x`.
    fn bottommost_ink(buf: &[u8], w: i32, h: i32, x: i32, half_band: i32) -> Option<i32> {
        for y in (0..h).rev() {
            for dx in -half_band..=half_band {
                let xx = x + dx;
                if xx < 0 || xx >= w {
                    continue;
                }
                if buf[((y * w + xx) * 4 + 3) as usize] > 16 {
                    return Some(y);
                }
            }
        }
        None
    }

    #[test]
    fn test_bottom_tip_family_shares_one_height() {
        // Bottom-tip glyphs (chisel pencil points down-left): with the tip
        // at the waypoint the bottommost ink must sit just below it.
        let a = attrs(&[
            ("type", serde_json::json!("pencil")),
            ("color", serde_json::json!("#ffffff")),
            ("border", serde_json::json!("#000000")),
            ("size", serde_json::json!(256.0)),
            (
                "waypoints",
                serde_json::json!([{"time": "0s", "x": 160, "y": 120}]),
            ),
        ]);
        let px = render_pixels(480, 400, &a, 0.0);
        let bot = bottommost_ink(&px, 480, 400, 160, 4).expect("tip ink");
        assert!((bot - 128).abs() <= 10, "tip near waypoint, bot={bot}");
    }

    #[test]
    fn test_centered_family_ink_surrounds_tip() {
        // Center-anchored glyphs: ink bbox center must coincide with tip.
        for t in ["text", "move", "grab", "grabbing", "wait", "question"] {
            let a = attrs(&[
                ("type", serde_json::json!(t)),
                ("color", serde_json::json!("#ffffff")),
                ("border", serde_json::json!("#000000")),
                ("size", serde_json::json!(256.0)),
                (
                    "waypoints",
                    serde_json::json!([{"time": "0s", "x": 160, "y": 120}]),
                ),
            ]);
            let px = render_pixels(480, 400, &a, 0.0);
            let (mut x0, mut y0, mut x1, mut y1) = (480, 400, 0, 0);
            for y in 0..400 {
                for x in 0..480 {
                    if px[((y * 480 + x) * 4 + 3) as usize] > 16 {
                        x0 = x0.min(x);
                        y0 = y0.min(y);
                        x1 = x1.max(x);
                        y1 = y1.max(y);
                    }
                }
            }
            assert!(x1 > x0, "{t} drew nothing");
            let (ccx, ccy) = ((x0 + x1) as f32 / 2.0, (y0 + y1) as f32 / 2.0);
            assert!(
                (ccx - 160.0).abs() <= 10.0 && (ccy - 120.0).abs() <= 10.0,
                "{t} ink center ({ccx},{ccy}) must surround tip (160,120)"
            );
        }
    }

    #[test]
    fn test_evaluate_cursor_with_target_bounds() {
        let mut bounds = HashMap::new();
        bounds.insert("btn".to_string(), KurboRect::new(100.0, 200.0, 300.0, 260.0));
        let w = wp(serde_json::json!([
            {"time": "0s", "target": "#btn", "anchor": "center"},
            {"time": "1s", "target": "btn", "anchor": "top-right", "offset": [10, -5]}
        ]));
        // t=0 -> center: (100 + 200/2, 200 + 60/2) = (200, 230)
        let ev0 = evaluate_cursor_with_bounds(&w, 0.0, "default", "blue", Some(&bounds), None, 0.0);
        assert_eq!((ev0.x, ev0.y), (200.0, 230.0));

        // t=1 -> top-right + offset: (300 + 10, 200 - 5) = (310, 195)
        let ev1 = evaluate_cursor_with_bounds(&w, 1.0, "default", "blue", Some(&bounds), None, 0.0);
        assert_eq!((ev1.x, ev1.y), (310.0, 195.0));
    }

    #[test]
    fn test_evaluate_cursor_with_percentages() {
        let w = wp(serde_json::json!([
            {"time": "0s", "x": "50%", "y": "25%"}
        ]));
        // 50% of 1920 = 960, 25% of 1080 = 270
        let ev = evaluate_cursor_with_bounds(&w, 0.0, "default", "blue", None, None, 0.0);
        assert_eq!((ev.x, ev.y), (960.0, 270.0));
    }

    #[test]
    fn test_cursor_empty_waypoints_with_root_target() {
        let mut bounds = HashMap::new();
        bounds.insert("card".to_string(), KurboRect::new(50.0, 50.0, 250.0, 150.0));
        let a = attrs(&[
            ("target", serde_json::json!("#card")),
            ("anchor", serde_json::json!("bottom-right")),
            ("offset", serde_json::json!([5, 5])),
        ]);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time: 0.0,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let mut surface = surfaces::raster_n32_premul((400, 300)).unwrap();
        let canvas = surface.canvas();
        render_cursor_node(
            canvas,
            Rect::from_xywh(0.0, 0.0, 400.0, 300.0),
            &a,
            None,
            &st,
            None,
            Some(&bounds),
            &fonts,
            &svgs,
            None,
        );
        let px = read_rgba(&mut surface);
        assert!(px.iter().any(|&v| v > 0), "cursor must render at targeted position");
    }


    

    
}
