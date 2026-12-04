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
// StrokePath geometry engine (Phase 2: shared ink geometry for `<mark>` & `<presenter>`)
// ---------------------------------------------------------------------------

/// Ordered hand-drawn stroke passes/segments with arclength parameterization.
///
/// `groups` holds the raw polylines (e.g. 2 overlapping circle loops, or 2
/// cross diagonals). `group_cum_lengths[g][i]` is the cumulative Euclidean
/// arclength up to `groups[g][i]` (same length as `groups[g]`), and
/// `total_length` is the sum across all groups. Both `sample_at` and
/// `paint_prefix` walk the same cumulative tables so the painted ink tip and
/// the pen-tip query match to `< 0.1px` on every frame.
#[derive(Debug, Clone)]
pub struct StrokePath {
    /// Ordered stroke passes/segments (e.g. 2 overlapping circle loops, or 2 cross diagonals).
    pub groups: Vec<Vec<Point>>,
    /// Cumulative arclength per group, matching `groups[g].len()`.
    group_cum_lengths: Vec<Vec<f32>>,
    /// Total arclength across all groups.
    pub total_length: f32,
}

impl StrokePath {
    pub fn from_groups(groups: Vec<Vec<Point>>) -> Self {
        let mut group_cum_lengths: Vec<Vec<f32>> = Vec::with_capacity(groups.len());
        let mut total = 0.0f32;
        for g in &groups {
            let mut cum = Vec::with_capacity(g.len());
            let mut acc = 0.0f32;
            for (i, p) in g.iter().enumerate() {
                if i == 0 {
                    cum.push(0.0);
                } else {
                    let q = &g[i - 1];
                    acc += (p.x - q.x).hypot(p.y - q.y);
                    cum.push(acc);
                }
            }
            total += acc;
            group_cum_lengths.push(cum);
        }
        Self {
            groups,
            group_cum_lengths,
            total_length: total,
        }
    }

    fn first_point(&self) -> Option<(Point, (f32, f32))> {
        for g in &self.groups {
            if g.is_empty() {
                continue;
            }
            if g.len() == 1 {
                return Some((g[0], (1.0, 0.0)));
            }
            // Tangent from first non-degenerate segment.
            for w in g.windows(2) {
                let dx = w[1].x - w[0].x;
                let dy = w[1].y - w[0].y;
                let len = dx.hypot(dy);
                if len > 1e-9 {
                    return Some((g[0], (dx / len, dy / len)));
                }
            }
            return Some((g[0], (1.0, 0.0)));
        }
        None
    }

    fn last_point(&self) -> Option<(Point, (f32, f32))> {
        for g in self.groups.iter().rev() {
            if g.is_empty() {
                continue;
            }
            if g.len() == 1 {
                return Some((g[0], (1.0, 0.0)));
            }
            for w in g.windows(2).rev() {
                let dx = w[1].x - w[0].x;
                let dy = w[1].y - w[0].y;
                let len = dx.hypot(dy);
                if len > 1e-9 {
                    return Some((*g.last().unwrap(), (dx / len, dy / len)));
                }
            }
            return Some((*g.last().unwrap(), (1.0, 0.0)));
        }
        None
    }

    /// Returns (tip_position, unit_tangent) at normalized progress in [0.0, 1.0].
    /// Uses arclength parameterization so the pen moves at constant speed
    /// regardless of point density.
    pub fn sample_at(&self, progress: f32) -> Option<(Point, (f32, f32))> {
        if self.groups.is_empty() {
            return None;
        }
        let p = if !progress.is_finite() {
            if progress.is_sign_negative() {
                0.0
            } else {
                1.0
            }
        } else {
            progress.clamp(0.0, 1.0)
        };
        if p <= 0.0 {
            return self.first_point();
        }
        if self.total_length <= 1e-9 {
            // Degenerate (all points coincident): progress 1 => last, else first.
            if p >= 1.0 {
                return self.last_point().or_else(|| self.first_point());
            }
            return self.first_point();
        }
        if p >= 1.0 {
            return self.last_point();
        }
        let mut remaining = p * self.total_length;
        for (gi, g) in self.groups.iter().enumerate() {
            if g.len() < 2 {
                continue;
            }
            let cum = &self.group_cum_lengths[gi];
            let glen = *cum.last().unwrap_or(&0.0);
            if glen <= 1e-9 {
                continue;
            }
            if remaining > glen {
                remaining -= glen;
                continue;
            }
            // Target lies within this group.
            let target = remaining.clamp(0.0, glen);
            for i in 1..cum.len() {
                if cum[i] + 1e-9 >= target {
                    let seg_len = cum[i] - cum[i - 1];
                    if seg_len <= 1e-9 {
                        continue;
                    }
                    let t = ((target - cum[i - 1]) / seg_len).clamp(0.0, 1.0);
                    let a = &g[i - 1];
                    let b = &g[i];
                    let x = a.x + (b.x - a.x) * t;
                    let y = a.y + (b.y - a.y) * t;
                    let dx = b.x - a.x;
                    let dy = b.y - a.y;
                    let len = dx.hypot(dy);
                    if len <= 1e-9 {
                        return Some((Point::new(x, y), (1.0, 0.0)));
                    }
                    return Some((Point::new(x, y), (dx / len, dy / len)));
                }
            }
            // Fallthrough (fp rounding): return last point of this group.
            let last = *g.last().unwrap();
            // Tangent from last segment.
            for w in g.windows(2).rev() {
                let dx = w[1].x - w[0].x;
                let dy = w[1].y - w[0].y;
                let len = dx.hypot(dy);
                if len > 1e-9 {
                    return Some((last, (dx / len, dy / len)));
                }
            }
            return Some((last, (1.0, 0.0)));
        }
        // Rounding edge: return last point.
        self.last_point()
    }

    /// Paints the prefix [0.0..=progress] of all groups in order using `paint`.
    /// Interpolates the final fractional segment by arclength so the painted
    /// ink tip and `sample_at(progress)` match to `< 0.1px`.
    pub fn paint_prefix(&self, canvas: &Canvas, progress: f32, paint: &Paint) {
        if self.groups.is_empty() {
            return;
        }
        let p = if !progress.is_finite() {
            if progress.is_sign_negative() {
                return;
            } else {
                1.0
            }
        } else {
            progress.clamp(0.0, 1.0)
        };
        if p <= 0.0 {
            return;
        }
        if p >= 1.0 {
            for g in &self.groups {
                if let Some(path) = path_through(g, g.len()) {
                    canvas.draw_path(&path, paint);
                }
            }
            return;
        }
        if self.total_length <= 1e-9 {
            return;
        }
        let mut remaining = p * self.total_length;
        for (gi, g) in self.groups.iter().enumerate() {
            if g.len() < 2 {
                continue;
            }
            let cum = &self.group_cum_lengths[gi];
            let glen = *cum.last().unwrap_or(&0.0);
            if glen <= 1e-9 {
                continue;
            }
            if remaining >= glen - 1e-6 {
                if let Some(path) = path_through(g, g.len()) {
                    canvas.draw_path(&path, paint);
                }
                remaining -= glen;
                if remaining <= 1e-9 {
                    break;
                }
                continue;
            }
            if remaining <= 1e-9 {
                break;
            }
            // Partial group: draw points up to the segment containing `remaining`.
            let target = remaining.clamp(0.0, glen);
            let mut upto: usize = 1;
            for i in 1..cum.len() {
                if cum[i] + 1e-9 >= target {
                    upto = i;
                    break;
                }
                upto = i;
            }
            let seg_len = cum[upto] - cum[upto - 1];
            let tip = if seg_len <= 1e-9 {
                g[upto]
            } else {
                let t = ((target - cum[upto - 1]) / seg_len).clamp(0.0, 1.0);
                let a = &g[upto - 1];
                let b = &g[upto];
                Point::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
            };
            let mut b = skia_safe::PathBuilder::new();
            b.move_to(g[0]);
            for pt in &g[1..upto] {
                b.line_to(*pt);
            }
            b.line_to(tip);
            canvas.draw_path(&b.detach(), paint);
            break;
        }
    }
}

/// Builds the hand-drawn stroke groups for a single `Rect` target.
///
/// Covers all stroke-based [`AnnotationType`]s (`Underline`, `StrikeThrough`,
/// `Box`, `Circle`, `CrossedOff`, `Bracket`). For `Highlight`, returns the
/// centerline path (same as [`highlight_centerline_path`]) so callers can
/// treat every kind uniformly.
pub fn build_rect_stroke_path(
    kind: AnnotationType,
    rect: Rect,
    spec: &AnnotationSpec,
) -> StrokePath {
    if kind == AnnotationType::Highlight {
        return highlight_centerline_path(rect, spec);
    }
    let mut rng = Mulberry32::new(spec.seed as u32);
    let passes = spec.iterations.max(1);
    let mut all: Vec<Vec<Point>> = Vec::new();
    match kind {
        AnnotationType::Underline | AnnotationType::StrikeThrough => {
            let is_under = kind == AnnotationType::Underline;
            let y_base = if is_under {
                rect.bottom()
            } else {
                (rect.top() + rect.bottom()) * 0.5
            };
            let waves = ((rect.right() - rect.left()) / 110.0).clamp(1.0, 8.0);
            let amp = spec.roughness * 1.4;
            for pass in 0..passes {
                let phase = rng.next_f32() * std::f32::consts::TAU;
                let y = y_base + pass as f32 * 1.5;
                let mut pts = wavy_line(
                    rect.left(),
                    rect.right(),
                    y,
                    waves,
                    amp,
                    phase,
                    &mut rng,
                );
                if spec.rtl {
                    pts.reverse();
                }
                all.push(pts);
            }
        }
        AnnotationType::Box => {
            for pass in 0..passes {
                let mut pts = rect_loop(rect, spec.roughness, &mut rng);
                let off = pass as f32 * 1.2;
                if off > 0.0 {
                    for p in pts.iter_mut() {
                        p.x += off;
                        p.y += off;
                    }
                }
                if spec.rtl {
                    pts.reverse();
                }
                all.push(pts);
            }
        }
        AnnotationType::Circle => {
            for pass in 0..passes {
                let mut pts = superellipse_loop(rect, spec.curve, spec.roughness, &mut rng);
                let off = pass as f32 * 1.2;
                if off > 0.0 {
                    for p in pts.iter_mut() {
                        p.x += off;
                        p.y += off;
                    }
                }
                if spec.rtl {
                    pts.reverse();
                }
                all.push(pts);
            }
        }
        AnnotationType::CrossedOff => {
            for pass in 0..passes {
                let off = pass as f32 * 1.2;
                let mut d1 = jittered_segment(
                    rect.left(),
                    rect.top(),
                    rect.right(),
                    rect.bottom(),
                    spec.roughness,
                    &mut rng,
                );
                let mut d2 = jittered_segment(
                    rect.right(),
                    rect.top(),
                    rect.left(),
                    rect.bottom(),
                    spec.roughness,
                    &mut rng,
                );
                if off > 0.0 {
                    for p in d1.iter_mut().chain(d2.iter_mut()) {
                        p.x += off;
                        p.y += off;
                    }
                }
                if spec.rtl {
                    d1.reverse();
                    d2.reverse();
                }
                all.push(d1);
                all.push(d2);
            }
        }
        AnnotationType::Bracket => {
            for pass in 0..passes {
                let off = pass as f32 * 1.2;
                for s in &spec.brackets {
                    let mut pts = bracket_side_points(*s, rect, spec.roughness, &mut rng);
                    if off > 0.0 {
                        for p in pts.iter_mut() {
                            p.x += off;
                            p.y += off;
                        }
                    }
                    if spec.rtl {
                        pts.reverse();
                    }
                    all.push(pts);
                }
            }
        }
        AnnotationType::Highlight => unreachable!(),
    }
    StrokePath::from_groups(all)
}

/// Centerline path for a highlight band so `<presenter>` can move a
/// highlighter tip along the leading edge of a highlight wipe.
pub fn highlight_centerline_path(rect: Rect, spec: &AnnotationSpec) -> StrokePath {
    let mut rng = Mulberry32::new(spec.seed as u32);
    let phase = rng.next_f32() * std::f32::consts::TAU;
    let waves = ((rect.right() - rect.left()) / 110.0).clamp(1.0, 8.0);
    let amp = spec.roughness * 1.4;
    let y = (rect.top() + rect.bottom()) * 0.5;
    let mut pts = wavy_line(rect.left(), rect.right(), y, waves, amp, phase, &mut rng);
    if spec.rtl {
        pts.reverse();
    }
    StrokePath::from_groups(vec![pts])
}

/// Curved hand-drawn connector arrow from `from` to `to` (curve > 0 bows left of vector, < 0 bows right).
/// Returns 2 groups: [shaft_polyline, arrowhead_polyline] so the pen draws the shaft, then the tip.
pub fn build_connector_stroke_path(
    from: Point,
    to: Point,
    curve: f32,
    roughness: f32,
    seed: u64,
) -> StrokePath {
    let mut rng = Mulberry32::new(seed as u32);
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let len = dx.hypot(dy);
    if len < 1e-6 {
        let shaft = vec![from, to];
        let head = vec![to, to];
        return StrokePath::from_groups(vec![shaft, head]);
    }
    let inv = 1.0 / len;
    // Unit perpendicular (left of vector).
    let px = -dy * inv;
    let py = dx * inv;
    let bow = curve * len * 0.25;
    let mx = (from.x + to.x) * 0.5 + px * bow;
    let my = (from.y + to.y) * 0.5 + py * bow;
    let n = ((len / 10.0).clamp(8.0, 60.0)) as usize;
    let mut shaft = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let mt = 1.0 - t;
        let x = mt * mt * from.x + 2.0 * mt * t * mx + t * t * to.x;
        let y = mt * mt * from.y + 2.0 * mt * t * my + t * t * to.y;
        let off = if i == 0 || i == n {
            0.0
        } else {
            (rng.next_f32() - 0.5) * roughness * 1.6
        };
        shaft.push(Point::new(x + px * off, y + py * off));
    }
    // Arrowhead: tangent of the quadratic at t = 1 is 2*(to - control).
    let mut tx = to.x - mx;
    let mut ty = to.y - my;
    let tlen = tx.hypot(ty);
    if tlen <= 1e-9 {
        tx = dx * inv;
        ty = dy * inv;
    } else {
        tx /= tlen;
        ty /= tlen;
    }
    let size = (len * 0.15).clamp(8.0, 24.0);
    // Reverse direction, rotated +/- 25deg for barbs.
    let ang = 25.0f32.to_radians();
    let (s, c) = ang.sin_cos();
    let rx = -tx;
    let ry = -ty;
    // Rotate reverse by +ang and -ang.
    let lx = rx * c - ry * s;
    let ly = rx * s + ry * c;
    let bx = rx * c + ry * s;
    let by = -rx * s + ry * c;
    let jit_l = (rng.next_f32() - 0.5) * roughness;
    let jit_r = (rng.next_f32() - 0.5) * roughness;
    let left_end = Point::new(to.x + lx * size + px * jit_l, to.y + ly * size + py * jit_l);
    let right_end = Point::new(to.x + bx * size + px * jit_r, to.y + by * size + py * jit_r);
    let head = vec![left_end, to, right_end];
    StrokePath::from_groups(vec![shaft, head])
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
            for (i, t) in targets.iter().enumerate() {
                let p = slice_progress(progress, i, targets.len());
                if p <= 0.0 {
                    continue;
                }
                let path = build_rect_stroke_path(spec.kind, *t, spec);
                path.paint_prefix(canvas, p, &stroke_paint(color, stroke_w));
            }
        }
        AnnotationType::Box
        | AnnotationType::Circle
        | AnnotationType::CrossedOff
        | AnnotationType::Bracket => {
            let target = match targets.first() {
                Some(t) => *t,
                None => return,
            };
            let path = build_rect_stroke_path(spec.kind, target, spec);
            path.paint_prefix(canvas, progress, &stroke_paint(color, stroke_w));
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

    #[test]
    fn test_stroke_path_endpoints_match_groups() {
        let g0 = vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)];
        let g1 = vec![
            Point::new(20.0, 5.0),
            Point::new(30.0, 5.0),
            Point::new(40.0, 5.0),
        ];
        let path = StrokePath::from_groups(vec![g0.clone(), g1.clone()]);
        let (p0, _) = path.sample_at(0.0).expect("sample 0");
        assert!((p0.x - g0[0].x).abs() < 1e-6 && (p0.y - g0[0].y).abs() < 1e-6);
        let (p1, _) = path.sample_at(1.0).expect("sample 1");
        let last = g1.last().unwrap();
        assert!((p1.x - last.x).abs() < 1e-6 && (p1.y - last.y).abs() < 1e-6);
        // Empty leading groups are skipped.
        let empty: Vec<Point> = vec![];
        let path2 = StrokePath::from_groups(vec![empty, g0.clone()]);
        let (q0, _) = path2.sample_at(0.0).expect("sample 0 with empty");
        assert!((q0.x - g0[0].x).abs() < 1e-6);
        // Trailing empty groups do not affect endpoint.
        let path3 = StrokePath::from_groups(vec![g0.clone(), vec![]]);
        let (q1, _) = path3.sample_at(1.0).expect("sample 1 with trailing empty");
        let g0last = g0.last().unwrap();
        assert!((q1.x - g0last.x).abs() < 1e-6 && (q1.y - g0last.y).abs() < 1e-6);
    }

    #[test]
    fn test_stroke_path_midpoint_straight_line() {
        let path = StrokePath::from_groups(vec![vec![
            Point::new(0.0, 0.0),
            Point::new(100.0, 0.0),
        ]]);
        let (p, tangent) = path.sample_at(0.5).expect("sample mid");
        assert!((p.x - 50.0).abs() < 1e-4, "x={} expected 50", p.x);
        assert!(p.y.abs() < 1e-4, "y={} expected 0", p.y);
        assert!((tangent.0 - 1.0).abs() < 1e-6, "tx={}", tangent.0);
        assert!(tangent.1.abs() < 1e-6, "ty={}", tangent.1);
    }

    #[test]
    fn test_connector_path_shaft_and_arrowhead_deterministic() {
        let from = Point::new(0.0, 0.0);
        let to = Point::new(100.0, 0.0);
        let a = build_connector_stroke_path(from, to, 0.25, 1.4, 42);
        let b = build_connector_stroke_path(from, to, 0.25, 1.4, 42);
        assert_eq!(a.groups.len(), 2, "expected [shaft, arrowhead]");
        assert!(a.groups[0].len() >= 2, "shaft non-empty");
        assert!(a.groups[1].len() >= 2, "arrowhead non-empty");
        assert_eq!(a.groups.len(), b.groups.len());
        for (ga, gb) in a.groups.iter().zip(b.groups.iter()) {
            assert_eq!(ga.len(), gb.len());
            for (pa, pb) in ga.iter().zip(gb.iter()) {
                assert!(pa.x == pb.x && pa.y == pb.y, "identical seeds must be bit-identical");
            }
        }
        // Shaft starts at `from` and ends at `to` (endpoints pinned).
        let shaft = &a.groups[0];
        assert!((shaft.first().unwrap().x - from.x).abs() < 1e-6);
        assert!((shaft.last().unwrap().x - to.x).abs() < 1e-4);
        // Different seeds still produce valid geometry (non-degenerate).
        let c = build_connector_stroke_path(from, to, 0.25, 1.4, 43);
        assert_eq!(c.groups.len(), 2);
        assert!(c.groups[0].len() >= 2 && c.groups[1].len() >= 2);
    }
}
