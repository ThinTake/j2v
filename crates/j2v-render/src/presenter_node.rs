//! `<presenter>` node — human-style explanations with tip-locked ink.
//!
//! Agents direct human-style gestures (pointing, tracing lines, circling /
//! underlining / boxing elements with tip-locked ink, connecting two
//! elements, and resting out of the way).
//!
//! Pure functional evaluation (`frame = f(t)`): every pointer position,
//! micro-drift offset, and stroke prefix is a deterministic function of
//! `(local_time, seed, resolved_actions, layout)`. Parallel Skia workers
//! render frames out of order.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use kurbo::Rect as KurboRect;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, Rect};

use crate::annotate::{
    build_connector_stroke_path, build_rect_stroke_path, highlight_centerline_path,
    AnnotationSpec, AnnotationType, StrokePath,
};
use crate::fonts::FontRegistry;
use crate::svg::SvgCache;
use crate::target::TargetResolveContext;

// ---------------------------------------------------------------------------
// Deterministic micro-drift (`humanize`)
// ---------------------------------------------------------------------------

/// Smooth 2D drift added during `point` holds.
///
/// Exact formula from the plan; `humanize <= 0.001` disables drift.
pub fn micro_drift(t: f64, seed: u64, humanize: f32) -> (f32, f32) {
    if humanize <= 0.001 {
        return (0.0, 0.0);
    }
    let p1 = (seed % 997) as f64 * 0.01;
    let p2 = ((seed / 7) % 991) as f64 * 0.01;
    let amp = 2.5 * humanize;
    let dx = ((t * 1.3 + p1).sin() * 0.65 + (t * 2.9 + p2).cos() * 0.35) as f32 * amp;
    let dy = ((t * 1.1 + p2).cos() * 0.65 + (t * 2.3 + p1).sin() * 0.35) as f32 * amp;
    (dx, dy)
}

// ---------------------------------------------------------------------------
// Easing
// ---------------------------------------------------------------------------

fn solve_cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let mut t = x.clamp(0.0, 1.0);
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

/// Fitts travel easing: `cubic-bezier(0.22, 1.0, 0.36, 1.0)`.
fn ease_fitts(t: f32) -> f32 {
    solve_cubic_bezier(0.22, 1.0, 0.36, 1.0, t.clamp(0.0, 1.0))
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

fn parse_time_secs_value(v: &serde_json::Value, fps: f32) -> f64 {
    if let Some(n) = v.as_f64() {
        n
    } else if let Some(s) = v.as_str() {
        j2v_animation::interpolate::parse_time_secs(s, fps.max(1.0)) as f64
    } else {
        0.0
    }
}

fn parse_secs_str(s: &str, fps: f32) -> Option<f64> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(n) = t.parse::<f64>() {
        return Some(n);
    }
    Some(j2v_animation::interpolate::parse_time_secs(t, fps.max(1.0)) as f64)
}

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .or_else(|| J2vColor::parse(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

fn attr_offset_from_value(v: &serde_json::Value) -> (f32, f32) {
    if let Some(arr) = v.get("offset").and_then(|a| a.as_array()) {
        if arr.len() >= 2 {
            return (
                arr[0].as_f64().unwrap_or(0.0) as f32,
                arr[1].as_f64().unwrap_or(0.0) as f32,
            );
        }
    }
    let dx = v.get("offsetX").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
    let dy = v.get("offsetY").and_then(|n| n.as_f64()).unwrap_or(0.0) as f32;
    (dx, dy)
}

fn attr_coord_local(v: Option<&serde_json::Value>, base: f32) -> Option<f32> {
    v.and_then(|val| {
        if let Some(n) = val.as_f64() {
            Some(n as f32)
        } else if let Some(s) = val.as_str() {
            let t = s.trim();
            if let Some(p) = t.strip_suffix('%') {
                p.trim().parse::<f32>().ok().map(|pct| base * (pct / 100.0))
            } else {
                t.parse::<f32>().ok()
            }
        } else {
            None
        }
    })
}

// ---------------------------------------------------------------------------
// Config & verbs
// ---------------------------------------------------------------------------

/// Presenter-level config parsed from `attrs` (camelCase).
#[derive(Debug, Clone)]
pub struct PresenterConfig {
    pub tool: String,
    pub color: Color4f,
    pub pointer_color: Color4f,
    pub pointer_border: Color4f,
    pub size: f32,
    pub stroke_width: f32,
    pub roughness: f32,
    pub humanize: f32,
    pub seed: u64,
    pub auto_hide: Option<f64>,
}

impl Default for PresenterConfig {
    fn default() -> Self {
        Self {
            tool: "pencil".to_string(),
            color: Color4f::new(0.976, 0.263, 0.086, 1.0), // #F97316
            pointer_color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            pointer_border: Color4f::new(0.059, 0.09, 0.165, 1.0), // #0F172A
            size: 34.0,
            stroke_width: 3.5,
            roughness: 1.4,
            humanize: 0.5,
            seed: 42,
            auto_hide: None,
        }
    }
}

impl PresenterConfig {
    pub fn from_attrs(attrs: &HashMap<String, serde_json::Value>, fps: f32) -> Self {
        let mut cfg = Self::default();
        if let Some(t) = attr_str(attrs, "tool") {
            let v = t.trim().to_ascii_lowercase();
            if matches!(v.as_str(), "pencil" | "pointer" | "default" | "laser" | "highlighter" | "none") {
                cfg.tool = v;
            }
        }
        if let Some(c) = attr_str(attrs, "color").and_then(parse_color_opt) {
            cfg.color = c;
        }
        if let Some(c) = attr_str(attrs, "pointerColor").and_then(parse_color_opt) {
            cfg.pointer_color = c;
        }
        if let Some(c) = attr_str(attrs, "pointerBorder").and_then(parse_color_opt) {
            cfg.pointer_border = c;
        }
        if let Some(n) = attr_f64(attrs, "size") {
            cfg.size = (n as f32).max(1.0);
        }
        if let Some(n) = attr_f64(attrs, "strokeWidth") {
            cfg.stroke_width = (n as f32).max(0.5);
        }
        if let Some(n) = attr_f64(attrs, "roughness") {
            cfg.roughness = (n as f32).max(0.0);
        }
        if let Some(n) = attr_f64(attrs, "humanize") {
            cfg.humanize = (n as f32).clamp(0.0, 1.0);
        }
        if let Some(v) = attrs.get("seed") {
            if let Some(n) = v.as_u64() {
                cfg.seed = n;
            } else if let Some(n) = v.as_f64() {
                cfg.seed = n.max(0.0) as u64;
            } else if let Some(s) = v.as_str() {
                if let Ok(n) = s.trim().parse::<u64>() {
                    cfg.seed = n;
                }
            }
        }
        if let Some(v) = attrs.get("autoHide") {
            if let Some(n) = v.as_f64() {
                cfg.auto_hide = Some(n.max(0.0));
            } else if let Some(s) = v.as_str() {
                cfg.auto_hide = parse_secs_str(s, fps).map(|n| n.max(0.0));
            }
        }
        cfg
    }
}

/// Presenter verbs (`attrs.actions[*].do`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenterVerb {
    Point,
    Tap,
    Trace,
    Circle,
    Box,
    Underline,
    Bracket,
    Cross,
    Connect,
    Rest,
}

impl PresenterVerb {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "tap" => Self::Tap,
            "trace" => Self::Trace,
            "circle" => Self::Circle,
            "box" => Self::Box,
            "underline" => Self::Underline,
            "bracket" => Self::Bracket,
            "cross" => Self::Cross,
            "connect" => Self::Connect,
            "rest" => Self::Rest,
            _ => Self::Point,
        }
    }

    /// Default duration in seconds when neither `duration` nor `until` is set.
    pub fn default_duration(self) -> f64 {
        match self {
            Self::Point => 0.0,
            Self::Tap => 0.35,
            Self::Trace => 1.0,
            Self::Circle | Self::Box | Self::Underline | Self::Bracket | Self::Cross => 0.75,
            Self::Connect => 0.65,
            Self::Rest => 0.45,
        }
    }

    pub fn is_ink_verb(self) -> bool {
        matches!(
            self,
            Self::Circle | Self::Box | Self::Underline | Self::Bracket | Self::Cross | Self::Connect
        )
    }

    fn annotation_kind(self) -> Option<AnnotationType> {
        match self {
            Self::Circle => Some(AnnotationType::Circle),
            Self::Box => Some(AnnotationType::Box),
            Self::Underline => Some(AnnotationType::Underline),
            Self::Bracket => Some(AnnotationType::Bracket),
            Self::Cross => Some(AnnotationType::CrossedOff),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Resolved actions
// ---------------------------------------------------------------------------

/// A single presenter action with timing resolved to node-local seconds and
/// geometry resolved to local px (scene minus `scene_origin`).
#[derive(Debug, Clone)]
pub struct ResolvedAction {
    pub index: usize,
    pub verb: PresenterVerb,
    pub at_local: f64,
    pub end_local: f64,
    pub duration: f64,
    /// Pointer tool live during this action (`attrs.tool` default unless the
    /// action sets its own `tool`: pencil | pointer | default | laser |
    /// highlighter | none). The tool switches exactly at the action start
    /// with a quick scale-pop; travel into the action keeps the previous pen.
    pub tool: String,
    /// Ink stroke to paint (circle/box/underline/bracket/cross/connect, or
    /// trace with `ink != "none"`). `None` for point/tap/rest/plain trace.
    pub stroke: Option<StrokePath>,
    /// True when this action is a `trace` with `ink: "highlight"` (painted as
    /// a wide translucent marker band rather than a thin pen stroke).
    pub is_highlight: bool,
    /// Pointer entry/exit in local px.
    pub entry: (f32, f32),
    pub exit: (f32, f32),
    pub ink_color: Color4f,
    pub keep_ink: bool,
    pub fade_after: Option<f64>,
}

fn rect_outset(r: KurboRect, pad: f32) -> KurboRect {
    KurboRect::new(
        r.x0 - pad as f64,
        r.y0 - pad as f64,
        r.x1 + pad as f64,
        r.y1 + pad as f64,
    )
}

fn kurbo_to_skia(r: KurboRect) -> Rect {
    Rect::from_ltrb(r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32)
}

/// Rebase a scene-space stroke into presenter-local px. The Skia canvas is
/// translated by `scene_origin` before painting (like cursor/callout), and
/// entry/exit points are rebased the same way — an un-rebased stroke would
/// paint shifted by `+(ox, oy)` (e.g. a top-left circle landing
/// bottom-right). Arclength tables are translation-invariant, so only the
/// points move.
fn rebase_stroke_to_local(stroke: StrokePath, ox: f32, oy: f32) -> StrokePath {
    if ox == 0.0 && oy == 0.0 {
        return stroke;
    }
    StrokePath::from_groups(
        stroke
            .groups
            .into_iter()
            .map(|g| {
                g.into_iter()
                    .map(|p| Point::new(p.x - ox, p.y - oy))
                    .collect()
            })
            .collect(),
    )
}

/// Ink + travel geometry for tracing a multi-line code range: one
/// underline (or highlight centerline) per line, drawn top to bottom, so
/// every line gets ink instead of only the last one. Entry/exit are the
/// stroke endpoints so the tip travels line by line via `sample_at`.
fn trace_range_geometry(
    cfg: &PresenterConfig,
    ink: &str,
    line_rects: &[KurboRect],
    padding: f32,
) -> ((f32, f32), (f32, f32), Option<StrokePath>) {
    let mut groups: Vec<Vec<Point>> = Vec::new();
    for (i, r) in line_rects.iter().enumerate() {
        let padded = rect_outset(*r, padding);
        let mut spec = annotation_spec_for(cfg);
        spec.roughness = cfg.roughness;
        // Distinct deterministic waves per line.
        spec.seed = cfg.seed.wrapping_add(i as u64);
        let sk = kurbo_to_skia(padded);
        if ink == "highlight" {
            groups.extend(highlight_centerline_path(sk, &spec).groups);
        } else {
            spec.kind = AnnotationType::Underline;
            groups.extend(
                build_rect_stroke_path(AnnotationType::Underline, sk, &spec).groups,
            );
        }
    }
    let stroke = if groups.is_empty() {
        None
    } else {
        Some(StrokePath::from_groups(groups))
    };
    let (e0, e1) = match &stroke {
        Some(s) => (
            s.sample_at(0.0)
                .map(|(p, _)| p)
                .unwrap_or(Point::new(0.0, 0.0)),
            s.sample_at(1.0)
                .map(|(p, _)| p)
                .unwrap_or(Point::new(0.0, 0.0)),
        ),
        None => (Point::new(0.0, 0.0), Point::new(0.0, 0.0)),
    };
    ((e0.x, e0.y), (e1.x, e1.y), stroke)
}

fn annotation_spec_for(cfg: &PresenterConfig) -> AnnotationSpec {
    AnnotationSpec {
        kind: AnnotationType::Circle,
        enabled: true,
        color: None,
        stroke_width: None,
        roughness: cfg.roughness,
        seed: cfg.seed,
        padding: None,
        iterations: 2,
        curve: 0.5,
        brackets: vec![crate::annotate::BracketSide::Right],
        multiline: false,
        at: 0.0,
        duration: 1.0,
        easing: j2v_animation::easing::Easing::Linear,
        rtl: false,
        kind_explicit: true,
        at_explicit: false,
        duration_explicit: false,
        easing_explicit: false,
    }
}

/// Closest edge-center pair between two scene rects (for `connect`).
fn closest_edge_points(from_r: KurboRect, to_r: KurboRect) -> (Point, Point) {
    let f_pts = [
        Point::new(from_r.x0 as f32, (from_r.y0 + from_r.height() / 2.0) as f32),
        Point::new(from_r.x1 as f32, (from_r.y0 + from_r.height() / 2.0) as f32),
        Point::new((from_r.x0 + from_r.width() / 2.0) as f32, from_r.y0 as f32),
        Point::new((from_r.x0 + from_r.width() / 2.0) as f32, from_r.y1 as f32),
    ];
    let t_pts = [
        Point::new(to_r.x0 as f32, (to_r.y0 + to_r.height() / 2.0) as f32),
        Point::new(to_r.x1 as f32, (to_r.y0 + to_r.height() / 2.0) as f32),
        Point::new((to_r.x0 + to_r.width() / 2.0) as f32, to_r.y0 as f32),
        Point::new((to_r.x0 + to_r.width() / 2.0) as f32, to_r.y1 as f32),
    ];
    let mut best = (f_pts[0], t_pts[0]);
    let mut best_d = f32::MAX;
    for f in &f_pts {
        for t in &t_pts {
            let d = (f.x - t.x).hypot(f.y - t.y);
            if d < best_d {
                best_d = d;
                best = (*f, *t);
            }
        }
    }
    best
}

fn resolve_single_target(
    raw: &str,
    ctx: Option<&TargetResolveContext<'_>>,
    abs_bounds: Option<&HashMap<String, KurboRect>>,
) -> Option<KurboRect> {
    if let Some(c) = ctx {
        if let Some(r) = crate::target::resolve_target_rect(raw, c) {
            return Some(r);
        }
    }
    // Whole-rect fallback without full context (mirrors cursor/callout).
    let sel = crate::target::parse_target_selector(raw);
    if sel.node_id.is_empty() {
        return None;
    }
    abs_bounds.and_then(|m| m.get(&sel.node_id).copied())
}

/// Resolves presenter `actions` to node-local times + local geometry.
///
/// `node_start` is the presenter's scene-relative start; `resolved_attr_times`
/// holds Phase-1 scene-relative `actions.{i}.at/until` values. Missing entries
/// fall back to legacy node-local parsing. `scene_origin` maps scene px to
/// local px; `canvas_size` is the scene canvas in px.
pub fn resolve_presenter_actions(
    attrs: &HashMap<String, serde_json::Value>,
    resolved_attr_times: Option<&HashMap<String, f64>>,
    node_start: f64,
    ctx: Option<&TargetResolveContext<'_>>,
    abs_bounds: Option<&HashMap<String, KurboRect>>,
    scene_origin: (f32, f32),
    canvas_size: (f32, f32),
    fps: f32,
) -> (PresenterConfig, Vec<ResolvedAction>) {
    let cfg = PresenterConfig::from_attrs(attrs, fps);
    let (ox, oy) = scene_origin;
    let raw_actions: Vec<serde_json::Value> = attrs
        .get("actions")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if raw_actions.is_empty() {
        return (cfg, Vec::new());
    }

    // First pass: timing + verb + style per action.
    struct Pending {
        index: usize,
        verb: PresenterVerb,
        at_local: f64,
        end_local: f64,
        duration: f64,
        raw: serde_json::Value,
    }
    let mut pending: Vec<Pending> = Vec::with_capacity(raw_actions.len());
    for (i, act) in raw_actions.iter().enumerate() {
        let verb = act
            .get("do")
            .and_then(|v| v.as_str())
            .map(PresenterVerb::parse)
            .unwrap_or(PresenterVerb::Point);
        let at_local = if let Some(map) = resolved_attr_times {
            if let Some(&scene_secs) = map.get(&format!("actions.{i}.at")) {
                scene_secs - node_start
            } else {
                act.get("at")
                    .map(|v| parse_time_secs_value(v, fps))
                    .unwrap_or(0.0)
            }
        } else {
            act.get("at")
                .map(|v| parse_time_secs_value(v, fps))
                .unwrap_or(0.0)
        };
        let until_local: Option<f64> = if let Some(map) = resolved_attr_times {
            if let Some(&scene_secs) = map.get(&format!("actions.{i}.until")) {
                Some(scene_secs - node_start)
            } else {
                act.get("until").map(|v| parse_time_secs_value(v, fps))
            }
        } else {
            act.get("until").map(|v| parse_time_secs_value(v, fps))
        };
        let explicit_dur: Option<f64> = act
            .get("duration")
            .map(|v| parse_time_secs_value(v, fps));
        let (duration, end_local) = match (explicit_dur, until_local) {
            (Some(d), _) => (d.max(0.0), at_local + d.max(0.0)),
            (None, Some(u)) => ((u - at_local).max(0.0), u.max(at_local)),
            (None, None) => {
                let d = verb.default_duration();
                (d, at_local + d)
            }
        };
        pending.push(Pending {
            index: i,
            verb,
            at_local,
            end_local,
            duration,
            raw: act.clone(),
        });
    }
    // Sort by resolved `at` (Fitts scheduling operates in time order).
    pending.sort_by(|a, b| {
        a.at_local
            .partial_cmp(&b.at_local)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut out: Vec<ResolvedAction> = Vec::with_capacity(pending.len());
    for p in pending {
        let raw = &p.raw;
        let anchor = raw
            .get("anchor")
            .and_then(|v| v.as_str())
            .unwrap_or("center")
            .to_string();
        let (off_x, off_y) = attr_offset_from_value(raw);
        let padding = raw
            .get("padding")
            .and_then(|v| v.as_f64())
            .map(|n| n as f32)
            .unwrap_or(8.0)
            .max(0.0);
        let curve = raw
            .get("curve")
            .and_then(|v| v.as_f64())
            .map(|n| n as f32)
            .unwrap_or(0.25);
        let ink = raw
            .get("ink")
            .and_then(|v| v.as_str())
            .unwrap_or("none")
            .trim()
            .to_ascii_lowercase();
        let ink_color = raw
            .get("color")
            .and_then(|v| v.as_str())
            .and_then(parse_color_opt)
            .unwrap_or(cfg.color);
        // Per-action tool override; unknown values fall back to the node
        // default (the validator warns on those).
        let tool = raw
            .get("tool")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| {
                matches!(
                    s.as_str(),
                    "pencil" | "pointer" | "default" | "laser" | "highlighter" | "none"
                )
            })
            .unwrap_or_else(|| cfg.tool.clone());
        let default_keep = p.verb.is_ink_verb()
            || (p.verb == PresenterVerb::Trace && ink != "none");
        let keep_ink = raw
            .get("keepInk")
            .and_then(|v| v.as_bool())
            .unwrap_or(default_keep);
        let fade_after: Option<f64> = raw.get("fadeAfter").and_then(|v| {
            if let Some(n) = v.as_f64() {
                Some(n.max(0.0))
            } else if let Some(s) = v.as_str() {
                parse_secs_str(s, fps).map(|n| n.max(0.0))
            } else {
                None
            }
        });
        let is_highlight = p.verb == PresenterVerb::Trace && ink == "highlight";
        // Geometry per verb (scene space first, then rebase to local).
        let to_local = |pt: (f32, f32)| (pt.0 - ox, pt.1 - oy);
        let (entry_scene, exit_scene, stroke): ((f32, f32), (f32, f32), Option<StrokePath>) =
            match p.verb {
                PresenterVerb::Point | PresenterVerb::Tap => {
                    let pt = if let Some(t) = raw.get("target").and_then(|v| v.as_str()) {
                        match resolve_single_target(t, ctx, abs_bounds) {
                            Some(r) => {
                                let (ax, ay) = crate::target::resolve_anchor_point(&r, &anchor);
                                (ax + off_x, ay + off_y)
                            }
                            None => {
                                let x = attr_coord_local(raw.get("x"), canvas_size.0).unwrap_or(0.0);
                                let y = attr_coord_local(raw.get("y"), canvas_size.1).unwrap_or(0.0);
                                (x, y)
                            }
                        }
                    } else if raw.get("x").is_some() || raw.get("y").is_some() {
                        let x = attr_coord_local(raw.get("x"), canvas_size.0).unwrap_or(0.0);
                        let y = attr_coord_local(raw.get("y"), canvas_size.1).unwrap_or(0.0);
                        (x, y)
                    } else {
                        (canvas_size.0 - 60.0, canvas_size.1 - 60.0)
                    };
                    (pt, pt, None)
                }
                PresenterVerb::Trace => {
                    // Multi-line code range: ink every line in order and let
                    // the tip travel line by line via the stroke.
                    let multi = if ink == "underline" || ink == "highlight" {
                        match (
                            raw.get("target").and_then(|v| v.as_str()),
                            ctx,
                        ) {
                            (Some(t), Some(c)) => {
                                crate::target::resolve_code_lines_individually(t, c)
                                    .filter(|v| v.len() >= 2)
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    if let Some(rects) = multi {
                        let (entry_scene, exit_scene, stroke) =
                            trace_range_geometry(&cfg, &ink, &rects, padding);
                        (
                            (entry_scene.0 + off_x, entry_scene.1 + off_y),
                            (exit_scene.0 + off_x, exit_scene.1 + off_y),
                            stroke,
                        )
                    } else if let Some(rect) = raw
                        .get("target")
                        .and_then(|v| v.as_str())
                        .and_then(|t| {
                            // Code lines hug the painted text so the tip
                            // travels the code, not the full-bleed width.
                            if let Some(c) = ctx {
                                if let Some(tr) =
                                    crate::target::resolve_code_line_text_rect(t, c)
                                {
                                    return Some(tr);
                                }
                            }
                            resolve_single_target(t, ctx, abs_bounds)
                        }) {
                        let (sx, ex, y_fixed) = if ink == "highlight" {
                            let mid_y = ((rect.y0 + rect.y1) / 2.0) as f32;
                            (rect.x0 as f32, rect.x1 as f32, mid_y)
                        } else {
                            (rect.x0 as f32, rect.x1 as f32, rect.y1 as f32 + 4.0)
                        };
                        let start = (sx + off_x, y_fixed + off_y);
                        let end = (ex + off_x, y_fixed + off_y);
                        let ink_stroke = if ink == "underline" {
                            let mut spec = annotation_spec_for(&cfg);
                            spec.kind = AnnotationType::Underline;
                            spec.roughness = cfg.roughness;
                            spec.seed = cfg.seed;
                            Some(build_rect_stroke_path(
                                AnnotationType::Underline,
                                kurbo_to_skia(rect_outset(rect, padding)),
                                &spec,
                            ))
                        } else if ink == "highlight" {
                            let mut spec = annotation_spec_for(&cfg);
                            spec.roughness = cfg.roughness;
                            spec.seed = cfg.seed;
                            Some(highlight_centerline_path(
                                kurbo_to_skia(rect_outset(rect, padding)),
                                &spec,
                            ))
                        } else {
                            None
                        };
                        (start, end, ink_stroke)
                    } else {
                        let x = attr_coord_local(raw.get("x"), canvas_size.0).unwrap_or(0.0);
                        let y = attr_coord_local(raw.get("y"), canvas_size.1).unwrap_or(0.0);
                        ((x, y), (x, y), None)
                    }
                }
                PresenterVerb::Circle
                | PresenterVerb::Box
                | PresenterVerb::Underline
                | PresenterVerb::Bracket
                | PresenterVerb::Cross => {
                    let kind = p.verb.annotation_kind().unwrap_or(AnnotationType::Circle);
                    let r = raw
                        .get("target")
                        .and_then(|v| v.as_str())
                        .and_then(|t| resolve_single_target(t, ctx, abs_bounds));
                    if let Some(rect) = r {
                        let padded = rect_outset(rect, padding);
                        let mut spec = annotation_spec_for(&cfg);
                        spec.kind = kind;
                        spec.roughness = cfg.roughness;
                        spec.seed = cfg.seed;
                        let stroke =
                            build_rect_stroke_path(kind, kurbo_to_skia(padded), &spec);
                        let (tip0, _) = stroke
                            .sample_at(0.0)
                            .unwrap_or((Point::new(padded.x0 as f32, padded.y0 as f32), (1.0, 0.0)));
                        let (tip1, _) = stroke.sample_at(1.0).unwrap_or((tip0, (1.0, 0.0)));
                        let entry = (tip0.x + off_x, tip0.y + off_y);
                        let exit = (tip1.x + off_x, tip1.y + off_y);
                        (entry, exit, Some(stroke))
                    } else {
                        let x = attr_coord_local(raw.get("x"), canvas_size.0).unwrap_or(0.0);
                        let y = attr_coord_local(raw.get("y"), canvas_size.1).unwrap_or(0.0);
                        ((x, y), (x, y), None)
                    }
                }
                PresenterVerb::Connect => {
                    let from_r = raw
                        .get("from")
                        .and_then(|v| v.as_str())
                        .and_then(|t| resolve_single_target(t, ctx, abs_bounds));
                    let to_r = raw
                        .get("to")
                        .and_then(|v| v.as_str())
                        .and_then(|t| resolve_single_target(t, ctx, abs_bounds))
                        .or_else(|| {
                            raw.get("target")
                                .and_then(|v| v.as_str())
                                .and_then(|t| resolve_single_target(t, ctx, abs_bounds))
                        });
                    if let (Some(f), Some(t)) = (from_r, to_r) {
                        let (fp, tp) = closest_edge_points(f, t);
                        let stroke = build_connector_stroke_path(
                            fp,
                            tp,
                            curve,
                            cfg.roughness,
                            cfg.seed,
                        );
                        let entry = (fp.x + off_x, fp.y + off_y);
                        let exit = (tp.x + off_x, tp.y + off_y);
                        (entry, exit, Some(stroke))
                    } else {
                        let x = attr_coord_local(raw.get("x"), canvas_size.0).unwrap_or(0.0);
                        let y = attr_coord_local(raw.get("y"), canvas_size.1).unwrap_or(0.0);
                        ((x, y), (x, y), None)
                    }
                }
                PresenterVerb::Rest => {
                    // Fade out in place: settle where the previous gesture
                    // ended instead of gliding to a corner.
                    let pt = out
                        .last()
                        .map(|a| a.exit)
                        .unwrap_or((canvas_size.0 - 60.0, canvas_size.1 - 60.0));
                    // Already local space (previous exit); to_local below
                    // must not shift it again, so pre-add the origin.
                    ((pt.0 + ox, pt.1 + oy), (pt.0 + ox, pt.1 + oy), None)
                }
            };
        out.push(ResolvedAction {
            index: p.index,
            verb: p.verb,
            at_local: p.at_local,
            end_local: p.end_local,
            duration: p.duration,
            tool,
            stroke: stroke.map(|s| rebase_stroke_to_local(s, ox - off_x, oy - off_y)),
            is_highlight,
            entry: to_local(entry_scene),
            exit: to_local(exit_scene),
            ink_color,
            keep_ink,
            fade_after,
        });
    }
    (cfg, out)
}

// ---------------------------------------------------------------------------
// Evaluation (pure `f(t)`)
// ---------------------------------------------------------------------------

/// Evaluated pointer state at a node-local time.
#[derive(Debug, Clone)]
pub struct EvaluatedPresenter {
    pub x: f64,
    pub y: f64,
    pub pointer_opacity: f64,
    pub pointer_scale: f64,
    pub ripple_scale: f64,
    pub ripple_opacity: f64,
}

/// Live tool + swap dip at node-local `t`: which pointer tool to draw,
/// and how deep the swap pop is (`dip` in `0.0..=1.0`, peaking exactly on
/// the boundary). The tool switches exactly at each action boundary;
/// travel into an action keeps the previous pen. Pure `f(t)`,
/// deterministic, no allocation beyond the returned borrow.
pub fn tool_switch_at<'a>(
    actions: &'a [ResolvedAction],
    default_tool: &'a str,
    t: f64,
) -> (&'a str, f32) {
    const POP_HALF_WIDTH: f64 = 0.12;
    let mut cur = default_tool;
    let mut prev = default_tool;
    let mut dip = 0.0f32;
    // Actions resolve sorted by `at`, so a single pass suffices.
    for a in actions {
        if a.at_local <= t {
            cur = a.tool.as_str();
        }
        if a.tool.as_str() != prev {
            let d = ((t - a.at_local).abs() / POP_HALF_WIDTH) as f32;
            if d <= 1.0 {
                dip = dip.max(1.0 - d);
            }
        }
        prev = a.tool.as_str();
    }
    (cur, dip)
}

/// Ink visibility per action at time `t`.
#[derive(Debug, Clone)]
pub struct InkState {
    pub index: usize,
    pub progress: f32,
    pub opacity: f32,
}

fn nearest_edge_entry(entry: (f32, f32), canvas_local: (f32, f32, f32, f32)) -> (f32, f32) {
    let (x, y) = entry;
    let (min_x, min_y, max_x, max_y) = canvas_local;
    let d_left = (x - min_x).abs();
    let d_right = (max_x - x).abs();
    let d_top = (y - min_y).abs();
    let d_bottom = (max_y - y).abs();
    let m = d_left.min(d_right).min(d_top).min(d_bottom);
    if m == d_left {
        (min_x, y)
    } else if m == d_right {
        (max_x, y)
    } else if m == d_top {
        (x, min_y)
    } else {
        (x, max_y)
    }
}

fn quad_point(p0: (f32, f32), pc: (f32, f32), p1: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * pc.0 + t * t * p1.0,
        u * u * p0.1 + 2.0 * u * t * pc.1 + t * t * p1.1,
    )
}

/// Computes ink states (progress + opacity with `keepInk`/`fadeAfter`) at `t`.
pub fn evaluate_inks(actions: &[ResolvedAction], t: f64) -> Vec<InkState> {
    let mut out = Vec::new();
    for a in actions {
        let stroke = match &a.stroke {
            Some(s) => s,
            None => continue,
        };
        if stroke.total_length <= 1e-9 {
            continue;
        }
        if t < a.at_local {
            continue;
        }
        let p = if a.duration <= 1e-9 {
            1.0
        } else {
            ((t - a.at_local) / a.duration).clamp(0.0, 1.0) as f32
        };
        if p <= 0.0 {
            continue;
        }
        // Visibility: currently drawing always visible; completed needs keepInk.
        if t > a.end_local && !a.keep_ink {
            continue;
        }
        let mut opacity = 1.0f32;
        if let Some(fa) = a.fade_after {
            let fade_start = a.end_local + fa;
            if t > fade_start {
                opacity = (1.0 - (t - fade_start) / 0.5).clamp(0.0, 1.0) as f32;
                if opacity <= 0.001 {
                    continue;
                }
            }
        }
        out.push(InkState {
            index: a.index,
            progress: p,
            opacity,
        });
    }
    out
}

/// Evaluates the pointer `(x, y, opacity, scale, ripple)` at node-local `t`.
///
/// Travel uses Fitts's-law windows with `cubic-bezier(0.22,1,0.36,1)` easing
/// along a quadratic bezier whose control point is offset perpendicularly by
/// `sign * (d*0.12).clamp(8,55) * humanize`.
pub fn evaluate_presenter(
    actions: &[ResolvedAction],
    cfg: &PresenterConfig,
    t: f64,
    canvas_size: (f32, f32),
    scene_origin: (f32, f32),
) -> EvaluatedPresenter {
    let hidden = |x: f64, y: f64| EvaluatedPresenter {
        x,
        y,
        pointer_opacity: 0.0,
        pointer_scale: 1.0,
        ripple_scale: 0.0,
        ripple_opacity: 0.0,
    };
    if actions.is_empty() {
        return hidden(
            (canvas_size.0 - 60.0 - scene_origin.0) as f64,
            (canvas_size.1 - 60.0 - scene_origin.1) as f64,
        );
    }
    // Canvas rect in local coords.
    let (ox, oy) = scene_origin;
    let (cw, ch) = canvas_size;
    let canvas_local = (-ox, -oy, cw - ox, ch - oy);

    // Before first action: hidden, then edge-enter fade.
    let first = &actions[0];
    if t < first.at_local - 0.45 {
        return hidden(first.entry.0 as f64, first.entry.1 as f64);
    }
    if t < first.at_local {
        let start = nearest_edge_entry(first.entry, canvas_local);
        let p = ((t - (first.at_local - 0.45)) / 0.45).clamp(0.0, 1.0) as f32;
        let e = ease_fitts(p);
        let x = start.0 + (first.entry.0 - start.0) * e;
        let y = start.1 + (first.entry.1 - start.1) * e;
        return EvaluatedPresenter {
            x: x as f64,
            y: y as f64,
            pointer_opacity: e as f64,
            pointer_scale: 1.0,
            ripple_scale: 0.0,
            ripple_opacity: 0.0,
        };
    }

    // Travel windows + holds + actions.
    for (k, a) in actions.iter().enumerate() {
        // Travel into this action (k > 0).
        if k > 0 {
            let prev = &actions[k - 1];
            let dx = a.entry.0 - prev.exit.0;
            let dy = a.entry.1 - prev.exit.1;
            let d = dx.hypot(dy);
            let dt = (0.22 + 0.00035 * d).clamp(0.25, 0.75) as f64;
            let gap = (a.at_local - prev.end_local).max(0.0);
            let travel_start = a.at_local - dt.min(gap);
            if t >= travel_start && t < a.at_local {
                let p = if (a.at_local - travel_start) <= 1e-9 {
                    1.0
                } else {
                    ((t - travel_start) / (a.at_local - travel_start)).clamp(0.0, 1.0) as f32
                };
                let e = ease_fitts(p);
                // Perpendicular control offset (deterministic alternating sign).
                let sign = if (cfg.seed as usize + k) % 2 == 0 { 1.0 } else { -1.0 };
                let mag = ((d * 0.12).clamp(8.0, 55.0)) * cfg.humanize * sign;
                let len = d.max(1e-6);
                let px = -dy / len;
                let py = dx / len;
                let mx = (prev.exit.0 + a.entry.0) * 0.5 + px * mag;
                let my = (prev.exit.1 + a.entry.1) * 0.5 + py * mag;
                let (x, y) = quad_point(prev.exit, (mx, my), a.entry, e);
                return EvaluatedPresenter {
                    x: x as f64,
                    y: y as f64,
                    pointer_opacity: 1.0,
                    pointer_scale: 1.0,
                    ripple_scale: 0.0,
                    ripple_opacity: 0.0,
                };
            }
        }
        // Inside the action window.
        if t >= a.at_local && t <= a.end_local.max(a.at_local) {
            // Zero-duration point: exactly at `at`.
            if a.duration <= 1e-9 {
                if a.verb == PresenterVerb::Rest {
                    return hidden(a.exit.0 as f64, a.exit.1 as f64);
                }
                let (dx, dy) = micro_drift(t, cfg.seed, cfg.humanize);
                return EvaluatedPresenter {
                    x: (a.entry.0 + dx) as f64,
                    y: (a.entry.1 + dy) as f64,
                    pointer_opacity: 1.0,
                    pointer_scale: 1.0,
                    ripple_scale: 0.0,
                    ripple_opacity: 0.0,
                };
            }
            let p = ((t - a.at_local) / a.duration).clamp(0.0, 1.0);
            match a.verb {
                PresenterVerb::Point => {
                    let (dx, dy) = micro_drift(t, cfg.seed, cfg.humanize);
                    let mut op = 1.0;
                    if let Some(h) = cfg.auto_hide {
                        if t - a.at_local > h {
                            op = (1.0 - (t - a.at_local - h) / 0.5).clamp(0.0, 1.0);
                        }
                    }
                    return EvaluatedPresenter {
                        x: (a.entry.0 + dx) as f64,
                        y: (a.entry.1 + dy) as f64,
                        pointer_opacity: op,
                        pointer_scale: 1.0,
                        ripple_scale: 0.0,
                        ripple_opacity: 0.0,
                    };
                }
                PresenterVerb::Tap => {
                    let (dx, dy) = micro_drift(t, cfg.seed, cfg.humanize);
                    let (scale, rs, ro) = if p < 0.35 {
                        let s = 1.0 - 0.18 * (p / 0.35);
                        (s, 0.2 + p * 2.3, 1.0 - p)
                    } else {
                        let s = 0.82 + 0.18 * ((p - 0.35) / 0.65);
                        (s, 0.2 + p * 2.3, 1.0 - p)
                    };
                    return EvaluatedPresenter {
                        x: (a.entry.0 + dx) as f64,
                        y: (a.entry.1 + dy) as f64,
                        pointer_opacity: 1.0,
                        pointer_scale: (scale * 1000.0).round() / 1000.0,
                        ripple_scale: (rs * 100.0).round() / 100.0,
                        ripple_opacity: ro.max(0.0),
                    };
                }
                PresenterVerb::Trace => {
                    // Tip rides the ink when present (multi-line ranges ink
                    // every line in order); otherwise sweep straight across.
                    if let Some(stroke) = &a.stroke {
                        let (tip, _) = stroke.sample_at(p as f32).unwrap_or((
                            Point::new(a.entry.0, a.entry.1),
                            (1.0, 0.0),
                        ));
                        return EvaluatedPresenter {
                            x: tip.x as f64,
                            y: tip.y as f64,
                            pointer_opacity: 1.0,
                            pointer_scale: 1.0,
                            ripple_scale: 0.0,
                            ripple_opacity: 0.0,
                        };
                    }
                    let x = a.entry.0 + (a.exit.0 - a.entry.0) * p as f32;
                    let y = a.entry.1 + (a.exit.1 - a.entry.1) * p as f32;
                    return EvaluatedPresenter {
                        x: x as f64,
                        y: y as f64,
                        pointer_opacity: 1.0,
                        pointer_scale: 1.0,
                        ripple_scale: 0.0,
                        ripple_opacity: 0.0,
                    };
                }
                PresenterVerb::Circle
                | PresenterVerb::Box
                | PresenterVerb::Underline
                | PresenterVerb::Bracket
                | PresenterVerb::Cross
                | PresenterVerb::Connect => {
                    if let Some(stroke) = &a.stroke {
                        let (tip, _) = stroke
                            .sample_at(p as f32)
                            .unwrap_or((Point::new(a.entry.0, a.entry.1), (1.0, 0.0)));
                        // Per-action offset already baked into entry/exit; the
                        // stroke itself is in local coords, so no extra shift.
                        return EvaluatedPresenter {
                            x: tip.x as f64,
                            y: tip.y as f64,
                            pointer_opacity: 1.0,
                            pointer_scale: 1.0,
                            ripple_scale: 0.0,
                            ripple_opacity: 0.0,
                        };
                    }
                    return EvaluatedPresenter {
                        x: a.entry.0 as f64,
                        y: a.entry.1 as f64,
                        pointer_opacity: 1.0,
                        pointer_scale: 1.0,
                        ripple_scale: 0.0,
                        ripple_opacity: 0.0,
                    };
                }
                PresenterVerb::Rest => {
                    let e = ease_fitts(p as f32);
                    let prev_exit = if k > 0 {
                        actions[k - 1].exit
                    } else {
                        a.entry
                    };
                    let x = prev_exit.0 + (a.exit.0 - prev_exit.0) * e;
                    let y = prev_exit.1 + (a.exit.1 - prev_exit.1) * e;
                    return EvaluatedPresenter {
                        x: x as f64,
                        y: y as f64,
                        pointer_opacity: (1.0 - p as f64).clamp(0.0, 1.0),
                        pointer_scale: 1.0,
                        ripple_scale: 0.0,
                        ripple_opacity: 0.0,
                    };
                }
            }
        }
        // Hold gap after this action (before next travel).
        let next_at = actions.get(k + 1).map(|n| n.at_local).unwrap_or(f64::INFINITY);
        // Travel start of next (if any) — hold runs until then.
        let hold_end = if k + 1 < actions.len() {
            let nxt = &actions[k + 1];
            let dx = nxt.entry.0 - a.exit.0;
            let dy = nxt.entry.1 - a.exit.1;
            let d = dx.hypot(dy);
            let dt = (0.22 + 0.00035 * d).clamp(0.25, 0.75) as f64;
            let gap = (nxt.at_local - a.end_local).max(0.0);
            nxt.at_local - dt.min(gap)
        } else {
            next_at
        };
        if t > a.end_local && t < hold_end {
            if a.verb == PresenterVerb::Rest {
                return hidden(a.exit.0 as f64, a.exit.1 as f64);
            }
            // Ink verbs: tip parks at the stroke end; point: drift.
            let (dx, dy) = match a.verb {
                PresenterVerb::Point | PresenterVerb::Tap => micro_drift(t, cfg.seed, cfg.humanize),
                _ => (0.0, 0.0),
            };
            let mut op = 1.0;
            if let Some(h) = cfg.auto_hide {
                if matches!(a.verb, PresenterVerb::Point) && t - a.end_local > h {
                    op = (1.0 - (t - a.end_local - h) / 0.5).clamp(0.0, 1.0);
                }
            }
            return EvaluatedPresenter {
                x: (a.exit.0 + dx) as f64,
                y: (a.exit.1 + dy) as f64,
                pointer_opacity: op,
                pointer_scale: 1.0,
                ripple_scale: 0.0,
                ripple_opacity: 0.0,
            };
        }
    }
    // After the last action.
    let last = actions.last().unwrap();
    if last.verb == PresenterVerb::Rest {
        return hidden(last.exit.0 as f64, last.exit.1 as f64);
    }
    let (dx, dy) = match last.verb {
        PresenterVerb::Point | PresenterVerb::Tap => micro_drift(t, cfg.seed, cfg.humanize),
        _ => (0.0, 0.0),
    };
    EvaluatedPresenter {
        x: (last.exit.0 + dx) as f64,
        y: (last.exit.1 + dy) as f64,
        pointer_opacity: 1.0,
        pointer_scale: 1.0,
        ripple_scale: 0.0,
        ripple_opacity: 0.0,
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

fn stroke_paint(color: Color4f, width: f32) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_style(PaintStyle::Stroke);
    p.set_stroke_width(width.max(0.5));
    p.set_stroke_cap(skia_safe::paint::Cap::Round);
    p.set_stroke_join(skia_safe::paint::Join::Round);
    p.set_color4f(color, None);
    p
}

fn fill_paint(color: Color4f) -> Paint {
    let mut p = Paint::default();
    p.set_anti_alias(true);
    p.set_style(PaintStyle::Fill);
    p.set_color4f(color, None);
    p
}

fn normalize_css_color(input: &str, fallback: &str) -> String {
    let parsed = J2vColor::from_hex(input).or_else(|| J2vColor::from_rgb_str(input));
    match parsed {
        Some(c) => {
            let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
            let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
            let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
            if c.a >= 0.999 {
                format!("#{r:02x}{g:02x}{b:02x}")
            } else {
                format!("rgba({r},{g},{b},{})", c.a)
            }
        }
        None => fallback.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Thread-Local Memoization
// ---------------------------------------------------------------------------

const MAX_PRESENTER_CACHE_ENTRIES: usize = 64;

type CachedPresenterEntry = (u64, Arc<(PresenterConfig, Vec<ResolvedAction>)>);

thread_local! {
    static PRESENTER_ACTION_CACHE: RefCell<Vec<CachedPresenterEntry>> =
        const { RefCell::new(Vec::new()) };
}

struct HashWriter<'a, H: Hasher>(&'a mut H);

impl<H: Hasher> std::io::Write for HashWriter<'_, H> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn hash_json_value(v: &serde_json::Value, h: &mut impl Hasher) {
    match v {
        serde_json::Value::Null => 0u8.hash(h),
        serde_json::Value::Bool(b) => {
            1u8.hash(h);
            b.hash(h);
        }
        serde_json::Value::Number(n) => {
            2u8.hash(h);
            if let Some(u) = n.as_u64() {
                0u8.hash(h);
                u.hash(h);
            } else if let Some(i) = n.as_i64() {
                1u8.hash(h);
                i.hash(h);
            } else if let Some(f) = n.as_f64() {
                2u8.hash(h);
                f.to_bits().hash(h);
            }
        }
        serde_json::Value::String(s) => {
            3u8.hash(h);
            s.hash(h);
        }
        serde_json::Value::Array(arr) => {
            4u8.hash(h);
            arr.len().hash(h);
            for item in arr {
                hash_json_value(item, h);
            }
        }
        serde_json::Value::Object(map) => {
            5u8.hash(h);
            map.len().hash(h);
            for (k, val) in map {
                k.hash(h);
                hash_json_value(val, h);
            }
        }
    }
}

fn hash_sorted_attrs(attrs: &HashMap<String, serde_json::Value>, h: &mut impl Hasher) {
    let mut keys: Vec<&str> = attrs.keys().map(String::as_str).collect();
    keys.sort_unstable();
    keys.len().hash(h);
    for k in keys {
        k.hash(h);
        if let Some(v) = attrs.get(k) {
            hash_json_value(v, h);
        }
    }
}

fn hash_target_node_state(node: &j2v_timeline::types::ResolvedNode, h: &mut impl Hasher) {
    node.tag.hash(h);
    node.node.content.hash(h);
    hash_sorted_attrs(&node.node.attrs, h);
    if let Some(ref style) = node.node.style {
        1u8.hash(h);
        let _ = serde_json::to_writer(HashWriter(h), style);
    } else {
        0u8.hash(h);
    }
    node.children.len().hash(h);
    for child in &node.children {
        hash_target_node_state(child, h);
    }
}

#[allow(clippy::too_many_arguments)]
fn hash_presenter_cache_key(
    attrs: &HashMap<String, serde_json::Value>,
    resolved_attr_times: &HashMap<String, f64>,
    node_start: f64,
    scene_nodes: &[&j2v_timeline::types::ResolvedNode],
    abs_bounds: &HashMap<String, KurboRect>,
    scene_origin: (f32, f32),
    canvas_size: (f32, f32),
    local_times: Option<&HashMap<String, f64>>,
    fps: f32,
) -> (u64, bool) {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut has_scrolling_target = false;
    scene_origin.0.to_bits().hash(&mut h);
    scene_origin.1.to_bits().hash(&mut h);
    canvas_size.0.to_bits().hash(&mut h);
    canvas_size.1.to_bits().hash(&mut h);
    node_start.to_bits().hash(&mut h);
    fps.to_bits().hash(&mut h);
    hash_sorted_attrs(attrs, &mut h);

    let mut time_keys: Vec<&str> = resolved_attr_times.keys().map(String::as_str).collect();
    time_keys.sort_unstable();
    time_keys.len().hash(&mut h);
    for k in time_keys {
        k.hash(&mut h);
        if let Some(t) = resolved_attr_times.get(k) {
            t.to_bits().hash(&mut h);
        }
    }

    if let Some(arr) = attrs.get("actions").and_then(|v| v.as_array()) {
        for act in arr {
            for field in ["target", "from", "to"] {
                if let Some(raw) = act.get(field).and_then(|v| v.as_str()) {
                    let sel = crate::target::parse_target_selector(raw);
                    if sel.node_id.is_empty() {
                        continue;
                    }
                    sel.node_id.hash(&mut h);
                    if let Some(r) = abs_bounds.get(&sel.node_id) {
                        1u8.hash(&mut h);
                        r.x0.to_bits().hash(&mut h);
                        r.y0.to_bits().hash(&mut h);
                        r.x1.to_bits().hash(&mut h);
                        r.y1.to_bits().hash(&mut h);
                    } else {
                        0u8.hash(&mut h);
                    }
                    if let Some(target_node) = crate::target::find_node_by_id(scene_nodes, &sel.node_id) {
                        1u8.hash(&mut h);
                        hash_target_node_state(target_node, &mut h);
                        let is_code = target_node.tag.eq_ignore_ascii_case("code")
                            || target_node.tag.eq_ignore_ascii_case("rich-code");
                        let is_scrolling_code = is_code
                            && (target_node.node.attrs.contains_key("scrollFrom")
                                || target_node.node.attrs.contains_key("scrollTo"));
                        let is_svg_subtarget = target_node.tag.eq_ignore_ascii_case("svg")
                            && !matches!(sel.sub, crate::target::SubTarget::Whole);
                        if is_scrolling_code || is_svg_subtarget {
                            has_scrolling_target = true;
                            local_times
                                .and_then(|m| m.get(&sel.node_id))
                                .map(|t| t.to_bits())
                                .hash(&mut h);
                        }
                    } else {
                        0u8.hash(&mut h);
                    }
                }
            }
        }
    }
    (h.finish(), has_scrolling_target)
}

/// Renders a `<presenter>` node (scene overlay; never clipped to a 0x0 box).
///
/// `scene_origin` maps scene px to local px; `canvas_size` is the scene canvas.
/// `scene_nodes` + `abs_bounds` resolve `#id:subtarget` targets.
#[allow(clippy::too_many_arguments)]
pub fn render_presenter_node(
    canvas: &Canvas,
    _rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    scene_origin: Option<(f32, f32)>,
    abs_bounds: Option<&HashMap<String, KurboRect>>,
    scene_nodes: Option<&[&j2v_timeline::types::ResolvedNode]>,
    font_registry: &FontRegistry,
    svg_cache: &SvgCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    canvas_size: (f32, f32),
    local_times: Option<&HashMap<String, f64>>,
    fps: f32,
) {
    let (ox, oy) = scene_origin.unwrap_or((0.0, 0.0));
    // Build a target context when the caller supplies scene nodes.
    let empty_nodes: Vec<&j2v_timeline::types::ResolvedNode> = Vec::new();
    let empty_bounds: HashMap<String, KurboRect> = HashMap::new();
    let nodes_ref = scene_nodes.unwrap_or(&empty_nodes);
    let bounds_ref = abs_bounds.unwrap_or(&empty_bounds);
    let (cache_key, bypass_cache) = hash_presenter_cache_key(
        attrs,
        &active_state.node.resolved_attr_times,
        active_state.node.resolved_start,
        nodes_ref,
        bounds_ref,
        (ox, oy),
        canvas_size,
        local_times,
        fps,
    );
    let resolve_now = || {
        let owned_ctx;
        let ctx_opt = if scene_nodes.is_some() || abs_bounds.is_some() {
            owned_ctx = TargetResolveContext {
                scene_nodes: nodes_ref,
                abs_bounds: bounds_ref,
                font_registry,
                svg_cache,
                paragraph_cache,
                local_times,
            };
            Some(&owned_ctx)
        } else {
            None
        };
        Arc::new(resolve_presenter_actions(
            attrs,
            Some(&active_state.node.resolved_attr_times),
            active_state.node.resolved_start,
            ctx_opt,
            Some(bounds_ref),
            (ox, oy),
            canvas_size,
            fps,
        ))
    };
    let resolved_arc = if bypass_cache {
        resolve_now()
    } else {
        PRESENTER_ACTION_CACHE.with(|cache| {
            let mut entries = cache.borrow_mut();
            if let Some(pos) = entries.iter().position(|(k, _)| *k == cache_key) {
                let entry = if pos + 1 < entries.len() {
                    let e = entries.remove(pos);
                    entries.push(e);
                    entries.last().unwrap()
                } else {
                    &entries[pos]
                };
                return Arc::clone(&entry.1);
            }
            let computed = resolve_now();
            if entries.len() >= MAX_PRESENTER_CACHE_ENTRIES {
                entries.remove(0);
            }
            entries.push((cache_key, Arc::clone(&computed)));
            computed
        })
    };
    let (cfg, actions) = (&resolved_arc.0, &resolved_arc.1);
    let t = active_state.local_time;
    // 1. Completed + currently drawing ink strokes.
    for a in actions {
        let stroke = match &a.stroke {
            Some(s) => s,
            None => continue,
        };
        if t < a.at_local {
            continue;
        }
        if t > a.end_local && !a.keep_ink {
            continue;
        }
        let p = if a.duration <= 1e-9 {
            1.0
        } else {
            ((t - a.at_local) / a.duration).clamp(0.0, 1.0) as f32
        };
        if p <= 0.0 {
            continue;
        }
        let mut op = 1.0f32;
        if let Some(fa) = a.fade_after {
            let fade_start = a.end_local + fa;
            if t > fade_start {
                op = (1.0 - (t - fade_start) / 0.5).clamp(0.0, 1.0) as f32;
                if op <= 0.001 {
                    continue;
                }
            }
        }
        let mut col = a.ink_color;
        col.a *= op;
        // Highlight sweeps paint thicker and translucent like a marker band.
        if a.is_highlight && stroke.total_length > 0.0 {
            col.a *= 0.45;
            let mut paint = stroke_paint(col, 18.0);
            paint.set_stroke_cap(skia_safe::paint::Cap::Butt);
            stroke.paint_prefix(canvas, p, &paint);
        } else {
            stroke.paint_prefix(canvas, p, &stroke_paint(col, cfg.stroke_width));
        }
    }
    // 2. Pointer at evaluated position.
    let ev = evaluate_presenter(actions, cfg, t, canvas_size, (ox, oy));
    // Live tool: per-action override with a swap pop.
    let (live_tool, dip) = tool_switch_at(actions, &cfg.tool, t);
    let scale_mul = 1.0 - 0.35 * dip;
    if ev.pointer_opacity <= 0.001 || live_tool == "none" {
        return;
    }
    let op = ev.pointer_opacity.clamp(0.0, 1.0) as f32;
    let cx = ev.x as f32;
    let cy = ev.y as f32;
    // Click/tap ripple.
    if ev.ripple_opacity > 0.001 {
        let mut rc = cfg.color;
        rc.a *= (ev.ripple_opacity as f32).clamp(0.0, 1.0) * op;
        let mut p = Paint::default();
        p.set_style(PaintStyle::Fill);
        p.set_color4f(rc, None);
        p.set_anti_alias(true);
        canvas.draw_circle(Point::new(cx, cy), 22.0 * ev.ripple_scale as f32, &p);
    }
    match live_tool {
        "laser" => {
            // Glowing core + soft halo + 6-sample fading trail.
            let core_r = cfg.size * 0.18 * scale_mul;
            let halo_r = cfg.size * 0.45 * scale_mul;
            for k in (1..=6).rev() {
                let past = evaluate_presenter(
                    &actions,
                    &cfg,
                    t - k as f64 * 0.018,
                    canvas_size,
                    (ox, oy),
                );
                if past.pointer_opacity <= 0.001 {
                    continue;
                }
                let f = (1.0 - k as f32 / 7.0).max(0.0);
                let decay = f * f;
                let mut c = cfg.color;
                c.a *= op * decay * 0.5;
                canvas.draw_circle(
                    Point::new(past.x as f32, past.y as f32),
                    (core_r * decay).max(0.5),
                    &fill_paint(c),
                );
            }
            let mut halo = cfg.color;
            halo.a *= 0.28 * op;
            canvas.draw_circle(Point::new(cx, cy), halo_r, &fill_paint(halo));
            let mut core = cfg.color;
            core.a *= op;
            canvas.draw_circle(Point::new(cx, cy), core_r.max(0.5), &fill_paint(core));
            // White hot center dot.
            let mut hot = Color4f::new(1.0, 1.0, 1.0, 0.9 * op);
            hot.a *= op;
            canvas.draw_circle(Point::new(cx, cy), (core_r * 0.35).max(0.5), &fill_paint(hot));
        }
        "highlighter" => {
            // Tilted highlighter nib centered on the tip.
            canvas.save();
            canvas.translate((cx, cy));
            canvas.rotate(45.0, None);
            let w = cfg.size * 0.55 * scale_mul;
            let h = cfg.size * 0.28 * scale_mul;
            let mut c = cfg.color;
            c.a *= 0.9 * op;
            canvas.draw_rect(Rect::from_xywh(-w / 2.0, -h / 2.0, w, h), &fill_paint(c));
            let mut edge = cfg.pointer_border;
            edge.a *= op;
            canvas.draw_rect(
                Rect::from_xywh(-w / 2.0, -h / 2.0, w, h),
                &stroke_paint(edge, 1.5),
            );
            canvas.restore();
        }
        _ => {
            // Bibata pointer art (pencil / pointer / default).
            let cursor_type = match live_tool {
                "pointer" => "pointer",
                "default" => "default",
                _ => "pencil",
            };
            if let Some(src) = crate::cursor_node::cursor_svg_source(cursor_type) {
                let color_s = normalize_css_color(
                    &format!(
                        "#{:02x}{:02x}{:02x}",
                        (cfg.pointer_color.r.clamp(0.0, 1.0) * 255.0) as u8,
                        (cfg.pointer_color.g.clamp(0.0, 1.0) * 255.0) as u8,
                        (cfg.pointer_color.b.clamp(0.0, 1.0) * 255.0) as u8
                    ),
                    "#ffffff",
                );
                let border_s = format!(
                    "#{:02x}{:02x}{:02x}",
                    (cfg.pointer_border.r.clamp(0.0, 1.0) * 255.0) as u8,
                    (cfg.pointer_border.g.clamp(0.0, 1.0) * 255.0) as u8,
                    (cfg.pointer_border.b.clamp(0.0, 1.0) * 255.0) as u8
                );
                let recolored =
                    crate::cursor_node::recolor_cursor_svg(src, &color_s, &border_s);
                let key = format!("presenter:{cursor_type}:{color_s}:{border_s}");
                if let Ok(tree) = svg_cache.get_or_parse_str(&key, &recolored) {
                    let s = cfg.size * ev.pointer_scale as f32 * scale_mul;
                    let (hx, hy) = crate::cursor_node::cursor_hotspot(cursor_type);
                    // Fade via layer alpha: draw with an opacity-modulated paint
                    // is not supported for usvg trees, so use saveLayer.
                    if op < 0.999 {
                        let mut lp = Paint::default();
                        lp.set_alpha_f(op);
                        canvas.save_layer(&skia_safe::canvas::SaveLayerRec::default().paint(&lp));
                    }
                    crate::svg::render_usvg_tree(
                        canvas,
                        &tree,
                        Rect::from_xywh(cx - hx * s / 256.0, cy - hy * s / 256.0, s, s),
                        j2v_types::style::ObjectFit::Contain,
                    );
                    if op < 0.999 {
                        canvas.restore();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn test_node(tag: &str, id: Option<&str>) -> j2v_timeline::types::ResolvedNode {
        let node: j2v_types::Node =
            serde_json::from_str(&format!(r#"{{"tag": "{tag}"}}"#)).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: id.map(|s| s.to_string()),
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 10.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    fn ctx_for<'a>(
        nodes: &'a [&'a j2v_timeline::types::ResolvedNode],
        bounds: &'a HashMap<String, KurboRect>,
        fonts: &'a FontRegistry,
        svgs: &'a SvgCache,
    ) -> TargetResolveContext<'a> {
        TargetResolveContext {
            scene_nodes: nodes,
            abs_bounds: bounds,
            font_registry: fonts,
            svg_cache: svgs,
            paragraph_cache: None,
            local_times: None,
        }
    }

    #[test]
    fn test_micro_drift_zero_and_deterministic() {
        assert_eq!(micro_drift(1.0, 42, 0.0), (0.0, 0.0));
        assert_eq!(micro_drift(1.0, 42, 0.001), (0.0, 0.0));
        let a = micro_drift(1.5, 42, 0.6);
        let b = micro_drift(1.5, 42, 0.6);
        assert_eq!(a, b);
        // Amplitude scales with humanize.
        let c = micro_drift(1.5, 42, 0.3);
        assert!((a.0 - c.0 * 2.0).abs() < 1e-5);
    }

    #[test]
    fn test_presenter_point_circle_rest_sequence() {
        let card = test_node("div", Some("card"));
        let rect = KurboRect::new(100.0, 100.0, 300.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("card".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&card];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);
        let mut attrs = HashMap::new();
        attrs.insert("tool".to_string(), serde_json::json!("pencil"));
        attrs.insert("seed".to_string(), serde_json::json!(42));
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "0s", "target": "#card", "anchor": "center"},
                {"do": "circle", "at": "1s", "duration": "0.75s", "target": "#card", "padding": 8},
                {"do": "rest", "at": "2.5s"}
            ]),
        );
        let (cfg, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(actions.len(), 3);
        // Point entry = card center (200,150).
        assert!((actions[0].entry.0 - 200.0).abs() < 1e-3);
        assert!((actions[0].entry.1 - 150.0).abs() < 1e-3);
        // Circle stroke exists.
        assert!(actions[1].stroke.is_some());
        let stroke = actions[1].stroke.clone().unwrap();
        // t=0.2: holding point.
        let e0 = evaluate_presenter(&actions, &cfg, 0.2, (1920.0, 1080.0), (0.0, 0.0));
        assert!((e0.x - 200.0).abs() < 1.0);
        assert!((e0.y - 150.0).abs() < 1.0);
        assert_eq!(e0.pointer_opacity, 1.0);
        // t=1.375: mid-circle (progress 0.5) tip locks to stroke sample.
        let em = evaluate_presenter(&actions, &cfg, 1.375, (1920.0, 1080.0), (0.0, 0.0));
        let (tip, _) = stroke.sample_at(0.5).expect("sample");
        assert!(
            (em.x - tip.x as f64).abs() < 0.6 && (em.y - tip.y as f64).abs() < 0.6,
            "mid-circle tip ({}, {}) vs stroke ({}, {})",
            em.x,
            em.y,
            tip.x,
            tip.y
        );
        // t=2.0: circle done, holding exit; ink still visible.
        let inks_hold = evaluate_inks(&actions, 2.0);
        assert!(!inks_hold.is_empty(), "ink must persist after circle");
        assert!(
            inks_hold.iter().any(|s| (s.progress - 1.0).abs() < 1e-3),
            "completed ink progress should be 1.0"
        );
        // t=2.6: in rest glide, pointer fading.
        let er = evaluate_presenter(&actions, &cfg, 2.6, (1920.0, 1080.0), (0.0, 0.0));
        assert!(er.pointer_opacity < 1.0 && er.pointer_opacity > 0.0);
        // Rest fades in place where the circle ended (no corner glide).
        assert!((er.x - actions[1].exit.0 as f64).abs() < 1.0);
        assert!((er.y - actions[1].exit.1 as f64).abs() < 1.0);
        // Ink still visible during rest.
        assert!(!evaluate_inks(&actions, 2.6).is_empty());
        // t=3.2: after rest, pointer hidden.
        let ea = evaluate_presenter(&actions, &cfg, 3.2, (1920.0, 1080.0), (0.0, 0.0));
        assert_eq!(ea.pointer_opacity, 0.0);
        // Ink with keepInk=true remains after rest.
        assert!(!evaluate_inks(&actions, 3.2).is_empty());
    }

    #[test]
    fn test_presenter_stroke_rebased_to_local_origin() {
        // Regression: ink strokes were painted in scene space while the
        // canvas is translated by scene_origin, shifting e.g. a top-left
        // circle to the bottom-right. Strokes must live in local space
        // like entry/exit points.
        let card = test_node("div", Some("card"));
        let rect = KurboRect::new(100.0, 100.0, 300.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("card".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&card];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);
        let mut attrs = HashMap::new();
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "circle", "at": "1s", "duration": "0.75s", "target": "#card", "padding": 8}
            ]),
        );
        let (_, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (50.0, 25.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(actions.len(), 1);
        let stroke = actions[0].stroke.clone().expect("circle stroke");
        let (tip0, _) = stroke.sample_at(0.0).expect("sample");
        // Tip locks to entry (offset [0,0]) in local px.
        assert!((tip0.x as f64 - actions[0].entry.0 as f64).abs() < 0.6);
        assert!((tip0.y as f64 - actions[0].entry.1 as f64).abs() < 0.6);
        // Local space: card (100..300, 100..200) padded 8, rebased by
        // (50, 25) -> x in [42..258], y in [67..183].
        assert!(tip0.x >= 42.0 && tip0.x <= 258.0, "x={}", tip0.x);
        assert!(tip0.y >= 67.0 && tip0.y <= 183.0, "y={}", tip0.y);
    }

    #[test]
    fn test_presenter_point_hugs_text_block() {
        // Pointing at a whole text node targets the glyphs, not the
        // trailing blank space of a wide block.
        let styled: j2v_types::Node = serde_json::from_str(
            r#"{"tag": "p", "content": "Hi there"}"#,
        )
        .unwrap();
        let headline = j2v_timeline::types::ResolvedNode {
            id: Some("copy".to_string()),
            tag: "p".to_string(),
            resolved_start: 0.0,
            resolved_end: 10.0,
            node: styled,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let rect = KurboRect::new(100.0, 100.0, 900.0, 160.0);
        let mut bounds = HashMap::new();
        bounds.insert("copy".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&headline];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);
        let mut attrs = HashMap::new();
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "1s", "target": "#copy", "anchor": "center"}
            ]),
        );
        let (_, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(actions.len(), 1);
        // Text center (~100 + ~55), nowhere near the block center (500).
        assert!((actions[0].entry.0 - 500.0).abs() > 150.0);
        assert!(actions[0].entry.0 > 100.0 && actions[0].entry.0 < 400.0);
    }

    #[test]
    fn test_presenter_trace_range_inks_every_line() {
        // Tracing lines(1..3) inks all three lines in order and the tip
        // travels line by line instead of only covering the last line.
        let styled: j2v_types::Node = serde_json::from_str(
            r#"{"tag": "rich-code", "content": "a\nlonger line here\nc\nd", "attrs": {"fontSize": 20.0}}"#,
        )
        .unwrap();
        let code = j2v_timeline::types::ResolvedNode {
            id: Some("code".to_string()),
            tag: "rich-code".to_string(),
            resolved_start: 0.0,
            resolved_end: 10.0,
            node: styled,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let rect = KurboRect::new(100.0, 100.0, 900.0, 400.0);
        let mut bounds = HashMap::new();
        bounds.insert("code".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&code];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);
        let mut attrs = HashMap::new();
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "trace", "at": "1s", "duration": "1.2s", "target": "#code:lines(1..3)", "ink": "underline"}
            ]),
        );
        let (cfg, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(actions.len(), 1);
        let stroke = actions[0].stroke.clone().expect("range ink");
        // ≥3 lines drawn (2 passes each) in top-to-bottom order.
        assert!(stroke.groups.len() >= 3, "groups={}", stroke.groups.len());
        let (tip0, _) = stroke.sample_at(0.0).expect("start");
        let (tip1, _) = stroke.sample_at(1.0).expect("end");
        assert!(tip1.y > tip0.y + 30.0, "y0={} y1={}", tip0.y, tip1.y);
        assert!((actions[0].entry.0 as f64 - tip0.x as f64).abs() < 1.0);
        assert!((actions[0].exit.0 as f64 - tip1.x as f64).abs() < 1.0);
        // Mid-action the tip rides the middle line, not a straight
        // entry->exit diagonal (whose mid-y would sit between lines).
        let em = evaluate_presenter(&actions, &cfg, 1.6, (1920.0, 1080.0), (0.0, 0.0));
        let line_pitch = 20.0 * 1.55;
        // Line 1 spans y 116..147; padding outset (8px) puts its
        // underline at ~155; line 2's at ~186.
        let first_underline = 100.0 + 16.0 + line_pitch + 8.0;
        assert!(
            (em.y - (first_underline + line_pitch)).abs() < line_pitch * 0.75,
            "tip y={} should sit near line 2",
            em.y
        );
    }

    #[test]
    fn test_presenter_per_action_tool_override_and_switch() {
        // Node default pencil; middle action swaps to highlighter and back.
        let card = test_node("div", Some("card"));
        let rect = KurboRect::new(100.0, 100.0, 300.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("card".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&card];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);
        let mut attrs = HashMap::new();
        attrs.insert("tool".to_string(), serde_json::json!("pencil"));
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "1s", "target": "#card"},
                {"do": "trace", "at": "2s", "duration": "0.6s", "target": "#card", "ink": "highlight", "tool": "highlighter"},
                {"do": "point", "at": "4s", "target": "#card"}
            ]),
        );
        let (_, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(actions.len(), 3);
        assert_eq!(actions[0].tool, "pencil");
        assert_eq!(actions[1].tool, "highlighter");
        assert_eq!(actions[2].tool, "pencil");
        // Unknown per-action tool falls back to the node default.
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "1s", "target": "#card", "tool": "wand"}
            ]),
        );
        let (_, fallback) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(fallback[0].tool, "pencil");

        // Switch timeline: pencil before/at 2s, highlighter after, with a
        // scale-pop peaking exactly on the boundary.
        let (t0, dip0) = tool_switch_at(&actions, "pencil", 1.5);
        assert_eq!(t0, "pencil");
        assert_eq!(dip0, 0.0);
        let (t1, dip1) = tool_switch_at(&actions, "pencil", 2.0);
        assert_eq!(t1, "highlighter");
        assert!((dip1 - 1.0).abs() < 1e-5, "dip={dip1}");
        // Pop decays each side of the boundary.
        let (_, edge) = tool_switch_at(&actions, "pencil", 2.0 + 0.11);
        assert!(edge > 0.0 && edge < 0.5, "edge={edge}");
        let (_, gone) = tool_switch_at(&actions, "pencil", 3.0);
        assert_eq!(gone, 0.0);
        let (t3, _) = tool_switch_at(&actions, "pencil", 4.5);
        assert_eq!(t3, "pencil");
    }

    #[test]
    fn test_presenter_renders_ink_pixels_around_target() {
        let card = test_node("div", Some("card"));
        let rect = KurboRect::new(100.0, 100.0, 300.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("card".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&card];
        let mut attrs = HashMap::new();
        attrs.insert("tool".to_string(), serde_json::json!("pencil"));
        attrs.insert("seed".to_string(), serde_json::json!(7));
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "circle", "at": "0s", "duration": "0.75s", "target": "#card", "padding": 8, "color": "#EF4444"}
            ]),
        );
        let presenter = test_node("presenter", Some("pres"));
        let st = ActiveNodeState {
            node: &presenter,
            local_time: 0.75,
            progress: 0.1,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let mut surface = surfaces::raster_n32_premul((640, 480)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        render_presenter_node(
            canvas,
            Rect::from_wh(640.0, 480.0),
            &attrs,
            None,
            &st,
            Some((0.0, 0.0)),
            Some(&bounds),
            Some(&nodes),
            &fonts,
            &svgs,
            None,
            (640.0, 480.0),
            None,
            30.0,
        );
        // Render target rect for reference (should be empty otherwise).
        let info = skia_safe::ImageInfo::new(
            (640, 480),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let mut buf = vec![0u8; 640 * 480 * 4];
        assert!(surface.read_pixels(&info, &mut buf, 640 * 4, (0, 0)));
        // Count non-zero ink pixels in a band around the target rect.
        let mut hits = 0usize;
        for y in 90..215 {
            for x in 90..315 {
                let i = ((y * 640 + x) * 4) as usize;
                if buf[i + 3] > 16 {
                    hits += 1;
                }
            }
        }
        assert!(hits > 20, "expected ink pixels around target, got {hits}");
        // Determinism: second render identical.
        let mut s2 = surfaces::raster_n32_premul((640, 480)).unwrap();
        s2.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_presenter_node(
            s2.canvas(),
            Rect::from_wh(640.0, 480.0),
            &attrs,
            None,
            &st,
            Some((0.0, 0.0)),
            Some(&bounds),
            Some(&nodes),
            &fonts,
            &svgs,
            None,
            (640.0, 480.0),
            None,
            30.0,
        );
        let mut buf2 = vec![0u8; 640 * 480 * 4];
        assert!(s2.read_pixels(&info, &mut buf2, 640 * 4, (0, 0)));
        assert_eq!(buf, buf2);
    }

    #[test]
    fn test_presenter_travel_scheduling_bounds() {
        // Two points 1000px apart: dt = 0.22+0.35 = 0.57, gap large => travel 0.57s.
        let mut attrs = HashMap::new();
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "0s", "x": 0, "y": 0},
                {"do": "point", "at": "2s", "x": 1000, "y": 0}
            ]),
        );
        let (cfg, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            None,
            None,
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        assert_eq!(actions.len(), 2);
        // Mid-travel (2 - 0.57/2) should be between the points. Fitts easing
        // cubic-bezier(0.22,1,0.36,1) is fast-out, so the midpoint is past
        // halfway — just assert forward progress without arrival.
        let em = evaluate_presenter(&actions, &cfg, 2.0 - 0.285, (1920.0, 1080.0), (0.0, 0.0));
        assert!(em.x > 500.0 && em.x < 1000.0, "x={}", em.x);
        // Clamp check: huge distance still <= 0.75s.
        let mut attrs2 = HashMap::new();
        attrs2.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs2.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "0s", "x": 0, "y": 0},
                {"do": "point", "at": "5s", "x": 5000, "y": 0}
            ]),
        );
        let (cfg2, a2) = resolve_presenter_actions(
            &attrs2,
            None,
            0.0,
            None,
            None,
            (0.0, 0.0),
            (1920.0, 1080.0),
            30.0,
        );
        // dt would be 0.22+1.75=1.97 -> clamped 0.75; travel starts at 4.25.
        let before = evaluate_presenter(&a2, &cfg2, 4.2, (1920.0, 1080.0), (0.0, 0.0));
        assert!((before.x - 0.0).abs() < 1.0, "still holding, x={}", before.x);
        let during = evaluate_presenter(&a2, &cfg2, 4.6, (1920.0, 1080.0), (0.0, 0.0));
        assert!(during.x > 10.0, "traveling, x={}", during.x);
    }

    #[test]
    fn test_presenter_multiline_trace_highlight_paints_translucent_band() {
        let styled: j2v_types::Node = serde_json::from_str(
            r#"{"tag": "rich-code", "content": "line one\nline two\nline three", "attrs": {"fontSize": 20.0}}"#,
        )
        .unwrap();
        let code = j2v_timeline::types::ResolvedNode {
            id: Some("code".to_string()),
            tag: "rich-code".to_string(),
            resolved_start: 0.0,
            resolved_end: 10.0,
            node: styled,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let rect = KurboRect::new(100.0, 100.0, 500.0, 300.0);
        let mut bounds = HashMap::new();
        bounds.insert("code".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&code];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);
        let mut attrs = HashMap::new();
        attrs.insert("tool".to_string(), serde_json::json!("none"));
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "trace", "at": "0s", "duration": "1s", "target": "#code:lines(1..2)", "ink": "highlight", "color": "#FACC15"}
            ]),
        );
        let (_, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            Some(&ctx),
            Some(&bounds),
            (0.0, 0.0),
            (640.0, 480.0),
            30.0,
        );
        assert_eq!(actions.len(), 1);
        assert!(actions[0].is_highlight);
        let stroke = actions[0].stroke.as_ref().expect("multiline highlight stroke");
        assert!(stroke.groups.len() >= 2, "groups={}", stroke.groups.len());

        // Render and verify translucent 18px marker band (alpha < 200, tall band > 10px).
        let presenter = test_node("presenter", Some("pres"));
        let st = ActiveNodeState {
            node: &presenter,
            local_time: 1.0,
            progress: 1.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let mut surface = surfaces::raster_n32_premul((640, 480)).unwrap();
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_presenter_node(
            surface.canvas(),
            Rect::from_wh(640.0, 480.0),
            &attrs,
            None,
            &st,
            Some((0.0, 0.0)),
            Some(&bounds),
            Some(&nodes),
            &fonts,
            &svgs,
            None,
            (640.0, 480.0),
            None,
            30.0,
        );
        let info = skia_safe::ImageInfo::new(
            (640, 480),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let mut buf = vec![0u8; 640 * 480 * 4];
        assert!(surface.read_pixels(&info, &mut buf, 640 * 4, (0, 0)));
        let mut max_alpha = 0u8;
        let mut rows_with_ink = 0usize;
        for y in 90..220 {
            let mut row_hit = false;
            for x in 100..500 {
                let a = buf[((y * 640 + x) * 4 + 3) as usize];
                if a > 16 {
                    row_hit = true;
                }
                if a > max_alpha {
                    max_alpha = a;
                }
            }
            if row_hit {
                rows_with_ink += 1;
            }
        }
        // Translucent band: max alpha ~115 (0.45 * 255), never opaque 255.
        assert!(max_alpha > 60 && max_alpha < 180, "max_alpha={max_alpha}");
        // Two 18px-tall lines span far more rows than two 3.5px strokes.
        assert!(rows_with_ink >= 25, "rows_with_ink={rows_with_ink}");
    }

    #[test]
    fn test_presenter_offset_keeps_stroke_and_tip_in_sync() {
        let card_a = test_node("div", Some("a"));
        let card_b = test_node("div", Some("b"));
        let mut bounds = HashMap::new();
        bounds.insert("a".to_string(), KurboRect::new(100.0, 100.0, 200.0, 180.0));
        bounds.insert("b".to_string(), KurboRect::new(350.0, 100.0, 450.0, 180.0));
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&j2v_timeline::types::ResolvedNode> = vec![&card_a, &card_b];
        let ctx = ctx_for(&nodes, &bounds, &fonts, &svgs);

        for verb in ["circle", "box", "underline", "bracket", "cross", "connect", "trace"] {
            let mut attrs = HashMap::new();
            attrs.insert("humanize".to_string(), serde_json::json!(0.0));
            let action = if verb == "connect" {
                serde_json::json!({
                    "do": "connect", "at": "0s", "duration": "0.8s",
                    "from": "#a", "to": "#b", "offset": [24.0, -16.0]
                })
            } else if verb == "trace" {
                serde_json::json!({
                    "do": "trace", "at": "0s", "duration": "0.8s",
                    "target": "#a", "ink": "underline", "offsetX": 24.0, "offsetY": -16.0
                })
            } else {
                serde_json::json!({
                    "do": verb, "at": "0s", "duration": "0.8s",
                    "target": "#a", "offset": [24.0, -16.0]
                })
            };
            attrs.insert("actions".to_string(), serde_json::json!([action]));
            let (cfg, actions) = resolve_presenter_actions(
                &attrs,
                None,
                0.0,
                Some(&ctx),
                Some(&bounds),
                (10.0, 5.0),
                (1920.0, 1080.0),
                30.0,
            );
            let a = &actions[0];
            let stroke = a.stroke.as_ref().expect("stroke must exist");
            let (tip0, _) = stroke.sample_at(0.0).expect("start sample");
            let (tip_mid, _) = stroke.sample_at(0.5).expect("mid sample");
            let (tip1, _) = stroke.sample_at(1.0).expect("end sample");
            if !matches!(verb, "connect" | "trace") {
                assert!(
                    (tip0.x - a.entry.0).abs() < 0.75 && (tip0.y - a.entry.1).abs() < 0.75,
                    "{verb}: tip0 ({}, {}) != entry ({}, {})",
                    tip0.x,
                    tip0.y,
                    a.entry.0,
                    a.entry.1
                );
                assert!(
                    (tip1.x - a.exit.0).abs() < 0.75 && (tip1.y - a.exit.1).abs() < 0.75,
                    "{verb}: tip1 ({}, {}) != exit ({}, {})",
                    tip1.x,
                    tip1.y,
                    a.exit.0,
                    a.exit.1
                );
            }
            let ev_start = evaluate_presenter(&actions, &cfg, 0.0, (1920.0, 1080.0), (10.0, 5.0));
            assert!(
                (ev_start.x as f32 - tip0.x).abs() < 0.75
                    && (ev_start.y as f32 - tip0.y).abs() < 0.75,
                "{verb}: pointer snapped at start"
            );
            let ev_mid = evaluate_presenter(&actions, &cfg, 0.4, (1920.0, 1080.0), (10.0, 5.0));
            assert!(
                (ev_mid.x as f32 - tip_mid.x).abs() < 0.75
                    && (ev_mid.y as f32 - tip_mid.y).abs() < 0.75,
                "{verb}: mid-action pointer ({}, {}) != stroke ({}, {})",
                ev_mid.x,
                ev_mid.y,
                tip_mid.x,
                tip_mid.y
            );

            // Verify stroke itself shifted by (24, -16) relative to un-offset action.
            let mut no_off_action = action.clone();
            if let Some(obj) = no_off_action.as_object_mut() {
                obj.remove("offset");
                obj.remove("offsetX");
                obj.remove("offsetY");
            }
            let mut no_off_attrs = attrs.clone();
            no_off_attrs.insert("actions".to_string(), serde_json::json!([no_off_action]));
            let (_, base_actions) = resolve_presenter_actions(
                &no_off_attrs,
                None,
                0.0,
                Some(&ctx),
                Some(&bounds),
                (10.0, 5.0),
                (1920.0, 1080.0),
                30.0,
            );
            let (base_mid, _) = base_actions[0]
                .stroke
                .as_ref()
                .unwrap()
                .sample_at(0.5)
                .unwrap();
            assert!(
                ((tip_mid.x - base_mid.x) - 24.0).abs() < 0.5
                    && ((tip_mid.y - base_mid.y) - (-16.0)).abs() < 0.5,
                "{verb}: stroke shift ({}, {}) != (24, -16)",
                tip_mid.x - base_mid.x,
                tip_mid.y - base_mid.y
            );
        }
    }

    #[test]
    fn test_presenter_frame_unit_uses_project_fps() {
        let mut attrs = HashMap::new();
        attrs.insert("autoHide".to_string(), serde_json::json!("30f"));
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "point", "at": "60f", "duration": "30f", "fadeAfter": "15f", "x": 100, "y": 100}
            ]),
        );
        let (cfg, actions) = resolve_presenter_actions(
            &attrs,
            None,
            0.0,
            None,
            None,
            (0.0, 0.0),
            (1920.0, 1080.0),
            60.0,
        );
        assert!((cfg.auto_hide.unwrap() - 0.5).abs() < 1e-6);
        assert!((actions[0].at_local - 1.0).abs() < 1e-6);
        assert!((actions[0].duration - 0.5).abs() < 1e-6);
        assert!((actions[0].fade_after.unwrap() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn test_presenter_cache_key_hashes_non_table_children_and_flags_scrolling_code() {
        let mut child1 = test_node("p", Some("label"));
        child1.node.content = Some("Before".to_string());
        let mut card1 = test_node("div", Some("card"));
        card1.children = vec![child1];

        let mut child2 = test_node("p", Some("label"));
        child2.node.content = Some("After".to_string());
        let mut card2 = test_node("div", Some("card"));
        card2.children = vec![child2];

        let mut bounds = HashMap::new();
        bounds.insert("card".to_string(), KurboRect::new(0.0, 0.0, 300.0, 120.0));
        let mut attrs = HashMap::new();
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([{"do": "circle", "at": "0s", "target": "#card"}]),
        );
        let empty_times = HashMap::new();
        let (k1, bypass1) = hash_presenter_cache_key(
            &attrs,
            &empty_times,
            0.0,
            &[&card1],
            &bounds,
            (0.0, 0.0),
            (1920.0, 1080.0),
            None,
            30.0,
        );
        let (k2, bypass2) = hash_presenter_cache_key(
            &attrs,
            &empty_times,
            0.0,
            &[&card2],
            &bounds,
            (0.0, 0.0),
            (1920.0, 1080.0),
            None,
            30.0,
        );
        assert!(!bypass1 && !bypass2);
        assert_ne!(k1, k2, "mutating child content inside a div must invalidate presenter cache");

        // Scrolling code target must set bypass_cache = true so it doesn't thrash the LRU cache.
        let mut code = test_node("rich-code", Some("code"));
        code.node
            .attrs
            .insert("scrollFrom".to_string(), serde_json::json!(1));
        code.node
            .attrs
            .insert("scrollTo".to_string(), serde_json::json!(40));
        let mut code_attrs = HashMap::new();
        code_attrs.insert(
            "actions".to_string(),
            serde_json::json!([{"do": "trace", "at": "0s", "target": "#code:line(5)"}]),
        );
        let (_, bypass_scroll) = hash_presenter_cache_key(
            &code_attrs,
            &empty_times,
            0.0,
            &[&code],
            &bounds,
            (0.0, 0.0),
            (1920.0, 1080.0),
            None,
            30.0,
        );
        assert!(bypass_scroll, "scrolling code target must bypass presenter action cache");
    }
}
