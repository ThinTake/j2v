//! Animated hand-drawn text annotations (`<mark annotate="...">`).
//!
//! Ports the ideas of two JavaScript libraries to Skia frame rendering:
//!
//! - [marker-highlight](https://github.com/Robincodes-Sandbox/marker-highlight):
//!   canvas overlay per `<mark>`, wavy highlighter bands (`amplitude` /
//!   `wavelength`), hand-drawn circles (`curve` / `loops` / `wobble`),
//!   progressive `step(from, to)` reveals, sequential multi-line animation.
//! - [svelte-annotate](https://github.com/matiadev/svelte-annotate): a shared
//!   **clock** where each mark takes a window
//!   `progress = clamp((value - at) / span)` with easing, geometry as ordered
//!   stroke **groups** (cross = two diagonals, bracket = one group per side)
//!   swept in order, highlight fills revealed with a wipe, deterministic
//!   `seed` so repaints don't reshuffle, `roughness` (`0` = straight).
//!
//! J2V mapping:
//!
//! - The shared clock is the text node's `local_time` (seconds since the node
//!   became active). Node-level `triggerBy` positions the text node on the
//!   timeline; per-mark `annotate-at` / `annotate-duration` are offsets within
//!   the node — the equivalent of svelte's `at` / `span` windows.
//! - Geometry is generated procedurally per frame from a seeded PRNG
//!   ([`crate::particles_node::Mulberry32`]), so points are identical on every
//!   frame and only the revealed prefix grows — no canvas/DOM retained mode,
//!   no scripting in the paint path (progress is a pure function of time).
//! - Strokes reveal by drawing a prefix of the polyline points (the
//!   marker-highlight `step()` approach); highlight bands reveal by closing a
//!   prefix of the wavy band polygon (a pen wipe with a wavy leading edge).

use std::collections::HashMap;

use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, Rect};

use crate::particles_node::Mulberry32;

/// The seven svelte-annotate mark types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnnotationType {
    Highlight,
    Underline,
    StrikeThrough,
    Box,
    Circle,
    CrossedOff,
    Bracket,
}

/// Which sides a [`AnnotationType::Bracket`] draws, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BracketSide {
    Left,
    Right,
    Top,
    Bottom,
}

/// Full annotation spec for one `<mark>` range.
///
/// `color` is `None` until resolved: highlight fills default to the mark pill
/// background, strokes default to the span text color (`currentColor`).
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationSpec {
    pub kind: AnnotationType,
    /// `false` (`annotate="none"`) forces the static pill: it also blocks a
    /// node-level default from applying to this mark.
    pub enabled: bool,
    pub color: Option<Color4f>,
    /// Stroke width in px; `None` scales from the paragraph font size.
    pub stroke_width: Option<f32>,
    /// Hand-drawn wobble; `0` is straight. Default `1.6` (svelte parity).
    pub roughness: f32,
    /// Fixed seed so repaints don't reshuffle. Default `7` (svelte parity).
    pub seed: u64,
    /// Gap around the text in px; `None` uses the kind default (5, 12 for
    /// brackets — svelte parity).
    pub padding: Option<f32>,
    /// Stroke passes; later passes draw once earlier ones finish, with a tiny
    /// deterministic offset so overlaps feel hand-inked. Default `2`.
    pub iterations: usize,
    /// Circle roundness: `0` = rectangular, `1` = ellipse. Default `0.5`.
    pub curve: f32,
    /// Bracket sides, in draw order. Default `[Right]`.
    pub brackets: Vec<BracketSide>,
    /// Line types only: one mark per line instead of one box around all
    /// lines. Default `false`.
    pub multiline: bool,
    /// Clock value (node-local seconds) where the draw starts. Default `0`.
    pub at: f32,
    /// Clock seconds the draw takes. Default `1.0`.
    pub duration: f32,
    /// Easing over the window. Default `EaseInOutQuad` (svelte parity).
    pub easing: j2v_animation::easing::Easing,
    /// Draw right-to-left (wipe side / stroke direction). Default `false`.
    pub rtl: bool,
    /// `true` when the mark named its own type (`annotate="circle"`). A mark
    /// with only timing attrs (`annotate-at="…"`) inherits the node default
    /// kind but keeps its own timing. Parse-internal; `false` by default.
    pub kind_explicit: bool,
    /// `true` when `annotate-at` / `annotate-delay` was given.
    pub at_explicit: bool,
    /// `true` when `annotate-duration` / `annotate-span` was given.
    pub duration_explicit: bool,
    /// `true` when `annotate-easing` was given.
    pub easing_explicit: bool,
}

impl Default for AnnotationSpec {
    fn default() -> Self {
        Self {
            kind: AnnotationType::Highlight,
            enabled: true,
            color: None,
            stroke_width: None,
            roughness: 1.6,
            seed: 7,
            padding: None,
            iterations: 2,
            curve: 0.5,
            brackets: vec![BracketSide::Right],
            multiline: false,
            at: 0.0,
            duration: 1.0,
            easing: j2v_animation::easing::Easing::EaseInOutQuad,
            rtl: false,
            kind_explicit: false,
            at_explicit: false,
            duration_explicit: false,
            easing_explicit: false,
        }
    }
}

impl AnnotationSpec {
    /// Gap around the text for this kind.
    pub fn resolved_padding(&self) -> f32 {
        if let Some(p) = self.padding {
            return p.max(0.0);
        }
        match self.kind {
            AnnotationType::Bracket => 12.0,
            _ => 5.0,
        }
    }

    /// Stroke width for this paragraph font size.
    pub fn resolved_stroke_width(&self, font_size: f32) -> f32 {
        if let Some(w) = self.stroke_width {
            return w.max(0.5);
        }
        (font_size * 0.075).clamp(2.0, 6.0)
    }

    /// `true` for the three horizontal line types.
    pub fn is_line_type(&self) -> bool {
        matches!(
            self.kind,
            AnnotationType::Highlight | AnnotationType::Underline | AnnotationType::StrikeThrough
        )
    }
}

/// Clock window: svelte's `windowProgress(value, at, span)` in node-local
/// seconds. `duration <= 0` pops in once `clock` reaches `at`.
pub fn annotation_progress(clock: f32, at: f32, duration: f32) -> f32 {
    if !clock.is_finite() {
        return 1.0;
    }
    if duration <= 0.0 {
        return if clock >= at { 1.0 } else { 0.0 };
    }
    ((clock - at) / duration).clamp(0.0, 1.0)
}

/// Eased window progress for a spec at a node-local clock.
pub fn eased_annotation_progress(spec: &AnnotationSpec, clock: f32) -> f32 {
    spec.easing
        .evaluate(annotation_progress(clock, spec.at, spec.duration))
}

// ---------------------------------------------------------------------------
// Spec parsing
// ---------------------------------------------------------------------------

/// Extracts a `key=value` attribute from inline tag source (`<mark ...>`).
/// Values may be `"quoted"`, `'quoted'`, or bare (terminated by whitespace).
fn tag_attr_value(raw_tag: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=");
    let idx = raw_tag.find(&needle)?;
    let after = raw_tag[idx + needle.len()..].trim_start();
    let first = after.chars().next()?;
    if first == '"' || first == '\'' {
        let inner = &after[1..];
        let end = inner.find(first)?;
        Some(inner[..end].to_string())
    } else {
        let end = after.find(char::is_whitespace).unwrap_or(after.len());
        let v = after[..end].trim_end_matches(['>', '/']).to_string();
        if v.is_empty() { None } else { Some(v) }
    }
}

/// Parses `annotate="circle"` / `annotate-type="circle"` into a kind.
/// Unknown kinds return `None` (caller falls back to the static pill).
pub fn parse_annotation_kind(s: &str) -> Option<AnnotationType> {
    match s.trim().to_ascii_lowercase().as_str() {
        "highlight" | "mark" | "marker" => Some(AnnotationType::Highlight),
        "underline" | "under" => Some(AnnotationType::Underline),
        "strike" | "strikethrough" | "strike-through" | "linethrough" | "line-through" => {
            Some(AnnotationType::StrikeThrough)
        }
        "box" | "rect" | "rectangle" | "sketchout" | "sketch" => Some(AnnotationType::Box),
        "circle" | "ellipse" | "oval" => Some(AnnotationType::Circle),
        "cross" | "crossoff" | "crossedoff" | "crossed-off" | "x" => {
            Some(AnnotationType::CrossedOff)
        }
        "bracket" | "brackets" => Some(AnnotationType::Bracket),
        _ => None,
    }
}

fn parse_bracket_side(s: &str) -> Option<BracketSide> {
    match s.trim().to_ascii_lowercase().as_str() {
        "left" | "l" => Some(BracketSide::Left),
        "right" | "r" => Some(BracketSide::Right),
        "top" | "t" => Some(BracketSide::Top),
        "bottom" | "b" | "bot" => Some(BracketSide::Bottom),
        _ => None,
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" => Some(true),
        "false" | "0" | "no" => Some(false),
        _ => None,
    }
}

fn parse_secs(s: &str) -> Option<f32> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    Some(j2v_animation::interpolate::parse_time_secs(t, 30.0))
}

/// Applies one `annotate-*` field (key without the prefix, lowercased,
/// hyphens/underscores stripped) to a spec under construction.
fn apply_field(spec: &mut AnnotationSpec, key: &str, value: &str) {
    let k = key.to_ascii_lowercase().replace(['-', '_'], "");
    match k.as_str() {
        "type" | "kind" | "mode" => {
            spec.kind_explicit = true;
            let t = value.trim().to_ascii_lowercase();
            if ["none", "off", "static", "no"].contains(&t.as_str()) {
                spec.enabled = false;
            } else if let Some(kind) = parse_annotation_kind(value) {
                spec.kind = kind;
                spec.enabled = true;
            } else {
                // Unknown type: opt out (static pill) rather than silently
                // inheriting, so typos are visible instead of masked.
                spec.enabled = false;
            }
        }
        "color" => {
            if let Some(c) = j2v_types::values::Color::parse(value.trim()) {
                spec.color = Some(Color4f::new(c.r, c.g, c.b, c.a));
            }
        }
        "strokewidth" | "width" | "thickness" => {
            let v = value.trim().trim_end_matches("px");
            if let Ok(w) = v.parse::<f32>() {
                spec.stroke_width = Some(w);
            }
        }
        "roughness" | "wobble" => {
            if let Ok(r) = value.trim().parse::<f32>() {
                spec.roughness = r.max(0.0);
            }
        }
        "seed" => {
            if let Ok(s) = value.trim().parse::<u64>() {
                spec.seed = s;
            }
        }
        "padding" | "pad" => {
            let v = value.trim().trim_end_matches("px");
            if let Ok(p) = v.parse::<f32>() {
                spec.padding = Some(p);
            }
        }
        "iterations" | "passes" => {
            if let Ok(n) = value.trim().parse::<usize>() {
                spec.iterations = n.clamp(1, 8);
            }
        }
        "curve" => {
            if let Ok(c) = value.trim().parse::<f32>() {
                spec.curve = c.clamp(0.0, 1.0);
            }
        }
        "brackets" | "bracket" | "sides" | "side" => {
            let sides: Vec<BracketSide> = value
                .split(|c| c == ',' || c == ' ' || c == '|')
                .filter_map(parse_bracket_side)
                .collect();
            if !sides.is_empty() {
                spec.brackets = sides;
            }
        }
        "multiline" | "multilinepass" => {
            if let Some(b) = parse_bool(value) {
                spec.multiline = b;
            }
        }
        "at" | "start" | "delay" => {
            spec.at_explicit = true;
            if let Ok(extra) = value.trim().parse::<f32>() {
                // Bare numbers compose: `annotate-delay="0.5"` shifts `at`.
                if k.as_str() == "delay" {
                    spec.at += extra;
                } else {
                    spec.at = extra;
                }
            } else if let Some(t) = parse_secs(value) {
                if k.as_str() == "delay" {
                    spec.at += t;
                } else {
                    spec.at = t;
                }
            }
        }
        "duration" | "span" | "speed" | "animationspeed" => {
            spec.duration_explicit = true;
            if let Some(t) = parse_secs(value) {
                spec.duration = t.max(0.0);
            }
        }
        "easing" | "ease" => {
            spec.easing_explicit = true;
            spec.easing = j2v_animation::easing::Easing::parse(value);
        }
        "rtl" | "righttoleft" => {
            if let Some(b) = parse_bool(value) {
                spec.rtl = b;
            }
        }
        _ => {}
    }
}

/// Parses per-mark annotation attrs from `<mark ...>` tag source.
///
/// Recognized: bare `annotate` (defaults to highlight), `annotate="type"`,
/// `annotate-type="..."`, plus `annotate-color/at/duration/span/delay/`
/// `roughness/seed/stroke-width/padding/iterations/curve/brackets/`
/// `multiline/easing/rtl`. Returns `None` when the tag carries no `annotate`
/// attribute at all (the mark inherits the node default, if any).
/// `annotate="none"` (or an unknown type) yields a disabled spec: the mark
/// keeps the static pill and does NOT inherit the node default.
///
/// A mark with only timing attrs (`annotate-at="…"`) opts in with an
/// unspecified kind (`kind_explicit == false`): it inherits the node default
/// kind/style but keeps its own timing (see the merge in `parse_segments`).
pub fn parse_mark_annotation(raw_tag: &str) -> Option<AnnotationSpec> {
    if !raw_tag.to_ascii_lowercase().contains("annotate") {
        return None;
    }

    let mut spec = AnnotationSpec::default();
    // `annotate="circle"` doubles as the type shorthand.
    if let Some(v) = tag_attr_value(raw_tag, "annotate-type")
        .or_else(|| tag_attr_value(raw_tag, "annotate-kind"))
        .or_else(|| tag_attr_value(raw_tag, "annotate-mode"))
        .or_else(|| tag_attr_value(raw_tag, "annotate"))
    {
        // A bare `annotate` (no `=`) yields no value but still enables.
        if !v.trim().is_empty() {
            apply_field(&mut spec, "type", &v);
        }
    }

    // All remaining `annotate-*` fields.
    let mut search = raw_tag;
    while let Some(idx) = search.find("annotate-") {
        let rest = &search[idx + "annotate-".len()..];
        let key_end = rest
            .find(|c: char| c == '=' || c == '"' || c == '\'' || c.is_whitespace())
            .unwrap_or(rest.len());
        let key = rest[..key_end].to_string();
        if let Some(v) = tag_attr_value(&search[idx..], &format!("annotate-{key}")) {
            apply_field(&mut spec, &key, &v);
        }
        search = &search[idx + "annotate-".len()..];
        if search.is_empty() {
            break;
        }
    }
    Some(spec)
}

/// Parses node-level annotation defaults from text-node attrs (camelCase,
/// mirroring `wordHighlight` / `highlightColor`):
/// `annotate`, `annotateType`, `annotateColor`, `annotateAt`,
/// `annotateDuration` / `annotateSpan`, `annotateDelay`, `annotateRoughness`,
/// `annotateSeed`, `annotateStrokeWidth`, `annotatePadding`,
/// `annotateIterations`, `annotateCurve`, `annotateBrackets`,
/// `annotateMultiline`, `annotateEasing`, `annotateRtl`.
///
/// Marks with their own `annotate` attrs win; other marks inherit this.
pub fn parse_node_annotation(attrs: &HashMap<String, serde_json::Value>) -> Option<AnnotationSpec> {
    let raw = |k: &str| {
        attrs.get(k).and_then(|v| {
            if let Some(s) = v.as_str() {
                Some(s.to_string())
            } else if let Some(f) = v.as_f64() {
                Some(f.to_string())
            } else if let Some(b) = v.as_bool() {
                Some(b.to_string())
            } else {
                None
            }
        })
    };
    let has = raw("annotate").is_some() || raw("annotateType").is_some();
    if !has {
        return None;
    }
    // `"annotate": true` enables with the default highlight kind.
    let type_val = raw("annotate")
        .or_else(|| raw("annotateType"))
        .filter(|s| s != "true");
    let mut spec = AnnotationSpec::default();
    let pairs: Vec<(String, String)> = [
        ("type", type_val),
        ("color", raw("annotateColor")),
        ("strokewidth", raw("annotateStrokeWidth")),
        ("roughness", raw("annotateRoughness")),
        ("seed", raw("annotateSeed")),
        ("padding", raw("annotatePadding")),
        ("iterations", raw("annotateIterations")),
        ("curve", raw("annotateCurve")),
        ("brackets", raw("annotateBrackets")),
        ("multiline", raw("annotateMultiline")),
        ("at", raw("annotateAt")),
        ("duration", raw("annotateDuration").or_else(|| raw("annotateSpan"))),
        ("delay", raw("annotateDelay")),
        ("easing", raw("annotateEasing")),
        ("rtl", raw("annotateRtl")),
    ]
    .into_iter()
    .filter_map(|(k, v)| v.map(|v| (k.to_string(), v)))
    .collect();
    for (k, v) in &pairs {
        apply_field(&mut spec, k, v);
    }
    Some(spec)
}

// ---------------------------------------------------------------------------
// Geometry: seeded polylines, revealed by prefix (marker-highlight `step()`)
// ---------------------------------------------------------------------------

/// Number of drawn points for a partial polyline reveal.
pub fn prefix_count(total: usize, progress: f32) -> usize {
    if total == 0 || progress <= 0.0 {
        return 0;
    }
    if progress >= 1.0 {
        return total;
    }
    (1 + ((total - 1) as f32 * progress).floor() as usize).min(total)
}

/// Builds a Skia path through the first `count` points.
fn path_through(points: &[Point], count: usize) -> Option<skia_safe::Path> {
    let n = count.min(points.len());
    if n < 2 {
        return None;
    }
    let mut b = skia_safe::PathBuilder::new();
    b.move_to(points[0]);
    for p in &points[1..n] {
        b.line_to(*p);
    }
    Some(b.detach())
}

fn stroke_paint(color: Color4f, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint.set_stroke_cap(skia_safe::paint::Cap::Round);
    paint.set_stroke_join(skia_safe::paint::Join::Round);
    paint.set_color(color.to_color());
    paint
}

fn fill_paint(color: Color4f) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Fill);
    paint.set_color(color.to_color());
    paint
}

/// Wavy horizontal centerline across `[x0, x1]` at height `y`.
/// `waves` counts sine periods; `amp` scales with roughness (`0` = straight).
fn wavy_line(
    x0: f32,
    x1: f32,
    y: f32,
    waves: f32,
    amp: f32,
    seed_phase: f32,
    rng: &mut Mulberry32,
) -> Vec<Point> {
    let len = (x1 - x0).max(1.0);
    let n = ((len / 8.0).clamp(8.0, 120.0)) as usize;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let x = x0 + t * len;
        let sine = (t * waves * std::f32::consts::TAU + seed_phase).sin() * amp;
        let jit = (rng.next_f32() - 0.5) * amp * 0.7;
        pts.push(Point::new(x, y + sine + jit));
    }
    pts
}

/// Subdivided straight segment with perpendicular jitter.
fn jittered_segment(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    roughness: f32,
    rng: &mut Mulberry32,
) -> Vec<Point> {
    let len = ((x1 - x0).hypot(y1 - y0)).max(1.0);
    let n = ((len / 10.0).clamp(2.0, 60.0)) as usize;
    let dx = x1 - x0;
    let dy = y1 - y0;
    let inv = 1.0 / len;
    // Unit perpendicular.
    let px = -dy * inv;
    let py = dx * inv;
    let mut pts = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let off = (rng.next_f32() - 0.5) * roughness * 1.6;
        // Pin endpoints so joined sides meet.
        let off = if i == 0 || i == n { 0.0 } else { off };
        pts.push(Point::new(x0 + dx * t + px * off, y0 + dy * t + py * off));
    }
    pts
}

/// Closed jittered rectangle loop starting/ending at the top-left.
fn rect_loop(r: Rect, roughness: f32, rng: &mut Mulberry32) -> Vec<Point> {
    let mut pts = jittered_segment(r.left(), r.top(), r.right(), r.top(), roughness, rng);
    pts.extend(
        jittered_segment(r.right(), r.top(), r.right(), r.bottom(), roughness, rng)
            .into_iter()
            .skip(1),
    );
    pts.extend(
        jittered_segment(r.right(), r.bottom(), r.left(), r.bottom(), roughness, rng)
            .into_iter()
            .skip(1),
    );
    pts.extend(
        jittered_segment(r.left(), r.bottom(), r.left(), r.top(), roughness, rng)
            .into_iter()
            .skip(1),
    );
    pts
}

/// Closed superellipse loop (marker-highlight `curve`: `0` = rectangular,
/// `1` = ellipse), starting at angle PI (left-middle), clockwise.
fn superellipse_loop(r: Rect, curve: f32, roughness: f32, rng: &mut Mulberry32) -> Vec<Point> {
    let cx = r.center_x();
    let cy = r.center_y();
    let rx = r.width() * 0.5;
    let ry = r.height() * 0.5;
    let n_exp = 2.0 + (1.0 - curve.clamp(0.0, 1.0)) * 6.0;
    let inv = 2.0 / n_exp;
    let count = 96usize;
    let mut pts = Vec::with_capacity(count + 1);
    for i in 0..=count {
        let th = std::f32::consts::PI + i as f32 / count as f32 * std::f32::consts::TAU;
        let (s, c) = th.sin_cos();
        let x = cx + rx * sgn_powf(c, inv);
        let y = cy + ry * sgn_powf(s, inv);
        let jit = (rng.next_f32() - 0.5) * roughness * 1.6;
        let jit2 = (rng.next_f32() - 0.5) * roughness * 1.6;
        let pin = i == 0 || i == count;
        pts.push(Point::new(
            x + if pin { 0.0 } else { jit },
            y + if pin { 0.0 } else { jit2 },
        ));
    }
    pts
}

fn sgn_powf(v: f32, e: f32) -> f32 {
    v.signum() * v.abs().powf(e)
}

/// One bracket side as an open polyline with inward ticks (`BRACKET_TICK`).
fn bracket_side_points(side: BracketSide, r: Rect, roughness: f32, rng: &mut Mulberry32) -> Vec<Point> {
    const TICK: f32 = 10.0;
    let (x0, y0, x1, y1) = (r.left(), r.top(), r.right(), r.bottom());
    let corners: [(f32, f32); 4] = match side {
        BracketSide::Right => [(x1 - TICK, y0), (x1, y0), (x1, y1), (x1 - TICK, y1)],
        BracketSide::Left => [(x0 + TICK, y0), (x0, y0), (x0, y1), (x0 + TICK, y1)],
        BracketSide::Top => [(x0, y0 + TICK), (x0, y0), (x1, y0), (x1, y0 + TICK)],
        BracketSide::Bottom => [(x0, y1 - TICK), (x0, y1), (x1, y1), (x1, y1 - TICK)],
    };
    let mut pts = Vec::new();
    for w in corners.windows(2) {
        let seg = jittered_segment(w[0].0, w[0].1, w[1].0, w[1].1, roughness, rng);
        if pts.is_empty() {
            pts.extend(seg);
        } else {
            pts.extend(seg.into_iter().skip(1));
        }
    }
    pts
}

/// Union bounding box of line boxes.
fn union_box(boxes: &[Rect]) -> Option<Rect> {
    if boxes.is_empty() {
        return None;
    }
    let mut l = f32::INFINITY;
    let mut t = f32::INFINITY;
    let mut r = f32::NEG_INFINITY;
    let mut b = f32::NEG_INFINITY;
    for bx in boxes {
        if bx.width() <= 0.0 || bx.height() <= 0.0 {
            continue;
        }
        l = l.min(bx.left());
        t = t.min(bx.top());
        r = r.max(bx.right());
        b = b.max(bx.bottom());
    }
    if l > r || t > b {
        return None;
    }
    Some(Rect::from_ltrb(l, t, r, b))
}

/// Per-line sequential progress (svelte group sweep): line `i` of `n` draws
/// while the global progress crosses its slice.
fn slice_progress(progress: f32, index: usize, total: usize) -> f32 {
    if total <= 1 {
        return progress.clamp(0.0, 1.0);
    }
    (progress.clamp(0.0, 1.0) * total as f32 - index as f32).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------------------
// Paint
// ---------------------------------------------------------------------------

/// Paints one annotation over already-measured line `boxes` (paragraph
/// coordinates + `origin` applied by the caller via canvas translate — here
/// boxes are absolute canvas coordinates).
///
/// `pill_color` is the mark background (highlight default), `text_color` the
/// span text color (stroke default, `currentColor`). `progress` is the eased
/// window progress; `<= 0` draws nothing.
pub fn paint_annotation(
    canvas: &Canvas,
    boxes: &[Rect],
    spec: &AnnotationSpec,
    progress: f32,
    font_size: f32,
    pill_color: Color4f,
    text_color: Color4f,
) {
    if progress <= 0.0 || boxes.is_empty() {
        return;
    }
    let color = spec.color.unwrap_or(if spec.kind == AnnotationType::Highlight {
        pill_color
    } else {
        text_color
    });
    let pad = spec.resolved_padding();
    let stroke_w = spec.resolved_stroke_width(font_size);

    // Targets: per-line for multiline line-types, else one union box.
    let single: Rect;
    let targets: Vec<Rect> = if spec.multiline && spec.is_line_type() {
        boxes
            .iter()
            .filter(|b| b.width() > 0.0 && b.height() > 0.0)
            .map(|b| Rect::from_ltrb(b.left() - pad, b.top(), b.right() + pad, b.bottom()))
            .collect()
    } else {
        match union_box(boxes) {
            Some(u) => {
                single = Rect::from_ltrb(
                    u.left() - pad,
                    u.top() - pad * 0.5,
                    u.right() + pad,
                    u.bottom() + pad * 0.5,
                );
                vec![single]
            }
            None => return,
        }
    };
    if targets.is_empty() {
        return;
    }

    match spec.kind {
        AnnotationType::Highlight => {
            for (i, t) in targets.iter().enumerate() {
                let p = slice_progress(progress, i, targets.len());
                if p <= 0.0 {
                    continue;
                }
                draw_highlight_band(canvas, *t, spec, p, color, font_size);
            }
        }
        AnnotationType::Underline | AnnotationType::StrikeThrough => {
            let is_under = spec.kind == AnnotationType::Underline;
            for (i, t) in targets.iter().enumerate() {
                let p = slice_progress(progress, i, targets.len());
                if p <= 0.0 {
                    continue;
                }
                let y = if is_under {
                    t.bottom() + (font_size * 0.12).clamp(3.0, 8.0) - pad * 0.5
                } else {
                    t.top() + (t.height() - pad) * 0.5
                };
                draw_wavy_stroke(canvas, t.left(), t.right(), y, spec, p, color, stroke_w, font_size);
            }
        }
        AnnotationType::Box => {
            draw_groups(canvas, spec, progress, color, stroke_w, |r, roughness, rng| {
                vec![rect_loop(r, roughness, rng)]
            }, &targets);
        }
        AnnotationType::Circle => {
            let curve = spec.curve;
            draw_groups(canvas, spec, progress, color, stroke_w, |r, roughness, rng| {
                vec![superellipse_loop(r, curve, roughness, rng)]
            }, &targets);
        }
        AnnotationType::CrossedOff => {
            draw_groups(canvas, spec, progress, color, stroke_w, |r, roughness, rng| {
                vec![
                    jittered_segment(r.left(), r.top(), r.right(), r.bottom(), roughness, rng),
                    jittered_segment(r.right(), r.top(), r.left(), r.bottom(), roughness, rng),
                ]
            }, &targets);
        }
        AnnotationType::Bracket => {
            let sides = spec.brackets.clone();
            draw_groups(canvas, spec, progress, color, stroke_w, |r, roughness, rng| {
                sides
                    .iter()
                    .map(|s| bracket_side_points(*s, r, roughness, rng))
                    .collect()
            }, &targets);
        }
    }
}

/// Stroke groups drawn in order (svelte `applyStrokeProgress`): each pass and
/// group takes a slice of the global progress; later passes get a tiny
/// deterministic offset so overlaps feel hand-inked.
fn draw_groups(
    canvas: &Canvas,
    spec: &AnnotationSpec,
    progress: f32,
    color: Color4f,
    stroke_w: f32,
    build: impl Fn(Rect, f32, &mut Mulberry32) -> Vec<Vec<Point>>,
    targets: &[Rect],
) {
    // Non-multiline shapes always have exactly one target (union box).
    let target = match targets.first() {
        Some(t) => *t,
        None => return,
    };
    let passes = spec.iterations.max(1);
    let groups_per_pass = match spec.kind {
        AnnotationType::CrossedOff => 2,
        AnnotationType::Bracket => spec.brackets.len().max(1),
        _ => 1,
    };
    let total = (passes * groups_per_pass) as f32;
    for pass in 0..passes {
        let mut rng = Mulberry32::new(spec.seed as u32 + pass as u32 * 7919);
        let mut groups = build(target, spec.roughness, &mut rng);
        if spec.rtl {
            for g in groups.iter_mut() {
                g.reverse();
            }
        }
        for (g, pts) in groups.into_iter().enumerate() {
            let seq = (pass * groups_per_pass + g) as f32;
            let pp = (progress * total - seq).clamp(0.0, 1.0);
            if pp <= 0.0 {
                continue;
            }
            // Later passes shift a hair so re-strokes read as hand ink.
            let off = pass as f32 * 1.2;
            let shifted: Vec<Point> = if off > 0.0 {
                pts.iter().map(|p| Point::new(p.x + off, p.y + off)).collect()
            } else {
                pts
            };
            let count = prefix_count(shifted.len(), pp);
            if let Some(path) = path_through(&shifted, count) {
                canvas.draw_path(&path, &stroke_paint(color, stroke_w));
            }
        }
    }
}

/// Wavy horizontal stroke revealed left-to-right (or right-to-left).
fn draw_wavy_stroke(
    canvas: &Canvas,
    x0: f32,
    x1: f32,
    y: f32,
    spec: &AnnotationSpec,
    progress: f32,
    color: Color4f,
    stroke_w: f32,
    font_size: f32,
) {
    let passes = spec.iterations.max(1);
    let total = passes as f32;
    let waves = ((x1 - x0) / 110.0).clamp(1.0, 8.0);
    let amp = spec.roughness * 1.4;
    for pass in 0..passes {
        let pp = (progress * total - pass as f32).clamp(0.0, 1.0);
        if pp <= 0.0 {
            continue;
        }
        let mut rng = Mulberry32::new(spec.seed as u32 + pass as u32 * 104729 + 11);
        let phase = rng.next_f32() * std::f32::consts::TAU;
        let off = pass as f32 * 1.5;
        let mut pts = wavy_line(x0, x1, y + off, waves, amp, phase, &mut rng);
        if spec.rtl {
            pts.reverse();
        }
        let count = prefix_count(pts.len(), pp);
        if let Some(path) = path_through(&pts, count) {
            // Later passes are fainter marker-streak overlaps.
            let c = if pass == 0 {
                color
            } else {
                Color4f::new(color.r, color.g, color.b, color.a * 0.45)
            };
            let _ = font_size;
            canvas.draw_path(&path, &stroke_paint(c, stroke_w));
        }
    }
}

/// Marker band: wavy closed polygon revealed by prefix (pen wipe with a wavy
/// leading edge), hugging the text like svelte's highlight geometry.
fn draw_highlight_band(
    canvas: &Canvas,
    target: Rect,
    spec: &AnnotationSpec,
    progress: f32,
    color: Color4f,
    font_size: f32,
) {
    let overhang = 2.0;
    let x0 = target.left() - overhang + spec.resolved_padding() * 0.0;
    let x1 = target.right() + overhang;
    let h = target.height();
    let y_top = target.top() + h * 0.06;
    let band_h = h * 0.88;
    let passes = spec.iterations.max(1).min(2) as f32;
    let waves = ((x1 - x0) / 110.0).clamp(1.0, 8.0);
    let amp = spec.roughness * 1.4;
    for pass in 0..passes as usize {
        let pp = (progress * passes - pass as f32).clamp(0.0, 1.0);
        if pp <= 0.0 {
            continue;
        }
        let mut rng = Mulberry32::new(spec.seed as u32 + pass as u32 * 104729 + 7);
        let phase = rng.next_f32() * std::f32::consts::TAU;
        let mut top = wavy_line(x0, x1, y_top + pass as f32 * 2.0, waves, amp, phase, &mut rng);
        let mut bot = wavy_line(
            x0,
            x1,
            y_top + band_h + pass as f32 * 2.0,
            waves,
            amp,
            phase + 1.3,
            &mut rng,
        );
        if spec.rtl {
            top.reverse();
            bot.reverse();
        }
        let k = prefix_count(top.len(), pp).max(2);
        let mut b = skia_safe::PathBuilder::new();
        b.move_to(top[0]);
        for p in &top[1..k] {
            b.line_to(*p);
        }
        for p in bot[..k].iter().rev() {
            b.line_to(*p);
        }
        b.close();
        let c = if pass == 0 {
            color
        } else {
            Color4f::new(color.r, color.g, color.b, color.a * 0.4)
        };
        let _ = font_size;
        canvas.draw_path(&b.detach(), &fill_paint(c));
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_annotation_kind_aliases() {
        assert_eq!(parse_annotation_kind("highlight"), Some(AnnotationType::Highlight));
        assert_eq!(parse_annotation_kind("Underline"), Some(AnnotationType::Underline));
        assert_eq!(parse_annotation_kind("strike-through"), Some(AnnotationType::StrikeThrough));
        assert_eq!(parse_annotation_kind("box"), Some(AnnotationType::Box));
        assert_eq!(parse_annotation_kind("ellipse"), Some(AnnotationType::Circle));
        assert_eq!(parse_annotation_kind("crossed-off"), Some(AnnotationType::CrossedOff));
        assert_eq!(parse_annotation_kind("bracket"), Some(AnnotationType::Bracket));
        assert_eq!(parse_annotation_kind("laser"), None);
    }

    #[test]
    fn test_parse_mark_annotation_basic() {
        assert!(parse_mark_annotation("mark").is_none());
        assert!(parse_mark_annotation("mark color=\"red\"").is_none());
        let s = parse_mark_annotation("mark annotate").unwrap();
        assert_eq!(s.kind, AnnotationType::Highlight);
        let s = parse_mark_annotation("mark annotate=\"circle\"").unwrap();
        assert_eq!(s.kind, AnnotationType::Circle);
        let s = parse_mark_annotation("mark annotate-type='box'").unwrap();
        assert_eq!(s.kind, AnnotationType::Box);
        // Unknown type opts out (static pill) instead of inheriting.
        let s = parse_mark_annotation("mark annotate=\"laser\"").unwrap();
        assert!(!s.enabled);
        // Explicit opt-out.
        let s = parse_mark_annotation("mark annotate=\"none\"").unwrap();
        assert!(!s.enabled);
    }

    #[test]
    fn test_parse_mark_annotation_fields() {
        let s = parse_mark_annotation(
            "mark annotate=\"underline\" annotate-color=\"#f97316\" annotate-at=\"0.5s\" \
             annotate-duration=\"800ms\" annotate-roughness=\"0\" annotate-seed=\"42\" \
             annotate-stroke-width=\"3\" annotate-rtl=\"true\"",
        )
        .unwrap();
        assert_eq!(s.kind, AnnotationType::Underline);
        assert!(s.color.is_some());
        assert_eq!(s.at, 0.5);
        assert!((s.duration - 0.8).abs() < 1e-6);
        assert_eq!(s.roughness, 0.0);
        assert_eq!(s.seed, 42);
        assert_eq!(s.stroke_width, Some(3.0));
        assert!(s.rtl);
    }

    #[test]
    fn test_parse_mark_annotation_brackets_and_easing() {
        let s = parse_mark_annotation(
            "mark annotate=\"bracket\" annotate-brackets=\"left, right\" annotate-easing=\"linear\" annotate-multiline=\"true\"",
        )
        .unwrap();
        assert_eq!(
            s.brackets,
            vec![BracketSide::Left, BracketSide::Right]
        );
        assert_eq!(s.easing, j2v_animation::easing::Easing::Linear);
        assert!(s.multiline);
    }

    #[test]
    fn test_parse_node_annotation() {
        let mut attrs = HashMap::new();
        assert!(parse_node_annotation(&attrs).is_none());
        attrs.insert(
            "annotate".to_string(),
            serde_json::Value::String("circle".to_string()),
        );
        attrs.insert(
            "annotateAt".to_string(),
            serde_json::Value::String("0.5s".to_string()),
        );
        attrs.insert(
            "annotateColor".to_string(),
            serde_json::Value::String("#f97316".to_string()),
        );
        let s = parse_node_annotation(&attrs).unwrap();
        assert_eq!(s.kind, AnnotationType::Circle);
        assert_eq!(s.at, 0.5);
        assert!(s.color.is_some());
        // `"annotate": true` enables with the highlight default.
        let mut b = HashMap::new();
        b.insert("annotate".to_string(), serde_json::Value::Bool(true));
        let s = parse_node_annotation(&b).unwrap();
        assert!(s.enabled);
        assert_eq!(s.kind, AnnotationType::Highlight);
    }

    #[test]
    fn test_annotation_progress_window() {
        assert_eq!(annotation_progress(-1.0, 0.5, 1.0), 0.0);
        assert_eq!(annotation_progress(0.5, 0.5, 1.0), 0.0);
        assert!((annotation_progress(1.0, 0.5, 1.0) - 0.5).abs() < 1e-6);
        assert_eq!(annotation_progress(2.0, 0.5, 1.0), 1.0);
        // Zero duration pops in at `at`.
        assert_eq!(annotation_progress(0.4, 0.5, 0.0), 0.0);
        assert_eq!(annotation_progress(0.5, 0.5, 0.0), 1.0);
    }

    #[test]
    fn test_prefix_count() {
        assert_eq!(prefix_count(0, 0.5), 0);
        assert_eq!(prefix_count(101, 0.0), 0);
        assert_eq!(prefix_count(101, 1.0), 101);
        assert_eq!(prefix_count(101, 0.5), 51);
        assert_eq!(prefix_count(4, 0.1), 1);
    }

    #[test]
    fn test_geometry_is_deterministic() {
        let r = Rect::from_ltrb(0.0, 0.0, 200.0, 40.0);
        let mut a = Mulberry32::new(7);
        let mut b = Mulberry32::new(7);
        let pa = rect_loop(r, 1.6, &mut a);
        let pb = rect_loop(r, 1.6, &mut b);
        assert_eq!(pa.len(), pb.len());
        assert!(pa.iter().zip(pb.iter()).all(|(x, y)| x == y));
        // Closed loop.
        assert_eq!(pa.first(), pa.last());
        // Roughness zero still jitters nothing: straight top edge.
        let mut c = Mulberry32::new(7);
        let flat = jittered_segment(0.0, 0.0, 100.0, 0.0, 0.0, &mut c);
        assert!(flat.iter().all(|p| p.y == 0.0));
    }

    #[test]
    fn test_superellipse_and_brackets() {
        let r = Rect::from_ltrb(0.0, 0.0, 200.0, 40.0);
        let mut rng = Mulberry32::new(7);
        let e = superellipse_loop(r, 1.0, 0.0, &mut rng);
        assert_eq!(e.len(), 97);
        // Ellipse extremes reach the box.
        let max_x = e.iter().map(|p| p.x).fold(f32::NEG_INFINITY, f32::max);
        assert!((max_x - 200.0).abs() < 1e-3);
        let mut rng = Mulberry32::new(7);
        let b = bracket_side_points(BracketSide::Right, r, 0.0, &mut rng);
        assert!(b.len() >= 4);
        assert_eq!(b.first().unwrap().x, 190.0);
    }
}
