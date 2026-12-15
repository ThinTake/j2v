//! Phase 5: individual transforms (`translate`/`scale`/`rotate`/
//! `transform-box`) and CSS Motion Path (`offset-*`) evaluation.
//!
//! Arc-length lookups for `offset-path` geometries are built once per
//! distinct path string / reference-box size and cached in a thread-local
//! map (mirroring `CSS_SPEC_CACHE` in `painter.rs`): the per-frame paint
//! path only hashes the path string and binary-searches the cached LUT —
//! never re-parses SVG path data.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::{Mat4, Vec3};
use j2v_types::style::Style;
use j2v_types::values::{parse_length_token, LengthPercentage};

/// One flattened polyline segment with its arc-length prefix.
#[derive(Debug, Clone)]
struct LutSegment {
    start_len: f32,
    len: f32,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    angle_deg: f32,
}

/// Cached arc-length table for one `offset-path` geometry.
#[derive(Debug, Clone)]
pub struct MotionLut {
    segments: Vec<LutSegment>,
    total: f32,
    closed: bool,
}

impl MotionLut {
    pub fn total_length(&self) -> f32 {
        self.total
    }

    /// Samples `(x, y, tangent_degrees)` at arc distance `dist`.
    /// Closed paths wrap; open paths clamp (CSS Motion Path 1).
    pub fn sample(&self, dist: f32) -> (f32, f32, f32) {
        let Some(first) = self.segments.first() else {
            return (0.0, 0.0, 0.0);
        };
        if self.total <= 0.0 {
            return (first.x0, first.y0, first.angle_deg);
        }
        let d = if self.closed {
            dist.rem_euclid(self.total)
        } else {
            dist.clamp(0.0, self.total)
        };
        let seg = self
            .segments
            .iter()
            .rev()
            .find(|s| d >= s.start_len)
            .unwrap_or(first);
        let local = if seg.len > 0.0 {
            ((d - seg.start_len) / seg.len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (
            seg.x0 + (seg.x1 - seg.x0) * local,
            seg.y0 + (seg.y1 - seg.y0) * local,
            seg.angle_deg,
        )
    }
}

fn lut_from_segments(raw: Vec<((f32, f32), (f32, f32))>, closed: bool) -> MotionLut {
    let mut segments: Vec<LutSegment> = Vec::new();
    let mut total = 0.0f32;
    for ((x0, y0), (x1, y1)) in raw {
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len = (dx * dx + dy * dy).sqrt();
        if len <= 1e-6 || !len.is_finite() {
            continue;
        }
        segments.push(LutSegment {
            start_len: total,
            len,
            x0,
            y0,
            x1,
            y1,
            angle_deg: dy.atan2(dx).to_degrees(),
        });
        total += len;
    }
    MotionLut {
        segments,
        total,
        closed,
    }
}

thread_local! {
    /// Per-thread cache of motion-path arc-length tables, keyed by a
    /// content hash of (path string, reference box, offset-position).
    static MOTION_LUT_CACHE: RefCell<HashMap<u64, Arc<MotionLut>>> =
        RefCell::new(HashMap::new());
}

/// Returns the cached arc-length LUT for `path_value` against reference
/// rect `(x, y, w, h)`, building it on first use. `position` is the
/// resolved `offset-position` point (ray origin), folded into the key.
pub fn cached_motion_lut(
    path_value: &str,
    reference: (f32, f32, f32, f32),
    position: Option<(f32, f32)>,
) -> Option<Arc<MotionLut>> {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path_value.hash(&mut hasher);
    reference.0.to_bits().hash(&mut hasher);
    reference.1.to_bits().hash(&mut hasher);
    reference.2.to_bits().hash(&mut hasher);
    reference.3.to_bits().hash(&mut hasher);
    match position {
        Some((x, y)) => {
            x.to_bits().hash(&mut hasher);
            y.to_bits().hash(&mut hasher);
        }
        None => 0u32.hash(&mut hasher),
    }
    let key = hasher.finish();
    MOTION_LUT_CACHE.with(|cache| {
        {
            let entries = cache.borrow();
            if let Some(lut) = entries.get(&key) {
                return Some(lut.clone());
            }
        }
        let lut = Arc::new(build_motion_lut(path_value, reference, position)?);
        let mut entries = cache.borrow_mut();
        if entries.len() >= 1024 {
            entries.clear();
        }
        entries.insert(key, lut.clone());
        Some(lut)
    })
}

// ---------------------------------------------------------------------------
// Token / length helpers (load-time LUT building only; the cached lookup
// above is the per-frame surface)
// ---------------------------------------------------------------------------

fn split_top_level_commas(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    cur.push(ch);
                }
                '(' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    if depth > 0 {
                        depth -= 1;
                    }
                    cur.push(ch);
                }
                ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
                c => cur.push(c),
            },
        }
    }
    out.push(cur);
    out
}

fn split_top_level_ws(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    cur.push(ch);
                }
                '(' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    if depth > 0 {
                        depth -= 1;
                    }
                    cur.push(ch);
                }
                c if c.is_whitespace() && depth == 0 => {
                    if !cur.trim().is_empty() {
                        out.push(cur.trim().to_string());
                        cur.clear();
                    }
                }
                c => cur.push(c),
            },
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// `(percent, px)` for a length-percentage token (`percent` in % units).
fn lp_pct_px(tok: &str) -> Option<(f32, f32)> {
    match parse_length_token(tok.trim()).ok()? {
        LengthPercentage::Points(px) => Some((0.0, px)),
        LengthPercentage::Percent(p) => Some((p * 100.0, 0.0)),
        LengthPercentage::Calc(c) if !c.is_general() && c.min_px.is_none() && c.max_px.is_none() => {
            Some((c.pct * 100.0, c.px))
        }
        _ => None,
    }
}

fn lp_px(tok: &str, basis: f32) -> f32 {
    match lp_pct_px(tok) {
        Some((pct, px)) => pct / 100.0 * basis + px,
        None => 0.0,
    }
}

fn angle_deg(tok: &str) -> Option<f32> {
    let v = j2v_types::style::parse_css_angle_deg(tok.trim())?;
    v.is_finite().then_some(v)
}

/// Splits a `<position>` into per-axis `(percent, px)` pairs.
fn position_axes(tokens: &[String]) -> Option<((f32, f32), (f32, f32))> {
    let kw = |i: usize| -> Option<&'static str> {
        match tokens.get(i).map(|t| t.to_ascii_lowercase()).as_deref() {
            Some("left") => Some("left"),
            Some("right") => Some("right"),
            Some("top") => Some("top"),
            Some("bottom") => Some("bottom"),
            Some("center") => Some("center"),
            _ => None,
        }
    };
    let val = |i: usize| tokens.get(i).and_then(|t| lp_pct_px(t));
    let base = |k: &str| -> (bool, f32) {
        match k {
            "left" => (true, 0.0),
            "right" => (true, 100.0),
            "top" => (false, 0.0),
            "bottom" => (false, 100.0),
            _ => (true, 50.0),
        }
    };
    let with_offset = |base_pct: f32, off: &str| -> Option<(f32, f32)> {
        let (op, ox) = lp_pct_px(off)?;
        Some(if base_pct >= 100.0 {
            (100.0 - op, -ox)
        } else if base_pct <= 0.0 {
            (op, ox)
        } else {
            return None;
        })
    };
    let center = (50.0, 0.0);
    match tokens.len() {
        1 => {
            if let Some(k) = kw(0) {
                let (is_x, b) = base(k);
                return Some(if k == "center" {
                    (center, center)
                } else if is_x {
                    ((b, 0.0), center)
                } else {
                    (center, (b, 0.0))
                });
            }
            Some((val(0)?, center))
        }
        2 => {
            let (k0, k1, v0, v1) = (kw(0), kw(1), val(0), val(1));
            match (k0, k1, v0, v1) {
                (Some(a), Some(b), _, _) => {
                    let (ax, ba) = base(a);
                    let (bx, bb) = base(b);
                    if a == "center" && b == "center" {
                        Some((center, center))
                    } else if a != "center" && ax {
                        Some(((ba, 0.0), if b == "center" { center } else { (bb, 0.0) }))
                    } else if a != "center" {
                        Some(((bb, 0.0), (ba, 0.0)))
                    } else if bx {
                        Some(((bb, 0.0), center))
                    } else {
                        Some((center, (bb, 0.0)))
                    }
                }
                (Some(a), None, _, Some(v)) => {
                    let (is_x, b) = base(a);
                    if a == "center" {
                        Some((center, v))
                    } else if is_x {
                        Some(((b, 0.0), v))
                    } else {
                        Some((v, (b, 0.0)))
                    }
                }
                (None, Some(b), Some(v), _) => {
                    let (is_x, bb) = base(b);
                    if b == "center" {
                        Some((v, center))
                    } else if is_x {
                        Some(((bb, 0.0), v))
                    } else {
                        Some((v, (bb, 0.0)))
                    }
                }
                (None, None, Some(x), Some(y)) => Some((x, y)),
                _ => None,
            }
        }
        3 => {
            if let (Some(a), Some(off), Some(b)) = (kw(0), tokens.get(1), kw(2)) {
                if a != "center" {
                    let (a_is_x, a_base) = base(a);
                    let (b_is_x, b_base) = base(b);
                    if b == "center" || b_is_x != a_is_x {
                        let w = with_offset(a_base, off)?;
                        let other = if b == "center" { center } else { (b_base, 0.0) };
                        return Some(if a_is_x { (w, other) } else { (other, w) });
                    }
                }
            }
            if let (Some(a), Some(b), Some(off)) = (kw(0), kw(1), tokens.get(2)) {
                if b != "center" {
                    let (a_is_x, a_base) = base(a);
                    let (b_is_x, b_base) = base(b);
                    if a == "center" || b_is_x != a_is_x {
                        let w = with_offset(b_base, off)?;
                        let other = if a == "center" { center } else { (a_base, 0.0) };
                        return Some(if b_is_x { (w, other) } else { (other, w) });
                    }
                }
            }
            None
        }
        4 => {
            let (a, b) = (kw(0)?, kw(2)?);
            if a == "center" || b == "center" {
                return None;
            }
            let (a_is_x, a_base) = base(a);
            let (b_is_x, b_base) = base(b);
            if a_is_x == b_is_x {
                return None;
            }
            let va = with_offset(a_base, &tokens[1])?;
            let vb = with_offset(b_base, &tokens[3])?;
            Some(if a_is_x { (va, vb) } else { (vb, va) })
        }
        _ => None,
    }
}

/// Resolves a `<position>` string to a point inside a `w x h` box.
pub fn resolve_position_point(value: &str, w: f32, h: f32) -> Option<(f32, f32)> {
    let tokens = split_top_level_ws(value);
    let ((px, xx), (py, xy)) = position_axes(&tokens)?;
    Some((px / 100.0 * w + xx, py / 100.0 * h + xy))
}

// ---------------------------------------------------------------------------
// Reference box (transform-box / offset-path coordinate box)
// ---------------------------------------------------------------------------

const BOX_KEYWORDS: [&str; 8] = [
    "margin-box",
    "border-box",
    "padding-box",
    "content-box",
    "fill-box",
    "stroke-box",
    "view-box",
    "half-border-box",
];

fn border_widths(style: &Style) -> (f32, f32, f32, f32) {
    let borders = crate::borders::resolve_borders(Some(style));
    let side = |s: crate::borders::BorderSide| {
        if s.is_visible() {
            s.width.max(0.0)
        } else {
            0.0
        }
    };
    (
        side(borders.top),
        side(borders.right),
        side(borders.bottom),
        side(borders.left),
    )
}

fn padding_widths(style: &Style, w: f32, h: f32) -> (f32, f32, f32, f32) {
    let p = crate::painter::resolve_padding_px(Some(style), w, h);
    (p[0], p[1], p[2], p[3])
}

/// Reference rect `(x, y, w, h)` in element-local coordinates for the
/// given box keyword (falling back to `style.transform_box`, then
/// `border-box`). `fill-box`/`view-box` use the border box (no separate
/// fill/viewport bounds are tracked for HTML nodes); `stroke-box`
/// expands by the border widths.
pub fn reference_rect(
    style: &Style,
    w: f32,
    h: f32,
    box_kw: Option<&str>,
) -> (f32, f32, f32, f32) {
    let kw: &str = box_kw
        .map(|k| k.trim())
        .filter(|k| BOX_KEYWORDS.iter().any(|b| b.eq_ignore_ascii_case(k)))
        .or_else(|| style.transform_box.as_deref().map(|k| k.trim()))
        .unwrap_or("border-box");
    // Fast path (the overwhelmingly common case): no inset arithmetic.
    if kw.eq_ignore_ascii_case("border-box")
        || kw.eq_ignore_ascii_case("view-box")
        || kw.eq_ignore_ascii_case("fill-box")
        || kw.eq_ignore_ascii_case("half-border-box")
    {
        return (0.0, 0.0, w.max(0.0), h.max(0.0));
    }
    let (bt, br, bb, bl) = border_widths(style);
    if kw.eq_ignore_ascii_case("content-box") {
        let (pt, pr, pb, pl) = padding_widths(style, w, h);
        let x = bl + pl;
        let y = bt + pt;
        (x, y, (w - x - br - pr).max(0.0), (h - y - bb - pb).max(0.0))
    } else if kw.eq_ignore_ascii_case("padding-box") {
        (bl, bt, (w - bl - br).max(0.0), (h - bt - bb).max(0.0))
    } else if kw.eq_ignore_ascii_case("stroke-box") {
        (-bl, -bt, w + bl + br, h + bt + bb)
    } else if kw.eq_ignore_ascii_case("margin-box") {
        let m = match style.margin {
            Some(j2v_types::values::LengthPercentageAuto::Points(v)) => v.max(0.0),
            _ => 0.0,
        };
        (-m, -m, w + 2.0 * m, h + 2.0 * m)
    } else {
        (0.0, 0.0, w.max(0.0), h.max(0.0))
    }
}

// ---------------------------------------------------------------------------
// Individual transform properties
// ---------------------------------------------------------------------------

fn number_percentage(tok: &str) -> f32 {
    let t = tok.trim();
    if let Ok(v) = t.parse::<f32>() {
        return v;
    }
    if let Some(pct) = t.strip_suffix('%') {
        if let Ok(v) = pct.trim().parse::<f32>() {
            return v / 100.0;
        }
    }
    match parse_length_token(t) {
        Ok(LengthPercentage::Percent(p)) => p,
        Ok(LengthPercentage::Calc(c)) => c.evaluate(1.0),
        _ => 1.0,
    }
}

/// Matrix for the `translate` property (percentages against the
/// reference-box width/height).
pub fn translate_matrix(value: &str, ref_w: f32, ref_h: f32) -> Mat4 {
    let t = value.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return Mat4::IDENTITY;
    }
    let toks = split_top_level_ws(t);
    if toks.is_empty() {
        return Mat4::IDENTITY;
    }
    let x = lp_px(&toks[0], ref_w);
    let y = toks.get(1).map(|tok| lp_px(tok, ref_h)).unwrap_or(0.0);
    let z = toks.get(2).map(|tok| lp_px(tok, 0.0)).unwrap_or(0.0);
    Mat4::from_translation(Vec3::new(x, y, z))
}

/// Matrix for the `scale` property.
pub fn scale_matrix(value: &str) -> Mat4 {
    let t = value.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return Mat4::IDENTITY;
    }
    let toks = split_top_level_ws(t);
    if toks.is_empty() {
        return Mat4::IDENTITY;
    }
    let sx = number_percentage(&toks[0]);
    let sy = toks.get(1).map(|tok| number_percentage(tok)).unwrap_or(sx);
    let sz = toks.get(2).map(|tok| number_percentage(tok)).unwrap_or(1.0);
    Mat4::from_scale(Vec3::new(sx, sy, sz))
}

/// Matrix for the `rotate` property.
pub fn rotate_matrix(value: &str) -> Mat4 {
    let t = value.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return Mat4::IDENTITY;
    }
    let toks = split_top_level_ws(t);
    let mut angle: Option<f32> = None;
    let mut axis_toks: Vec<&str> = Vec::new();
    for tok in &toks {
        if angle.is_none() {
            if let Some(deg) = angle_deg(tok) {
                angle = Some(deg);
                continue;
            }
        }
        axis_toks.push(tok.as_str());
    }
    let Some(angle) = angle else {
        return Mat4::IDENTITY;
    };
    let axis = match axis_toks.as_slice() {
        [] => Vec3::Z,
        [only] => match only.to_ascii_lowercase().as_str() {
            "x" => Vec3::X,
            "y" => Vec3::Y,
            _ => Vec3::Z,
        },
        [x, y, z] => {
            let xv: f32 = x.trim().parse().unwrap_or(0.0);
            let yv: f32 = y.trim().parse().unwrap_or(0.0);
            let zv: f32 = z.trim().parse().unwrap_or(0.0);
            Vec3::new(xv, yv, zv).normalize_or_zero()
        }
        _ => Vec3::Z,
    };
    if axis.length_squared() < 1e-9 {
        return Mat4::IDENTITY;
    }
    Mat4::from_axis_angle(axis, angle.to_radians())
}

/// `translate * rotate * scale` composition for a style (identity when
/// the properties are absent). Percentages in `translate` resolve
/// against the style's reference box.
pub fn individual_transform_matrix(style: &Style, w: f32, h: f32) -> Mat4 {
    let mut m = Mat4::IDENTITY;
    if let Some(t) = style.translate.as_deref() {
        let reference = reference_rect(style, w, h, None);
        m = m * translate_matrix(t, reference.2, reference.3);
    }
    if let Some(r) = style.rotate.as_deref() {
        m = m * rotate_matrix(r);
    }
    if let Some(s) = style.scale.as_deref() {
        m = m * scale_matrix(s);
    }
    m
}

// ---------------------------------------------------------------------------
// Motion-path geometry -> flattened segments
// ---------------------------------------------------------------------------

fn shape_inner<'a>(tok: &'a str, name: &str) -> Option<&'a str> {
    let t = tok.trim();
    let prefix = format!("{name}(");
    if t.to_ascii_lowercase().starts_with(&prefix) && t.ends_with(')') {
        Some(&t[prefix.len()..t.len() - 1])
    } else {
        None
    }
}

fn split_box_suffix(value: &str) -> (String, Option<String>) {
    let toks = split_top_level_ws(value.trim());
    if toks.len() > 1 {
        let last = toks.last().map(|t| t.to_ascii_lowercase()).unwrap_or_default();
        if BOX_KEYWORDS.contains(&last.as_str()) {
            return (toks[..toks.len() - 1].join(" "), Some(last));
        }
    }
    (value.trim().to_string(), None)
}

fn extract_quoted(s: &str) -> Option<String> {
    let (open, quote) = s
        .char_indices()
        .find(|(_, c)| *c == '\'' || *c == '"')?;
    let rest = &s[open + quote.len_utf8()..];
    let close = rest.rfind(quote)?;
    Some(rest[..close].to_string())
}

type Pt = (f32, f32);

fn push_quad(segs: &mut Vec<(Pt, Pt)>, from: Pt, ctrl: Pt, to: Pt) {
    let steps = 24;
    let mut prev = from;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let p = (
            mt * mt * from.0 + 2.0 * mt * t * ctrl.0 + t * t * to.0,
            mt * mt * from.1 + 2.0 * mt * t * ctrl.1 + t * t * to.1,
        );
        segs.push((prev, p));
        prev = p;
    }
}

fn push_cubic(segs: &mut Vec<(Pt, Pt)>, from: Pt, c1: Pt, c2: Pt, to: Pt) {
    let steps = 24;
    let mut prev = from;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let mt = 1.0 - t;
        let a = mt * mt * mt;
        let b = 3.0 * mt * mt * t;
        let c = 3.0 * mt * t * t;
        let d = t * t * t;
        let p = (
            a * from.0 + b * c1.0 + c * c2.0 + d * to.0,
            a * from.1 + b * c1.1 + c * c2.1 + d * to.1,
        );
        segs.push((prev, p));
        prev = p;
    }
}

fn push_arc(
    segs: &mut Vec<(Pt, Pt)>,
    from: Pt,
    rx_in: f32,
    ry_in: f32,
    phi_deg: f32,
    large_arc: bool,
    sweep: bool,
    to: Pt,
) {
    let (x0, y0) = from;
    let (x1, y1) = to;
    let mut rx = rx_in.abs().max(1e-6);
    let mut ry = ry_in.abs().max(1e-6);
    let phi = phi_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx = (x0 - x1) / 2.0;
    let dy = (y0 - y1) / 2.0;
    let x1p = cos_phi * dx + sin_phi * dy;
    let y1p = -sin_phi * dx + cos_phi * dy;
    let lam = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lam > 1.0 {
        let s = lam.sqrt();
        rx *= s;
        ry *= s;
    }
    let num = (rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p).max(0.0);
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let mut co = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    if large_arc == sweep {
        co = -co;
    }
    let cxp = co * rx * y1p / ry;
    let cyp = -co * ry * x1p / rx;
    let cx = cos_phi * cxp - sin_phi * cyp + (x0 + x1) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y0 + y1) / 2.0;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = (ux * vx + uy * vy) / ((ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt()).max(1e-9);
        let fa = dot.clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 { -fa } else { fa }
    };
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if !sweep && dtheta > 0.0 {
        dtheta -= 2.0 * std::f32::consts::PI;
    } else if sweep && dtheta < 0.0 {
        dtheta += 2.0 * std::f32::consts::PI;
    }
    let steps = (dtheta.abs() / (std::f32::consts::PI / 12.0)).ceil().clamp(4.0, 64.0) as usize;
    let mut prev = from;
    for i in 1..=steps {
        let theta = theta1 + dtheta * i as f32 / steps as f32;
        let (sin_t, cos_t) = theta.sin_cos();
        let p = (
            cx + rx * cos_t * cos_phi - ry * sin_t * sin_phi,
            cy + rx * cos_t * sin_phi + ry * sin_t * cos_phi,
        );
        segs.push((prev, p));
        prev = p;
    }
}

#[derive(Clone, Copy)]
enum PathTok {
    Cmd(char),
    Num(f32),
}

fn tokenize_svg_path(d: &str) -> Option<Vec<PathTok>> {
    let chars: Vec<char> = d.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            toks.push(PathTok::Cmd(c));
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' || c == '-' || c == '+' {
            let start = i;
            if c == '-' || c == '+' {
                i += 1;
            }
            let mut seen_digit = false;
            let mut seen_dot = false;
            while i < chars.len() {
                if chars[i].is_ascii_digit() {
                    seen_digit = true;
                    i += 1;
                } else if chars[i] == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else if (chars[i] == 'e' || chars[i] == 'E')
                    && seen_digit
                    && matches!(chars.get(i + 1), Some(d) if d.is_ascii_digit())
                {
                    i += 1;
                } else {
                    break;
                }
            }
            if !seen_digit {
                return None;
            }
            let v: f32 = chars[start..i].iter().collect::<String>().parse().ok()?;
            toks.push(PathTok::Num(v));
            continue;
        }
        if c == ',' || c.is_whitespace() {
            i += 1;
            continue;
        }
        return None;
    }
    Some(toks)
}

fn svg_path_segments(d: &str) -> Option<(Vec<(Pt, Pt)>, bool)> {
    let toks = tokenize_svg_path(d)?;
    let arity = |cmd: char| -> usize {
        match cmd.to_ascii_uppercase() {
            'Z' => 0,
            'H' | 'V' => 1,
            'M' | 'L' | 'T' => 2,
            'S' | 'Q' => 4,
            'C' => 6,
            'A' => 7,
            _ => usize::MAX,
        }
    };
    let mut segs: Vec<(Pt, Pt)> = Vec::new();
    let mut closed = false;
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut prev_cubic_ctrl: Option<Pt> = None;
    let mut prev_quad_ctrl: Option<Pt> = None;
    let mut current_cmd: Option<char> = None;
    let mut first_moveto = false;
    let mut pos = 0usize;
    while pos < toks.len() {
        match toks[pos] {
            PathTok::Cmd(c) => {
                if arity(c) == usize::MAX {
                    return None;
                }
                current_cmd = Some(c);
                first_moveto = c == 'M' || c == 'm';
                pos += 1;
                if c == 'Z' || c == 'z' {
                    if (cx, cy) != (sx, sy) {
                        segs.push(((cx, cy), (sx, sy)));
                    }
                    closed = true;
                    cx = sx;
                    cy = sy;
                    current_cmd = None;
                    continue;
                }
            }
            PathTok::Num(_) => {
                if current_cmd.is_none() {
                    return None;
                }
            }
        }
        let cmd = current_cmd?;
        let upper = cmd.to_ascii_uppercase();
        let relative = cmd.is_ascii_lowercase();
        let n = arity(cmd);
        if pos + n > toks.len() {
            return None;
        }
        let mut params: Vec<f32> = Vec::with_capacity(n);
        for k in 0..n {
            match toks[pos + k] {
                PathTok::Num(v) => params.push(v),
                PathTok::Cmd(_) => return None,
            }
        }
        pos += n;
        let rel_pt = |x: f32, y: f32| -> Pt {
            if relative {
                (cx + x, cy + y)
            } else {
                (x, y)
            }
        };
        match upper {
            'M' => {
                let p = rel_pt(params[0], params[1]);
                if first_moveto {
                    sx = p.0;
                    sy = p.1;
                    first_moveto = false;
                }
                cx = p.0;
                cy = p.1;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'L' => {
                let p = rel_pt(params[0], params[1]);
                segs.push(((cx, cy), p));
                cx = p.0;
                cy = p.1;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'H' => {
                let x = if relative { cx + params[0] } else { params[0] };
                segs.push(((cx, cy), (x, cy)));
                cx = x;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'V' => {
                let y = if relative { cy + params[0] } else { params[0] };
                segs.push(((cx, cy), (cx, y)));
                cy = y;
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
            }
            'C' => {
                let c1 = rel_pt(params[0], params[1]);
                let c2 = rel_pt(params[2], params[3]);
                let p = rel_pt(params[4], params[5]);
                push_cubic(&mut segs, (cx, cy), c1, c2, p);
                prev_cubic_ctrl = Some(c2);
                prev_quad_ctrl = None;
                cx = p.0;
                cy = p.1;
            }
            'S' => {
                let c1 = match prev_cubic_ctrl {
                    Some(ctrl) => (2.0 * cx - ctrl.0, 2.0 * cy - ctrl.1),
                    None => (cx, cy),
                };
                let c2 = rel_pt(params[0], params[1]);
                let p = rel_pt(params[2], params[3]);
                push_cubic(&mut segs, (cx, cy), c1, c2, p);
                prev_cubic_ctrl = Some(c2);
                prev_quad_ctrl = None;
                cx = p.0;
                cy = p.1;
            }
            'Q' => {
                let ctrl = rel_pt(params[0], params[1]);
                let p = rel_pt(params[2], params[3]);
                push_quad(&mut segs, (cx, cy), ctrl, p);
                prev_quad_ctrl = Some(ctrl);
                prev_cubic_ctrl = None;
                cx = p.0;
                cy = p.1;
            }
            'T' => {
                let ctrl = match prev_quad_ctrl {
                    Some(ctrl) => (2.0 * cx - ctrl.0, 2.0 * cy - ctrl.1),
                    None => (cx, cy),
                };
                let p = rel_pt(params[0], params[1]);
                push_quad(&mut segs, (cx, cy), ctrl, p);
                prev_quad_ctrl = Some(ctrl);
                prev_cubic_ctrl = None;
                cx = p.0;
                cy = p.1;
            }
            'A' => {
                let p = rel_pt(params[5], params[6]);
                push_arc(
                    &mut segs,
                    (cx, cy),
                    params[0],
                    params[1],
                    params[2],
                    params[3] != 0.0,
                    params[4] != 0.0,
                    p,
                );
                prev_cubic_ctrl = None;
                prev_quad_ctrl = None;
                cx = p.0;
                cy = p.1;
            }
            _ => return None,
        }
    }
    if let (Some(last), Some(first)) = (segs.last(), segs.first()) {
        if last.1 == first.0 {
            closed = true;
        }
    }
    Some((segs, closed))
}

fn shape_at_position(tokens: &[String], reference: (f32, f32, f32, f32)) -> Option<(f32, f32)> {
    let at_idx = tokens.iter().position(|t| t.eq_ignore_ascii_case("at"))?;
    let pos_toks = &tokens[at_idx + 1..];
    let (lx, ly) = resolve_position_point(&pos_toks.join(" "), reference.2, reference.3)?;
    Some((reference.0 + lx, reference.1 + ly))
}

fn shape_radius(tok: Option<&String>, _reference: (f32, f32, f32, f32), _center_local: (f32, f32), basis: f32, axis_min: f32, axis_max: f32) -> f32 {
    match tok.map(|t| t.to_ascii_lowercase()) {
        None => axis_min.min(axis_max).max(0.0),
        Some(kw) if kw == "closest-side" => axis_min.min(axis_max).max(0.0),
        Some(kw) if kw == "farthest-side" => axis_min.max(axis_max).max(0.0),
        Some(ref t) => lp_px(t, basis).max(0.0),
    }
}

fn ellipse_segments(
    inner: &str,
    reference: (f32, f32, f32, f32),
    is_ellipse: bool,
) -> Option<Vec<(Pt, Pt)>> {
    let toks = split_top_level_ws(inner.trim());
    let at_idx = toks.iter().position(|t| t.eq_ignore_ascii_case("at"));
    let radii_toks: &[String] = match at_idx {
        Some(idx) => &toks[..idx],
        None => &toks[..],
    };
    let center = match at_idx {
        Some(_) => shape_at_position(&toks, reference)?,
        None => (reference.0 + reference.2 / 2.0, reference.1 + reference.3 / 2.0),
    };
    let cl = (center.0 - reference.0, center.1 - reference.1);
    let diag_basis = ((reference.2 * reference.2 + reference.3 * reference.3).sqrt()) / std::f32::consts::SQRT_2;
    let (rx, ry) = if is_ellipse {
        let rx = shape_radius(
            radii_toks.first(),
            reference,
            cl,
            reference.2,
            cl.0,
            reference.2 - cl.0,
        );
        let ry = shape_radius(
            radii_toks.get(1),
            reference,
            cl,
            reference.3,
            cl.1,
            reference.3 - cl.1,
        );
        (rx, ry)
    } else {
        if radii_toks.len() > 1 {
            return None;
        }
        let r = shape_radius(
            radii_toks.first(),
            reference,
            cl,
            diag_basis,
            cl.0.min(reference.2 - cl.0).min(cl.1).min(reference.3 - cl.1),
            cl.0.max(reference.2 - cl.0).max(cl.1).max(reference.3 - cl.1),
        );
        (r, r)
    };
    let steps = 72;
    let mut pts: Vec<Pt> = Vec::with_capacity(steps);
    for i in 0..steps {
        let a = 2.0 * std::f32::consts::PI * i as f32 / steps as f32;
        pts.push((center.0 + rx * a.cos(), center.1 + ry * a.sin()));
    }
    let mut segs = Vec::with_capacity(steps);
    for i in 0..steps {
        segs.push((pts[i], pts[(i + 1) % steps]));
    }
    Some(segs)
}

fn rect_segments(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
) -> Vec<(Pt, Pt)> {
    let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
    let mut segs = Vec::with_capacity(4);
    for i in 0..4 {
        segs.push((corners[i], corners[(i + 1) % 4]));
    }
    segs
}

fn inset_like_segments(
    fn_name: &str,
    inner: &str,
    reference: (f32, f32, f32, f32),
) -> Option<Vec<(Pt, Pt)>> {
    let toks: Vec<String> = split_top_level_ws(inner.trim())
        .into_iter()
        .filter(|t| t != "/")
        .collect();
    let round_idx = toks.iter().position(|t| t.eq_ignore_ascii_case("round"));
    let value_toks: &[String] = match round_idx {
        Some(idx) => &toks[..idx],
        None => &toks[..],
    };
    // Corner rounding is ignored for arc-length purposes.
    // shortcut: rounded corners could be sampled as arcs when exact
    // perimeter timing around corners matters.
    let (rx0, ry0, rx1, ry1) = (reference.0, reference.1, reference.0 + reference.2, reference.1 + reference.3);
    match fn_name {
        "inset" => {
            if value_toks.is_empty() || value_toks.len() > 4 {
                return None;
            }
            let v = |i: usize, basis: f32| -> f32 {
                let tok = value_toks
                    .get(i)
                    .unwrap_or(&value_toks[value_toks.len() - 1]);
                lp_px(tok, basis)
            };
            let top = v(0, reference.3);
            let right = v(1, reference.2);
            let bottom = v(2, reference.3);
            let left = v(3, reference.2);
            Some(rect_segments(
                rx0 + left,
                ry0 + top,
                rx1 - right,
                ry1 - bottom,
            ))
        }
        "rect" => {
            if value_toks.len() != 4 {
                return None;
            }
            let comp = |i: usize, basis: f32| -> f32 {
                let t = &value_toks[i];
                if t.eq_ignore_ascii_case("auto") {
                    0.0
                } else {
                    lp_px(t, basis)
                }
            };
            let top = comp(0, reference.3);
            let right = comp(1, reference.2);
            let bottom = comp(2, reference.3);
            let left = comp(3, reference.2);
            Some(rect_segments(
                rx0 + left,
                ry0 + top,
                rx1 - right,
                ry1 - bottom,
            ))
        }
        "xywh" => {
            if value_toks.len() != 4 {
                return None;
            }
            let x = lp_px(&value_toks[0], reference.2);
            let y = lp_px(&value_toks[1], reference.3);
            let w = lp_px(&value_toks[2], reference.2);
            let h = lp_px(&value_toks[3], reference.3);
            Some(rect_segments(
                rx0 + x,
                ry0 + y,
                rx0 + x + w,
                ry0 + y + h,
            ))
        }
        _ => None,
    }
}

fn polygon_segments(inner: &str, reference: (f32, f32, f32, f32)) -> Option<Vec<(Pt, Pt)>> {
    let segments: Vec<String> = split_top_level_commas(inner);
    let mut pts: Vec<Pt> = Vec::new();
    for (idx, seg) in segments.iter().enumerate() {
        let toks = split_top_level_ws(seg.trim());
        if idx == 0 {
            // Optional fill-rule / round header tokens precede the point.
            let mut start = 0usize;
            while start < toks.len() {
                let lower = toks[start].to_ascii_lowercase();
                if lower == "evenodd" || lower == "nonzero" {
                    start += 1;
                } else if lower == "round" {
                    // Skip the round clause (lengths only, optional `/` list).
                    start += 1;
                    while start < toks.len() && lp_pct_px(&toks[start]).is_some() || toks.get(start).is_some_and(|t| t == "/") {
                        start += 1;
                    }
                } else {
                    break;
                }
            }
            if toks.len() - start != 2 {
                if pts.is_empty() && segments.len() == 1 {
                    return None;
                }
                continue;
            }
            let x = lp_px(&toks[start], reference.2);
            let y = lp_px(&toks[start + 1], reference.3);
            pts.push((reference.0 + x, reference.1 + y));
            continue;
        }
        if toks.len() != 2 {
            return None;
        }
        let x = lp_px(&toks[0], reference.2);
        let y = lp_px(&toks[1], reference.3);
        pts.push((reference.0 + x, reference.1 + y));
    }
    if pts.len() < 2 {
        return None;
    }
    let mut segs = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        segs.push((pts[i], pts[(i + 1) % pts.len()]));
    }
    Some(segs)
}

fn ray_segments(
    inner: &str,
    reference: (f32, f32, f32, f32),
    position: Option<(f32, f32)>,
) -> Option<Vec<(Pt, Pt)>> {
    let toks = split_top_level_ws(inner.trim());
    let mut angle: Option<f32> = None;
    let mut size: Option<String> = None;
    let mut contain = false;
    let at_idx = toks.iter().position(|t| t.eq_ignore_ascii_case("at"));
    let mut pos_toks: Vec<String> = Vec::new();
    let classify = |tok: &str, angle: &mut Option<f32>, size: &mut Option<String>, contain: &mut bool| {
        let lower = tok.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner" | "sides"
        ) {
            *size = Some(lower);
        } else if lower == "contain" {
            *contain = true;
        } else if let Some(deg) = angle_deg(tok) {
            *angle = Some(deg);
        }
    };
    let (pre, post): (&[String], &[String]) = match at_idx {
        Some(idx) => (&toks[..idx], &toks[idx + 1..]),
        None => (&toks[..], &[]),
    };
    for tok in pre {
        classify(tok, &mut angle, &mut size, &mut contain);
    }
    let mut rest = post;
    if at_idx.is_some() {
        let mut consumed = 0usize;
        while consumed < rest.len()
            && consumed < 4
            && angle_deg(&rest[consumed]).is_none()
            && !matches!(
                rest[consumed].to_ascii_lowercase().as_str(),
                "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner" | "sides" | "contain"
            )
        {
            pos_toks.push(rest[consumed].clone());
            consumed += 1;
        }
        rest = &post[consumed..];
    }
    for tok in rest {
        classify(tok, &mut angle, &mut size, &mut contain);
    }
    let angle = angle?;
    let origin_local = if !pos_toks.is_empty() {
        resolve_position_point(&pos_toks.join(" "), reference.2, reference.3)?
    } else if let Some((px, py)) = position {
        (px - reference.0, py - reference.1)
    } else {
        (0.0, 0.0)
    };
    let rad = angle.to_radians();
    // CSS ray bearing: 0deg = up, clockwise.
    let dir = (rad.sin(), -rad.cos());
    let (rw, rh) = (reference.2, reference.3);
    let mut t_exit = f32::INFINITY;
    if dir.0 > 1e-9 {
        t_exit = t_exit.min((rw - origin_local.0) / dir.0);
    } else if dir.0 < -1e-9 {
        t_exit = t_exit.min((0.0 - origin_local.0) / dir.0);
    }
    if dir.1 > 1e-9 {
        t_exit = t_exit.min((rh - origin_local.1) / dir.1);
    } else if dir.1 < -1e-9 {
        t_exit = t_exit.min((0.0 - origin_local.1) / dir.1);
    }
    let corners = [(0.0, 0.0), (rw, 0.0), (rw, rh), (0.0, rh)];
    let corner_ts: Vec<f32> = corners
        .iter()
        .map(|c| (c.0 - origin_local.0) * dir.0 + (c.1 - origin_local.1) * dir.1)
        .filter(|t| *t > 0.0)
        .collect();
    let mut t_len = match size.as_deref() {
        Some("farthest-side") => {
            let mut best = 0.0f32;
            for cand in [t_exit] {
                if cand.is_finite() {
                    best = best.max(cand);
                }
            }
            // Farthest side along the ray: exit distance through the far edges.
            let mut far = best;
            if dir.0 > 1e-9 {
                far = far.max((rw - origin_local.0) / dir.0);
            }
            if dir.1 > 1e-9 {
                far = far.max((rh - origin_local.1) / dir.1);
            }
            far
        }
        Some("closest-corner") => corner_ts.iter().cloned().reduce(f32::min).unwrap_or(t_exit),
        Some("farthest-corner") => corner_ts.iter().cloned().reduce(f32::max).unwrap_or(t_exit),
        _ => t_exit, // closest-side / sides / default
    };
    if !t_len.is_finite() || t_len < 0.0 {
        t_len = 0.0;
    }
    if contain && t_len > t_exit && t_exit.is_finite() {
        t_len = t_exit;
    }
    let start = (reference.0 + origin_local.0, reference.1 + origin_local.1);
    let end = (start.0 + dir.0 * t_len, start.1 + dir.1 * t_len);
    if t_len <= 0.0 {
        return Some(Vec::new());
    }
    Some(vec![(start, end)])
}

fn shape_function_segments(inner: &str, reference: (f32, f32, f32, f32)) -> Option<Vec<(Pt, Pt)>> {
    let segments: Vec<String> = split_top_level_commas(inner);
    if segments.len() < 2 {
        return None;
    }
    let pt = |toks: &[String], i: usize, j: usize| -> Option<Pt> {
        Some((
            reference.0 + lp_px(toks.get(i)?, reference.2),
            reference.1 + lp_px(toks.get(j)?, reference.3),
        ))
    };
    let first = split_top_level_ws(segments[0].trim());
    if first.first().map(|t| t.to_ascii_lowercase()) != Some("from".to_string()) {
        // `evenodd from ...` leading form.
        if first.first().map(|t| t.to_ascii_lowercase()) == Some("evenodd".to_string())
            || first.first().map(|t| t.to_ascii_lowercase()) == Some("nonzero".to_string())
        {
            let sub = first[1..].join(" ");
            return shape_function_segments(&format!("{sub}, {}", segments[1..].join(",")), reference);
        }
        return None;
    }
    let mut current = pt(&first, 1, 2)?;
    let start_pt = current;
    let mut segs: Vec<(Pt, Pt)> = Vec::new();
    let mut closed = false;
    for seg in &segments[1..] {
        let toks = split_top_level_ws(seg.trim());
        if toks.is_empty() {
            continue;
        }
        let head = toks[0].to_ascii_lowercase();
        let mode_by = toks.get(1).is_some_and(|t| t.eq_ignore_ascii_case("by"));
        let end_pt = |cur: Pt| -> Option<Pt> {
            let idx = if mode_by { 2 } else { 2 };
            match head.as_str() {
                "hline" => {
                    let v = lp_px(toks.get(idx)?, reference.2);
                    Some((if mode_by { cur.0 + v } else { reference.0 + v }, cur.1))
                }
                "vline" => {
                    let v = lp_px(toks.get(idx)?, reference.3);
                    Some((cur.0, if mode_by { cur.1 + v } else { reference.1 + v }))
                }
                _ => {
                    let dx = lp_px(toks.get(idx)?, reference.2);
                    let dy = lp_px(toks.get(idx + 1)?, reference.3);
                    Some(if mode_by {
                        (cur.0 + dx, cur.1 + dy)
                    } else {
                        (reference.0 + dx, reference.1 + dy)
                    })
                }
            }
        };
        match head.as_str() {
            "move" => {
                current = end_pt(current)?;
            }
            "line" => {
                let target = end_pt(current)?;
                segs.push((current, target));
                current = target;
            }
            "hline" | "vline" => {
                let target = end_pt(current)?;
                segs.push((current, target));
                current = target;
            }
            "close" => {
                if current != start_pt {
                    segs.push((current, start_pt));
                }
                current = start_pt;
                closed = true;
            }
            "curve" | "smooth" => {
                let target = end_pt(current)?;
                // Control points after `with`: one pair (quadratic) or two
                // pairs separated by `/` (cubic).
                let mut controls: Vec<Pt> = Vec::new();
                if let Some(wpos) = toks.iter().position(|t| t.eq_ignore_ascii_case("with")) {
                    let mut k = wpos + 1;
                    while k + 1 < toks.len() {
                        if toks[k] == "/" {
                            k += 1;
                            continue;
                        }
                        if let Some(p) = pt(&toks, k, k + 1) {
                            controls.push(p);
                        }
                        k += 2;
                    }
                }
                if head == "curve" {
                    match controls.len() {
                        0 => segs.push((current, target)),
                        1 => push_quad(&mut segs, current, controls[0], target),
                        _ => push_cubic(&mut segs, current, controls[0], controls[1], target),
                    }
                } else {
                    // Smooth: shortcut cubic with the given control (or the
                    // current point) as the second handle.
                    match controls.len() {
                        0 => segs.push((current, target)),
                        1 => push_cubic(&mut segs, current, current, controls[0], target),
                        _ => push_cubic(&mut segs, current, controls[0], controls[1], target),
                    }
                }
                current = target;
            }
            "arc" => {
                // shortcut: arcs flatten to their chord for arc-length
                // purposes; upgrade to true elliptical sampling if exact
                // on-arc timing ever matters.
                let target = end_pt(current)?;
                segs.push((current, target));
                current = target;
            }
            _ => return None,
        }
        let _ = closed;
    }
    let _ = closed;
    Some(segs)
}

fn build_motion_lut(
    path_value: &str,
    reference: (f32, f32, f32, f32),
    position: Option<(f32, f32)>,
) -> Option<MotionLut> {
    let (shape, _box) = split_box_suffix(path_value);
    let shape = shape.trim();
    if shape.is_empty() || shape.eq_ignore_ascii_case("none") {
        return None;
    }
    let lower = shape.to_ascii_lowercase();
    if lower.starts_with("url(") {
        return None;
    }
    if lower.starts_with("path(") {
        let data = extract_quoted(shape)?;
        let (segs, closed) = svg_path_segments(&data)?;
        return Some(lut_from_segments(segs, closed));
    }
    if lower.starts_with("ray(") {
        let inner = shape_inner(shape, "ray")?;
        let segs = ray_segments(inner, reference, position)?;
        return Some(lut_from_segments(segs, false));
    }
    if lower.starts_with("shape(") {
        let inner = shape_inner(shape, "shape")?;
        let segs = shape_function_segments(inner, reference)?;
        return Some(lut_from_segments(segs, false));
    }
    if lower.starts_with("circle(") {
        let inner = shape_inner(shape, "circle")?;
        let segs = ellipse_segments(inner, reference, false)?;
        return Some(lut_from_segments(segs, true));
    }
    if lower.starts_with("ellipse(") {
        let inner = shape_inner(shape, "ellipse")?;
        let segs = ellipse_segments(inner, reference, true)?;
        return Some(lut_from_segments(segs, true));
    }
    if lower.starts_with("polygon(") {
        let inner = shape_inner(shape, "polygon")?;
        let segs = polygon_segments(inner, reference)?;
        return Some(lut_from_segments(segs, true));
    }
    for name in ["inset", "rect", "xywh"] {
        if lower.starts_with(&format!("{name}(")) {
            let inner = shape_inner(shape, name)?;
            let segs = inset_like_segments(name, inner, reference)?;
            return Some(lut_from_segments(segs, true));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// offset-* composition
// ---------------------------------------------------------------------------

/// Resolves the `offset-position` point (element-local) for a style, or
/// `None` when it is `normal`/`auto`/absent (the reference-box origin).
pub fn offset_position_point(
    style: &Style,
    _w: f32,
    _h: f32,
    reference: (f32, f32, f32, f32),
) -> Option<(f32, f32)> {
    let value = style.offset_position.as_deref()?;
    let t = value.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("normal") || t.eq_ignore_ascii_case("auto") {
        return None;
    }
    let (lx, ly) = resolve_position_point(t, reference.2, reference.3)?;
    Some((reference.0 + lx, reference.1 + ly))
}

/// Matrix for the CSS Motion Path properties: translate so the
/// `offset-anchor` point sits on the sampled path point, rotated by the
/// path tangent plus the `offset-rotate` adjustment. Identity when no
/// motion-path positioning applies.
pub fn offset_matrix(style: &Style, w: f32, h: f32, origin: (f32, f32)) -> Mat4 {
    let path_value = style.offset_path.as_deref().map(|s| s.trim());
    let (shape_part, box_kw) = match path_value {
        Some(v) => split_box_suffix(v),
        None => (String::new(), None),
    };
    let has_path = path_value.is_some_and(|v| {
        !v.is_empty() && !v.eq_ignore_ascii_case("none") && !shape_part.eq_ignore_ascii_case("none")
    });
    let reference = reference_rect(style, w, h, box_kw.as_deref());
    if !has_path {
        // Without a path, only an explicit offset-position shifts the box.
        if let Some(point) = offset_position_point(style, w, h, reference) {
            return Mat4::from_translation(Vec3::new(point.0, point.1, 0.0));
        }
        return Mat4::IDENTITY;
    }
    let path_value = path_value.unwrap_or_default();
    let pos_point = offset_position_point(style, w, h, reference);
    let Some(lut) = cached_motion_lut(path_value, reference, pos_point) else {
        return Mat4::IDENTITY;
    };
    let dist = match style.offset_distance.as_deref() {
        Some(d) => lp_px(d.trim(), lut.total_length()),
        None => 0.0,
    };
    let (sx, sy, tangent) = lut.sample(dist);
    // Anchor: `auto` = transform-origin; explicit positions resolve
    // against the reference box.
    let anchor = match style.offset_anchor.as_deref() {
        Some(a) if !a.trim().eq_ignore_ascii_case("auto") => {
            match resolve_position_point(a.trim(), reference.2, reference.3) {
                Some((lx, ly)) => (reference.0 + lx, reference.1 + ly),
                None => origin,
            }
        }
        _ => origin,
    };
    let rotation = match style.offset_rotate.as_deref() {
        Some(r) => {
            let toks = split_top_level_ws(r.trim());
            let lower_toks: Vec<String> =
                toks.iter().map(|t| t.to_ascii_lowercase()).collect();
            let mut base = tangent;
            let mut fixed: Option<f32> = None;
            let mut seen_kw = false;
            for tok in &lower_toks {
                if tok == "auto" {
                    seen_kw = true;
                } else if tok == "reverse" {
                    base = tangent + 180.0;
                    seen_kw = true;
                } else if let Some(deg) = angle_deg(tok) {
                    fixed = Some(deg);
                }
            }
            if let Some(deg) = fixed {
                if seen_kw {
                    base + deg
                } else {
                    deg
                }
            } else {
                base
            }
        }
        None => tangent,
    };
    Mat4::from_translation(Vec3::new(sx, sy, 0.0))
        * Mat4::from_rotation_z(rotation.to_radians())
        * Mat4::from_translation(Vec3::new(-anchor.0, -anchor.1, 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style_with(path: &str) -> Style {
        let mut s = Style::default();
        s.offset_path = Some(path.to_string());
        s
    }

    #[test]
    fn lut_samples_straight_path() {
        let lut = build_motion_lut("path(\"M 0 0 L 200 0\")", (0.0, 0.0, 100.0, 100.0), None)
            .expect("lut");
        assert!((lut.total_length() - 200.0).abs() < 0.01);
        let (x, y, ang) = lut.sample(100.0);
        assert!((x - 100.0).abs() < 0.01 && y.abs() < 0.01 && ang.abs() < 0.01);
        // Open path clamps.
        let (x, _, _) = lut.sample(500.0);
        assert!((x - 200.0).abs() < 0.01);
    }

    #[test]
    fn lut_cache_reuses_arc() {
        let a = cached_motion_lut("path(\"M 0 0 L 10 0\")", (0.0, 0.0, 50.0, 50.0), None)
            .expect("lut a");
        let b = cached_motion_lut("path(\"M 0 0 L 10 0\")", (0.0, 0.0, 50.0, 50.0), None)
            .expect("lut b");
        assert!(Arc::ptr_eq(&a, &b), "identical path must reuse the cached LUT");
        let c = cached_motion_lut("path(\"M 0 0 L 20 0\")", (0.0, 0.0, 50.0, 50.0), None)
            .expect("lut c");
        assert!(!Arc::ptr_eq(&a, &c));
    }

    #[test]
    fn composition_order_translate_rotate_scale() {
        // CSS Transforms 2: translate, then rotate, then scale (matrix
        // product translate * rotate * scale applied to the point).
        let mut s = Style::default();
        s.translate = Some("10px 0px".to_string());
        s.rotate = Some("90deg".to_string());
        s.scale = Some("2".to_string());
        let m = individual_transform_matrix(&s, 100.0, 100.0);
        let p = m.transform_point3(Vec3::new(1.0, 0.0, 0.0));
        // scale: (2,0); rotate 90deg (clockwise in y-down): (0,2); translate: (10,2)
        assert!((p.x - 10.0).abs() < 1e-4, "x={}", p.x);
        assert!((p.y - 2.0).abs() < 1e-4, "y={}", p.y);
    }

    #[test]
    fn offset_distance_animates_along_path() {
        let mut s = style_with("path(\"M 0 0 L 200 0\")");
        s.offset_anchor = Some("0px 0px".to_string());
        s.offset_distance = Some("100px".to_string());
        let m = offset_matrix(&s, 50.0, 50.0, (25.0, 25.0));
        let p = m.transform_point3(Vec3::new(0.0, 0.0, 0.0));
        assert!((p.x - 100.0).abs() < 0.01 && p.y.abs() < 0.01, "p={p:?}");

        s.offset_distance = Some("50%".to_string());
        let m = offset_matrix(&s, 50.0, 50.0, (25.0, 25.0));
        let p = m.transform_point3(Vec3::new(0.0, 0.0, 0.0));
        assert!((p.x - 100.0).abs() < 0.01, "50% of 200px path: p={p:?}");
    }

    #[test]
    fn ray_path_samples_along_bearing() {
        // 90deg ray points right (+x) from the offset-position origin.
        let lut = build_motion_lut("ray(90deg sides)", (0.0, 0.0, 100.0, 50.0), None)
            .expect("ray lut");
        let (x, y, ang) = lut.sample(30.0);
        assert!((x - 30.0).abs() < 0.01 && y.abs() < 0.01, "sample=({x},{y},{ang})");
    }
}
