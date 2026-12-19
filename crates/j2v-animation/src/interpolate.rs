use std::collections::HashSet;

use j2v_types::animation::PropertyAnimation;
use j2v_types::style::{
    AlignItems, AlignSelf, BoxSizing, FontStyle, FontWeight, GridAutoFlow,
    GridPlacementValue, GridTemplateAreasValue, MixBlendMode, ObjectFit, Overflow, Perspective,
    Style, TextDecoration, Visibility, WordBreak,
};
use j2v_types::values::{BoxEdges, Color, LengthPercentage, LengthPercentageAuto};
use crate::color::{lerp_color, ColorLerpOpts, ColorSpace, HueInterp};
use crate::easing::Easing;
use crate::transform::{parse_px_or_float, DecomposedTransform};

#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    Text(String),
    Num(f32),
}

/// Tokenizes a CSS value string into text parts and numeric tokens.
pub fn tokenize_css(s: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    let mut cur_text = String::new();

    while i < chars.len() {
        let c = chars[i];
        let is_sign = (c == '-' || c == '+')
            && i + 1 < chars.len()
            && (chars[i + 1].is_ascii_digit() || chars[i + 1] == '.');
        let is_start_num = c.is_ascii_digit()
            || is_sign
            || (c == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit());

        if is_start_num {
            if !cur_text.is_empty() {
                tokens.push(Token::Text(std::mem::take(&mut cur_text)));
            }
            let start = i;
            if c == '-' || c == '+' {
                i += 1;
            }
            let mut seen_dot = false;
            while i < chars.len() {
                if chars[i].is_ascii_digit() {
                    i += 1;
                } else if chars[i] == '.' && !seen_dot {
                    seen_dot = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let num_str: String = chars[start..i].iter().collect();
            if let Ok(val) = num_str.parse::<f32>() {
                tokens.push(Token::Num(val));
            } else {
                tokens.push(Token::Text(num_str));
            }
        } else {
            cur_text.push(c);
            i += 1;
        }
    }
    if !cur_text.is_empty() {
        tokens.push(Token::Text(cur_text));
    }
    tokens
}

/// Formats a float cleanly without unnecessary trailing decimals.
pub fn format_num(val: f32) -> String {
    if (val.fract()).abs() < 1e-4 {
        format!("{}", val.round() as i64)
    } else {
        let s = format!("{:.3}", val);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Parses time strings (e.g. "0.5s", "500ms", "30f", "2.0") into seconds.
pub fn parse_time_secs(s: &str, fps: f32) -> f32 {
    let s = s.trim();
    if let Some(rest) = s.strip_suffix("ms") {
        rest.parse::<f32>().unwrap_or(0.0) / 1000.0
    } else if let Some(rest) = s.strip_suffix('s') {
        rest.parse::<f32>().unwrap_or(0.0)
    } else if let Some(rest) = s.strip_suffix('f') {
        rest.parse::<f32>().unwrap_or(0.0) / fps.max(1.0)
    } else {
        s.parse::<f32>().unwrap_or(0.0)
    }
}

pub fn parse_length_percentage(s: &str) -> Option<LengthPercentage> {
    j2v_types::values::parse_length_token(s.trim()).ok()
}

pub fn parse_length_percentage_auto(s: &str) -> Option<LengthPercentageAuto> {
    let trimmed = s.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        Some(LengthPercentageAuto::Auto)
    } else {
        parse_length_percentage(trimmed).map(|lp| match lp {
            LengthPercentage::Points(p) => LengthPercentageAuto::Points(p),
            LengthPercentage::Percent(p) => LengthPercentageAuto::Percent(p),
            LengthPercentage::Relative(rel) => LengthPercentageAuto::Relative(rel),
            LengthPercentage::Calc(c) => LengthPercentageAuto::Calc(c),
        })
    }
}

pub fn format_length_percentage(lp: LengthPercentage) -> String {
    match lp {
        LengthPercentage::Points(p) => format!("{}px", p),
        LengthPercentage::Percent(p) => format!("{}%", p * 100.0),
        LengthPercentage::Relative(rel) => rel.to_string(),
        LengthPercentage::Calc(c) => c.to_css_string(),
    }
}

pub fn format_length_percentage_auto(lpa: LengthPercentageAuto) -> String {
    match lpa {
        LengthPercentageAuto::Auto => "auto".to_string(),
        LengthPercentageAuto::Points(p) => format!("{}px", p),
        LengthPercentageAuto::Percent(p) => format!("{}%", p * 100.0),
        LengthPercentageAuto::Relative(rel) => rel.to_string(),
        LengthPercentageAuto::Calc(c) => c.to_css_string(),
    }
}

/// Formats box edges using the shortest CSS shorthand that preserves them.
fn format_box_edges(edges: &BoxEdges) -> String {
    let top = format_length_percentage(edges.top.clone());
    let right = format_length_percentage(edges.right.clone());
    let bottom = format_length_percentage(edges.bottom.clone());
    let left = format_length_percentage(edges.left.clone());

    if edges.is_uniform() {
        top
    } else if edges.top == edges.bottom && edges.right == edges.left {
        format!("{} {}", top, right)
    } else {
        format!("{} {} {} {}", top, right, bottom, left)
    }
}

/// Parses an aspect ratio from a number, `"W/H"`, or `"W:H"`.
fn parse_aspect_ratio(s: &str) -> Option<f32> {
    let trimmed = s.trim();
    let split = trimmed
        .split_once('/')
        .or_else(|| trimmed.split_once(':'));
    if let Some((w, h)) = split {
        let w = w.trim().parse::<f32>().ok()?;
        let h = h.trim().parse::<f32>().ok()?;
        if h == 0.0 {
            return None;
        }
        Some(w / h)
    } else {
        trimmed.parse::<f32>().ok()
    }
}

fn object_fit_name(fit: ObjectFit) -> &'static str {
    match fit {
        ObjectFit::Fill => "fill",
        ObjectFit::Contain => "contain",
        ObjectFit::Cover => "cover",
        ObjectFit::None => "none",
        ObjectFit::ScaleDown => "scale-down",
    }
}

/// Interpolates two CSS string representations (colors, transforms, lengths, etc.).
pub fn lerp_css_string(s1: &str, s2: &str, t: f32) -> String {
    lerp_css_string_with_opts(s1, s2, t, ColorLerpOpts::default())
}

/// Same as [`lerp_css_string`] with explicit perceptual color options.
pub fn lerp_css_string_with_opts(
    s1: &str,
    s2: &str,
    t: f32,
    opts: ColorLerpOpts,
) -> String {
    let t = t.clamp(0.0, 1.0);
    let trimmed1 = s1.trim();
    let trimmed2 = s2.trim();

    // 1. Color interpolation in Oklab. Let the parser decide for any value
    // that actually looks like a color; requiring at least one letter (or a
    // leading `#`) keeps plain numbers such as `300` from being mistaken for
    // 3-digit hex while still accepting every notation `Color::parse` knows.
    let is_color_value = |s: &str| {
        s.starts_with('#') || s.chars().any(|c| c.is_ascii_alphabetic())
    };
    if is_color_value(trimmed1) && is_color_value(trimmed2) {
        if let (Some(c1), Some(c2)) = (Color::parse(trimmed1), Color::parse(trimmed2)) {
            let c = lerp_color(c1, c2, t, opts);
            return c.to_string();
        }
    }

    // 1b. `<position>` interpolation: keyword/offset forms on either side
    // interpolate axis-wise in (percentage, px) space and serialize as
    // calc() sums (`calc(5px + 37.5%)`), matching CSSOM computed values.
    if let Some(v) = lerp_position_value(trimmed1, trimmed2, t) {
        return v;
    }

    // 1b2. Basic-shape `clip-path` interpolation (polygon points + round
    // radii, circle/ellipse radii + positions; mismatched shapes flip
    // discretely at 50%).
    if let Some(v) = lerp_clip_path_value(trimmed1, trimmed2, t) {
        return v;
    }

    // 1c. Filter function-list interpolation against `none` / empty-arg
    // identity forms (`brightness(0) -> none`, `brightness(0) -> brightness()`).
    if let Some(v) = lerp_filter_value(trimmed1, trimmed2, t) {
        return v;
    }

    // 1d. Transform lists interpolate pairwise before the generic token
    // path (which would happily lerp numbers across mismatched function
    // names like `rotateY(...)` -> `rotateX(...)`).
    if is_transform_string(trimmed1) && is_transform_string(trimmed2) {
        if let Some(v) = lerp_transform_value(trimmed1, trimmed2, t) {
            return v;
        }
    }

    // 2. Token-based interpolation for matching structures
    let toks1 = tokenize_css(trimmed1);
    let toks2 = tokenize_css(trimmed2);

    if toks1.len() == toks2.len() {
        let texts_match = toks1.iter().zip(toks2.iter()).all(|(a, b)| match (a, b) {
            (Token::Text(t1), Token::Text(t2)) => {
                if t1.eq_ignore_ascii_case(t2) {
                    true
                } else {
                    let u1 = t1.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
                    let u2 = t2.trim_start_matches(|c: char| c.is_ascii_alphabetic() || c == '%');
                    u1.eq_ignore_ascii_case(u2)
                }
            }
            (Token::Num(_), Token::Num(_)) => true,
            _ => false,
        });

        if texts_match {
            let mut res = String::new();
            for (a, b) in toks1.iter().zip(toks2.iter()) {
                match (a, b) {
                    (Token::Text(t1), Token::Text(t2)) => {
                        if t1.len() >= t2.len() {
                            res.push_str(t1);
                        } else {
                            res.push_str(t2);
                        }
                    }
                    (Token::Num(n1), Token::Num(n2)) => {
                        let v = n1 + (n2 - n1) * t;
                        res.push_str(&format_num(v));
                    }
                    _ => {}
                }
            }
            return res;
        }
    }

fn split_top_level_whitespace(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for ch in s.chars() {
        match ch {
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
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn position_keyword_name(token: &str) -> Option<&'static str> {
    match token.to_ascii_lowercase().as_str() {
        "left" => Some("left"),
        "right" => Some("right"),
        "top" => Some("top"),
        "bottom" => Some("bottom"),
        "center" => Some("center"),
        _ => None,
    }
}

/// `(is_x_axis, base_percent)` for a side keyword.
fn position_base(kw: &str) -> (bool, f32) {
    match kw {
        "left" => (true, 0.0),
        "right" => (true, 100.0),
        "top" => (false, 0.0),
        "bottom" => (false, 100.0),
        _ => (true, 50.0),
    }
}

/// A position component token as `(percent, px)`; relative units must
/// already be resolved (keyframe values are). `None` if unrecognized.
fn position_token_axis(token: &str) -> Option<(f32, f32)> {
    let t = token.trim();
    if let Some(pct) = t.strip_suffix('%') {
        if !t.contains('(') {
            return pct.trim().parse::<f32>().ok().map(|v| (v, 0.0));
        }
    }
    match crate::interpolate::parse_length_percentage(t) {
        Some(LengthPercentage::Points(px)) => Some((0.0, px)),
        Some(LengthPercentage::Percent(p)) => Some((p * 100.0, 0.0)),
        Some(LengthPercentage::Calc(calc)) if !calc.is_general() && calc.min_px.is_none() && calc.max_px.is_none() => {
            Some((calc.pct * 100.0, calc.px))
        }
        _ => None,
    }
}

fn position_with_offset(base_percent: f32, offset: &str) -> Option<(f32, f32)> {
    let (op, ox) = position_token_axis(offset)?;
    Some(if base_percent >= 100.0 {
        (100.0 - op, -ox)
    } else if base_percent <= 0.0 {
        (op, ox)
    } else {
        return None;
    })
}

/// Parses a single-layer `<position>` into per-axis `(percent, px)` pairs.
fn parse_position_axes(s: &str) -> Option<((f32, f32), (f32, f32))> {
    let tokens = split_top_level_whitespace(s.trim());
    let kw = |i: usize| tokens.get(i).and_then(|t| position_keyword_name(t));
    let val = |i: usize| tokens.get(i).and_then(|t| position_token_axis(t));
    let center = (50.0, 0.0);
    match tokens.len() {
        1 => {
            if let Some(k) = kw(0) {
                let (is_x, base) = position_base(k);
                return Some(if k == "center" {
                    (center, center)
                } else if is_x {
                    ((base, 0.0), center)
                } else {
                    (center, (base, 0.0))
                });
            }
            Some((val(0)?, center))
        }
        2 => {
            let (k0, k1, v0, v1) = (kw(0), kw(1), val(0), val(1));
            match (k0, k1, v0, v1) {
                (Some(a), Some(b), _, _) => {
                    let (ax, ba) = position_base(a);
                    let (bx, bb) = position_base(b);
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
                    let (is_x, base) = position_base(a);
                    if a == "center" {
                        Some((center, v))
                    } else if is_x {
                        Some(((base, 0.0), v))
                    } else {
                        Some((v, (base, 0.0)))
                    }
                }
                (None, Some(b), Some(v), _) => {
                    let (is_x, base) = position_base(b);
                    if b == "center" {
                        Some((v, center))
                    } else if is_x {
                        Some(((base, 0.0), v))
                    } else {
                        Some((v, (base, 0.0)))
                    }
                }
                (None, None, Some(x), Some(y)) => Some((x, y)),
                _ => None,
            }
        }
        3 => {
            if let (Some(a), Some(off), Some(b)) = (kw(0), tokens.get(1), kw(2)) {
                if a != "center" {
                    let (a_is_x, a_base) = position_base(a);
                    let (b_is_x, b_base) = position_base(b);
                    if b == "center" || b_is_x != a_is_x {
                        let with_off = position_with_offset(a_base, off)?;
                        let other = if b == "center" { center } else { (b_base, 0.0) };
                        return Some(if a_is_x { (with_off, other) } else { (other, with_off) });
                    }
                }
            }
            if let (Some(a), Some(b), Some(off)) = (kw(0), kw(1), tokens.get(2)) {
                if b != "center" {
                    let (a_is_x, a_base) = position_base(a);
                    let (b_is_x, b_base) = position_base(b);
                    if a == "center" || b_is_x != a_is_x {
                        let with_off = position_with_offset(b_base, off)?;
                        let other = if a == "center" { center } else { (a_base, 0.0) };
                        return Some(if b_is_x { (with_off, other) } else { (other, with_off) });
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
            let (a_is_x, a_base) = position_base(a);
            let (b_is_x, b_base) = position_base(b);
            if a_is_x == b_is_x {
                return None;
            }
            let va = position_with_offset(a_base, &tokens[1])?;
            let vb = position_with_offset(b_base, &tokens[3])?;
            Some(if a_is_x { (va, vb) } else { (vb, va) })
        }
        _ => None,
    }
}

fn format_interp_axis(a: (f32, f32), b: (f32, f32), t: f32) -> String {
    let pct = a.0 + (b.0 - a.0) * t;
    let px = a.1 + (b.1 - a.1) * t;
    if a.0 == 0.0 && b.0 == 0.0 {
        format!("{}px", format_num(px))
    } else if px == 0.0 {
        format!("{}%", format_num(pct))
    } else if pct == 0.0 {
        format!("calc(0% + {}px)", format_num(px))
    } else {
        format!("calc({}px + {}%)", format_num(px), format_num(pct))
    }
}

fn lerp_position_value(s1: &str, s2: &str, t: f32) -> Option<String> {
    let has_keyword = |s: &str| {
        split_top_level_whitespace(s)
            .iter()
            .any(|tok| position_keyword_name(tok).is_some())
    };
    if !has_keyword(s1) && !has_keyword(s2) {
        return None;
    }
    if s1.contains(',') || s2.contains(',') {
        return None;
    }
    let (x1, y1) = parse_position_axes(s1)?;
    let (x2, y2) = parse_position_axes(s2)?;
    Some(format!(
        "{} {}",
        format_interp_axis(x1, x2, t),
        format_interp_axis(y1, y2, t)
    ))
}

fn split_top_commas(s: &str) -> Vec<String> {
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
                    depth -= 1;
                    cur.push(ch);
                }
                ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
                _ => cur.push(ch),
            },
        }
    }
    out.push(cur);
    out
}

/// Splits a numeric CSS token into `(value, unit)`; `None` for non-numbers.
fn split_numeric_token(tok: &str) -> Option<(f32, String)> {
    let t = tok.trim();
    let mut split_at = t.len();
    for (i, c) in t.char_indices() {
        if !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')) {
            split_at = i;
            break;
        }
        // Exponent marker handling: `e` only continues the number when a
        // digit (or sign+digit) follows.
        if (c == 'e' || c == 'E') && i > 0 {
            let rest = &t[i + 1..];
            let ok = rest.starts_with(|ch: char| ch.is_ascii_digit())
                || ((rest.starts_with('-') || rest.starts_with('+'))
                    && rest[1..].starts_with(|ch: char| ch.is_ascii_digit()));
            if !ok {
                split_at = i;
                break;
            }
        }
    }
    let (num_str, unit) = t.split_at(split_at);
    let v: f32 = num_str.parse().ok()?;
    if !v.is_finite() {
        return None;
    }
    Some((v, unit.trim().to_ascii_lowercase()))
}

fn lerp_numeric_token(a: &str, b: &str, t: f32) -> Option<String> {
    let (va, ua) = split_numeric_token(a)?;
    let (vb, ub) = split_numeric_token(b)?;
    if ua != ub {
        return None;
    }
    Some(format!("{}{}", format_num(va + (vb - va) * t), ua))
}

/// Basic-shape kind of a `clip-path` value (after stripping an optional
/// trailing `<geometry-box>`), or `None` when unrecognized.
fn clip_shape_kind(s: &str) -> Option<(&'static str, &str)> {
    let t = s.trim();
    for (name, _) in [
        ("circle", ()),
        ("ellipse", ()),
        ("polygon", ()),
        ("inset", ()),
        ("xywh", ()),
        ("rect", ()),
        ("path", ()),
    ] {
        let prefix = format!("{name}(");
        if t.to_ascii_lowercase().starts_with(&prefix) {
            return Some((name, t));
        }
    }
    None
}

fn clip_shape_inner<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let t = s.trim();
    let prefix = format!("{name}(");
    if !t.to_ascii_lowercase().starts_with(&prefix) {
        return None;
    }
    // Find the matching close paren for the opening one.
    let open = prefix.len() - 1;
    let bytes = t.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'\'' || b == b'"' {
            quote = Some(b);
        } else if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                return Some(&t[open + 1..i]);
            }
        }
        i += 1;
    }
    None
}

struct ParsedPolygon {
    evenodd: bool,
    round: Option<Vec<String>>,
    points: Vec<(String, String)>,
}

fn parse_polygon_clip(s: &str) -> Option<ParsedPolygon> {
    let inner = clip_shape_inner(s, "polygon")?;
    let segments = split_top_commas(inner);
    if segments.is_empty() {
        return None;
    }
    let first_tokens = split_top_level_whitespace(segments[0].trim());
    let mut idx = 0usize;
    let mut evenodd = false;
    let mut header = false;
    if idx < first_tokens.len() {
        let lower = first_tokens[idx].to_ascii_lowercase();
        if lower == "evenodd" || lower == "nonzero" {
            evenodd = lower == "evenodd";
            idx += 1;
            header = true;
        }
    }
    let mut round: Option<Vec<String>> = None;
    if idx < first_tokens.len() && first_tokens[idx].eq_ignore_ascii_case("round") {
        let radii = &first_tokens[idx + 1..];
        if radii.is_empty() || radii.len() > 4 || radii.iter().any(|r| r == "/") {
            return None;
        }
        round = Some(radii.to_vec());
        header = true;
        idx = first_tokens.len();
    }
    if header && idx < first_tokens.len() {
        return None;
    }
    let point_segs: &[String] = if header { &segments[1..] } else { &segments[..] };
    if point_segs.is_empty() {
        return None;
    }
    let mut points = Vec::with_capacity(point_segs.len());
    for seg in point_segs {
        let toks = split_top_level_whitespace(seg.trim());
        if toks.len() != 2 {
            return None;
        }
        points.push((toks[0].clone(), toks[1].clone()));
    }
    Some(ParsedPolygon {
        evenodd,
        round,
        points,
    })
}

fn expand_radii(radii: &[String]) -> Vec<String> {
    match radii.len() {
        0 => vec!["0px".to_string(); 4],
        1 => vec![radii[0].clone(); 4],
        2 => vec![radii[0].clone(), radii[1].clone(), radii[0].clone(), radii[1].clone()],
        3 => vec![radii[0].clone(), radii[1].clone(), radii[2].clone(), radii[1].clone()],
        _ => radii.to_vec(),
    }
}

fn collapse_radii(radii: &[String]) -> Vec<String> {
    if radii.len() == 4 && radii[0] == radii[1] && radii[1] == radii[2] && radii[2] == radii[3] {
        return vec![radii[0].clone()];
    }
    if radii.len() == 4 && radii[0] == radii[2] && radii[1] == radii[3] {
        return vec![radii[0].clone(), radii[1].clone()];
    }
    if radii.len() == 4 && radii[1] == radii[3] {
        return vec![radii[0].clone(), radii[1].clone(), radii[2].clone()];
    }
    radii.to_vec()
}

fn lerp_polygon_clip(a: &ParsedPolygon, b: &ParsedPolygon, t: f32) -> Option<String> {
    if a.evenodd != b.evenodd || a.points.len() != b.points.len() {
        return None;
    }
    let ra = expand_radii(a.round.as_deref().unwrap_or(&[]));
    let rb = expand_radii(b.round.as_deref().unwrap_or(&[]));
    let mut radii: Vec<String> = Vec::with_capacity(4);
    for (x, y) in ra.iter().zip(rb.iter()) {
        radii.push(lerp_numeric_token(x, y, t)?);
    }
    let radii = if radii.iter().all(|r| {
        split_numeric_token(r).is_some_and(|(v, _)| v == 0.0)
    }) {
        None
    } else {
        Some(collapse_radii(&radii))
    };
    let mut point_strs: Vec<String> = Vec::with_capacity(a.points.len());
    for ((ax, ay), (bx, by)) in a.points.iter().zip(b.points.iter()) {
        point_strs.push(format!(
            "{} {}",
            lerp_numeric_token(ax, bx, t)?,
            lerp_numeric_token(ay, by, t)?
        ));
    }
    if let Some(radii) = radii {
        return Some(format!(
            "polygon({}round {}, {})",
            if a.evenodd { "evenodd " } else { "" },
            radii.join(" "),
            point_strs.join(", ")
        ));
    }
    Some(format!(
        "polygon({}{})",
        if a.evenodd { "evenodd, " } else { "" },
        point_strs.join(", ")
    ))
}

fn split_at_tokens(tokens: &[String]) -> (Vec<String>, Vec<String>) {
    match tokens.iter().position(|x| x.eq_ignore_ascii_case("at")) {
        Some(idx) => (tokens[..idx].to_vec(), tokens[idx + 1..].to_vec()),
        None => (tokens.to_vec(), Vec::new()),
    }
}

fn lerp_circle_ellipse_clip(
    s1: &str,
    s2: &str,
    t: f32,
    is_ellipse: bool,
) -> Option<String> {
    let name = if is_ellipse { "ellipse" } else { "circle" };
    let inner1 = clip_shape_inner(s1, name)?;
    let inner2 = clip_shape_inner(s2, name)?;
    let toks1 = split_top_level_whitespace(inner1.trim());
    let toks2 = split_top_level_whitespace(inner2.trim());
    let (radii1, pos1) = split_at_tokens(&toks1);
    let (radii2, pos2) = split_at_tokens(&toks2);
    let has_pos = !pos1.is_empty() || !pos2.is_empty();
    if radii1.len() != radii2.len() || radii1.len() > 2 {
        return None;
    }
    let mut radii: Vec<String> = Vec::with_capacity(radii1.len());
    for (a, b) in radii1.iter().zip(radii2.iter()) {
        if a.eq_ignore_ascii_case(b)
            && matches!(a.to_ascii_lowercase().as_str(), "closest-side" | "farthest-side")
        {
            radii.push(a.to_ascii_lowercase());
        } else {
            radii.push(lerp_numeric_token(a, b, t)?);
        }
    }
    let pos_str = if has_pos {
        let axes1 = parse_position_axes(&pos1.join(" ")).unwrap_or(((50.0, 0.0), (50.0, 0.0)));
        let axes2 = parse_position_axes(&pos2.join(" ")).unwrap_or(((50.0, 0.0), (50.0, 0.0)));
        format!(
            " at {} {}",
            format_interp_axis(axes1.0, axes2.0, t),
            format_interp_axis(axes1.1, axes2.1, t)
        )
    } else {
        String::new()
    };
    Some(format!("{name}({}{pos_str})", radii.join(" ")))
}

/// Splits off a trailing `<geometry-box>` token after the shape's closing
/// paren. Returns `(shape_text, suffix)` with suffix lowercased ("" when
/// absent).
fn clip_shape_split_suffix(s: &str) -> (&str, String) {
    let t = s.trim();
    let Some(open) = t.find('(') else {
        return (t, String::new());
    };
    let bytes = t.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    let mut i = open;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else if b == b'\'' || b == b'"' {
            quote = Some(b);
        } else if b == b'(' {
            depth += 1;
        } else if b == b')' {
            depth -= 1;
            if depth == 0 {
                let rest = t[i + 1..].trim();
                let suffix = rest.to_ascii_lowercase();
                const BOXES: [&str; 8] = [
                    "margin-box",
                    "border-box",
                    "padding-box",
                    "content-box",
                    "fill-box",
                    "stroke-box",
                    "view-box",
                    "half-border-box",
                ];
                if BOXES.contains(&suffix.as_str()) {
                    return (&t[..i + 1], suffix);
                }
                return (t, String::new());
            }
        }
        i += 1;
    }
    (t, String::new())
}

fn clip_serialize_with_suffix(shape: &str, suffix: &str) -> String {
    if suffix.is_empty() || suffix == "border-box" {
        shape.to_string()
    } else {
        format!("{shape} {suffix}")
    }
}

fn lerp_clip_path_value(s1: &str, s2: &str, t: f32) -> Option<String> {
    let (shape1, suffix1) = clip_shape_split_suffix(s1);
    let (shape2, suffix2) = clip_shape_split_suffix(s2);
    let (kind1, _) = clip_shape_kind(shape1)?;
    let (kind2, _) = clip_shape_kind(shape2)?;
    if kind1 != kind2 || suffix1 != suffix2 {
        // Mismatched shapes or reference boxes interpolate discretely.
        return Some(if t < 0.5 {
            clip_serialize_with_suffix(shape1, &suffix1)
        } else {
            clip_serialize_with_suffix(shape2, &suffix2)
        });
    }
    let lerped = match kind1 {
        "polygon" => {
            let a = parse_polygon_clip(shape1)?;
            let b = parse_polygon_clip(shape2)?;
            lerp_polygon_clip(&a, &b, t)?
        }
        "circle" => lerp_circle_ellipse_clip(shape1, shape2, t, false)?,
        "ellipse" => lerp_circle_ellipse_clip(shape1, shape2, t, true)?,
        _ => return None,
    };
    Some(clip_serialize_with_suffix(&lerped, &suffix1))
}

const FILTER_FUNCTIONS: [&str; 10] = [
    "blur",
    "brightness",
    "contrast",
    "drop-shadow",
    "grayscale",
    "hue-rotate",
    "invert",
    "opacity",
    "saturate",
    "sepia",
];

/// Omitted-argument default for filter functions (`grayscale()` == 1),
/// distinct from the `none` identity (`grayscale` behaves as 0 there).
fn filter_default_token(name: &str, counterpart: &str) -> Option<String> {
    let is_pct = counterpart.trim().ends_with('%');
    Some(match name {
        "brightness" | "contrast" | "saturate" | "opacity" | "grayscale" | "invert" | "sepia" => {
            if is_pct { "100%" } else { "1" }
        }
        "blur" => "0px",
        "hue-rotate" => "0deg",
        _ => return None,
    }
    .to_string())
}

fn filter_identity_token(name: &str, counterpart: &str) -> Option<String> {
    let is_pct = counterpart.trim().ends_with('%');
    Some(match name {
        "brightness" | "contrast" | "saturate" | "opacity" => {
            if is_pct { "100%" } else { "1" }
        }
        "grayscale" | "invert" | "sepia" => {
            if is_pct { "0%" } else { "0" }
        }
        "blur" => "0px",
        "hue-rotate" => "0deg",
        _ => return None,
    }
    .to_string())
}

/// Parses a whitespace-separated function list; `None` for `none` itself
/// (handled by the caller) or any non-function content.
fn parse_css_function_list(s: &str) -> Option<Vec<(String, Vec<String>)>> {
    let t = s.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("none") {
        return None;
    }
    let mut functions = Vec::new();
    let mut rest = t;
    loop {
        let open = rest.find('(')?;
        let name = rest[..open].trim();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return None;
        }
        let mut depth = 0i32;
        let mut close = None;
        for (idx, ch) in rest.char_indices().skip(open) {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(idx);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close?;
        let inner = &rest[open + 1..close];
        let mut args = Vec::new();
        let mut cur = String::new();
        let mut d = 0i32;
        for ch in inner.chars() {
            match ch {
                '(' => {
                    d += 1;
                    cur.push(ch);
                }
                ')' => {
                    d -= 1;
                    cur.push(ch);
                }
                ',' if d == 0 => {
                    args.push(cur.trim().to_string());
                    cur.clear();
                }
                c => cur.push(c),
            }
        }
        args.push(cur.trim().to_string());
        if args.len() == 1 && args[0].is_empty() {
            args.clear();
        }
        functions.push((name.to_ascii_lowercase(), args));
        rest = rest[close + 1..].trim();
        if rest.is_empty() {
            break;
        }
    }
    Some(functions)
}

fn lerp_filter_value(s1: &str, s2: &str, t: f32) -> Option<String> {
    let is_none = |s: &str| s.trim().eq_ignore_ascii_case("none");
    let list1 = parse_css_function_list(s1);
    let list2 = parse_css_function_list(s2);
    let (mut list1, mut list2) = match (is_none(s1), is_none(s2), list1, list2) {
        (true, false, _, Some(l2)) => {
            let identity: Option<Vec<(String, Vec<String>)>> = l2
                .iter()
                .map(|(name, args)| {
                    let counterpart = args.first().cloned().unwrap_or_default();
                    filter_identity_token(name, &counterpart)
                        .map(|tok| (name.clone(), vec![tok]))
                })
                .collect();
            (identity?, l2)
        }
        (false, true, Some(l1), _) => {
            let identity: Option<Vec<(String, Vec<String>)>> = l1
                .iter()
                .map(|(name, args)| {
                    let counterpart = args.first().cloned().unwrap_or_default();
                    filter_identity_token(name, &counterpart)
                        .map(|tok| (name.clone(), vec![tok]))
                })
                .collect();
            (l1, identity?)
        }
        (false, false, Some(l1), Some(l2)) => (l1, l2),
        _ => return None,
    };
    for (name, _) in list1.iter().chain(list2.iter()) {
        if !FILTER_FUNCTIONS.contains(&name.as_str()) {
            return None;
        }
    }
    if list1.len() != list2.len() {
        // Pad the shorter list with identity functions for the missing
        // trailing functions of the longer list.
        let target = list1.len().max(list2.len());
        let pad = |short: &mut Vec<(String, Vec<String>)>, long: &[(String, Vec<String>)]| {
            while short.len() < target {
                let (name, args) = &long[short.len()];
                let counterpart = args.first().cloned().unwrap_or_default();
                let tok = filter_identity_token(name, &counterpart)?;
                short.push((name.clone(), vec![tok]));
            }
            Some(())
        };
        if list1.len() < target {
            pad(&mut list1, &list2.clone())?;
        } else {
            pad(&mut list2, &list1.clone())?;
        }
    }
    if list1.iter().zip(list2.iter()).any(|((n1, _), (n2, _))| n1 != n2) {
        return None;
    }
    let mut out_parts = Vec::new();
    for ((name, args1), (_, args2)) in list1.iter_mut().zip(list2.iter_mut()) {
        if args1.len() != args2.len() {
            // Pad the shorter arg list with identity tokens (e.g. `blur()`
            // vs `blur(10px)`, `translate(10px)`-style omitted defaults).
            let target = args1.len().max(args2.len());
            if target == 0 {
                return None;
            }
            while args1.len() < target {
                let counterpart = args2.get(args1.len()).cloned().unwrap_or_default();
                args1.push(filter_default_token(name, &counterpart)?);
            }
            while args2.len() < target {
                let counterpart = args1.get(args2.len()).cloned().unwrap_or_default();
                args2.push(filter_default_token(name, &counterpart)?);
            }
        }
        let mut arg_parts = Vec::new();
        for (a1, a2) in args1.iter().zip(args2.iter()) {
            let a1 = if a1.trim().is_empty() {
                filter_default_token(name, a2)?
            } else {
                a1.clone()
            };
            let a2 = if a2.trim().is_empty() {
                filter_default_token(name, &a1)?
            } else {
                a2.clone()
            };
            arg_parts.push(lerp_css_string(&a1, &a2, t));
        }
        out_parts.push(format!("{name}({})", arg_parts.join(", ")));
    }
    Some(out_parts.join(" "))
}

/// Numeric-token lerp that adopts the counterpart unit for unitless
/// zeroes (`0` from `0px` serialization vs `80px`).
fn lerp_numeric_token_loose(a: &str, b: &str, t: f32) -> Option<String> {
    let (va, ua) = split_numeric_token(a)?;
    let (vb, ub) = split_numeric_token(b)?;
    let angle_units = ["deg", "grad", "rad", "turn"];
    let unit = if ua == ub {
        ua.clone()
    } else if angle_units.contains(&ua.as_str()) && angle_units.contains(&ub.as_str()) {
        let to_deg = |v: f32, u: &str| match u {
            "grad" => v * 0.9,
            "rad" => v * 57.2957795,
            "turn" => v * 360.0,
            _ => v,
        };
        return Some(format!(
            "{}deg",
            format_num(to_deg(va, &ua) + (to_deg(vb, &ub) - to_deg(va, &ua)) * t)
        ));
    } else if va == 0.0 && ua.is_empty() {
        ub.clone()
    } else if vb == 0.0 && ub.is_empty() {
        ua.clone()
    } else {
        return None;
    };
    Some(format!("{}{}", format_num(va + (vb - va) * t), unit))
}

/// Whitespace/comma structured numeric interpolation for values like
/// `background-size` (`0px 0px` -> `80px 80px`, where `0px` may have
/// serialized as bare `0`). `None` when structures do not align.
fn lerp_whitespace_numeric(s1: &str, s2: &str, t: f32) -> Option<String> {
    let layers1 = split_top_commas(s1);
    let layers2 = split_top_commas(s2);
    if layers1.is_empty() || layers1.len() != layers2.len() {
        return None;
    }
    let mut out_layers = Vec::new();
    for (l1, l2) in layers1.iter().zip(layers2.iter()) {
        let toks1 = split_top_level_whitespace(l1.trim());
        let toks2 = split_top_level_whitespace(l2.trim());
        if toks1.is_empty() || toks1.len() != toks2.len() {
            return None;
        }
        let mut out_toks = Vec::new();
        for (a, b) in toks1.iter().zip(toks2.iter()) {
            if a.eq_ignore_ascii_case(b) {
                out_toks.push(a.clone());
            } else {
                out_toks.push(lerp_numeric_token_loose(a, b, t)?);
            }
        }
        out_layers.push(out_toks.join(" "));
    }
    Some(out_layers.join(", "))
}


type TFn = (String, Vec<String>);

fn identity_tfn_args(name: &str, argc: usize) -> Vec<String> {
    let n = argc.max(1);
    match name {
        "matrix" => vec![
            "1".into(),
            "0".into(),
            "0".into(),
            "1".into(),
            "0".into(),
            "0".into(),
        ],
        "matrix3d" => {
            let mut v: Vec<String> = (0..16)
                .map(|i| if [0, 5, 10, 15].contains(&i) { "1" } else { "0" })
                .map(|s| s.to_string())
                .collect();
            v.truncate(n.max(16));
            v
        }
        "scalex" | "scaley" | "scalez" | "scale" | "scale3d" => vec!["1".into(); n],
        "rotate3d" => vec!["0".into(); n],
        _ => vec!["0px".into(); n],
    }
}

fn identity_tfn(f: &TFn) -> TFn {
    let (name, args) = f;
    let vals = match name.as_str() {
        "rotate" | "rotatex" | "rotatey" | "rotatez" => vec!["0deg".into()],
        "rotate3d" => {
            let mut v: Vec<String> = args.iter().take(3).cloned().collect();
            while v.len() < 3 {
                v.push("0".into());
            }
            v.push("0deg".into());
            v
        }
        "skew" | "skewx" | "skewy" => {
            vec!["0deg".into(); args.len().max(1)]
        }
        _ => identity_tfn_args(name, args.len()),
    };
    (name.clone(), vals)
}

fn translate_family(f: &TFn) -> Option<(bool, Vec<String>)> {
    let (name, args) = f;
    let z = || "0px".to_string();
    Some(match name.as_str() {
        "translatex" => (false, vec![args.first()?.clone(), z()]),
        "translatey" => (false, vec![z(), args.first()?.clone()]),
        "translatez" => (true, vec![z(), z(), args.first()?.clone()]),
        "translate" => (
            false,
            vec![
                args.first()?.clone(),
                args.get(1).cloned().unwrap_or_else(z),
            ],
        ),
        "translate3d" => (
            true,
            vec![
                args.first()?.clone(),
                args.get(1).cloned().unwrap_or_else(z),
                args.get(2).cloned().unwrap_or_else(z),
            ],
        ),
        _ => return None,
    })
}

fn scale_family(f: &TFn) -> Option<(bool, Vec<String>)> {
    let (name, args) = f;
    let one = || "1".to_string();
    Some(match name.as_str() {
        "scalex" => (false, vec![args.first()?.clone(), one()]),
        "scaley" => (false, vec![one(), args.first()?.clone()]),
        "scalez" => (true, vec![one(), one(), args.first()?.clone()]),
        "scale" => (
            false,
            vec![
                args.first()?.clone(),
                args.get(1).cloned().unwrap_or_else(|| args[0].clone()),
            ],
        ),
        "scale3d" => (
            true,
            vec![
                args.first()?.clone(),
                args.get(1).cloned().unwrap_or_else(one),
                args.get(2).cloned().unwrap_or_else(one),
            ],
        ),
        _ => return None,
    })
}

/// `(axis xyz, angle token, function name)` for rotate-family functions.
fn rotate_family(f: &TFn) -> Option<([f32; 3], String, String)> {
    let (name, args) = f;
    Some(match name.as_str() {
        "rotate" | "rotatez" => ([0.0, 0.0, 1.0], args.first()?.clone(), name.clone()),
        "rotatex" => ([1.0, 0.0, 0.0], args.first()?.clone(), name.clone()),
        "rotatey" => ([0.0, 1.0, 0.0], args.first()?.clone(), name.clone()),
        "rotate3d" => {
            let x: f32 = args.get(0)?.trim().parse().ok()?;
            let y: f32 = args.get(1)?.trim().parse().ok()?;
            let z: f32 = args.get(2)?.trim().parse().ok()?;
            let len = (x * x + y * y + z * z).sqrt();
            if len < 1e-9 {
                return None;
            }
            ([x / len, y / len, z / len], args.get(3)?.clone(), name.clone())
        }
        _ => return None,
    })
}

fn lerp_angle_tokens(a: &str, b: &str, t: f32) -> Option<f32> {
    let da = j2v_types::style::parse_css_angle_deg(a)?;
    let db = j2v_types::style::parse_css_angle_deg(b)?;
    Some(da + (db - da) * t)
}

fn canonical_tfn_name(lower: &str) -> String {
    match lower {
        "translatex" => "translateX".into(),
        "translatey" => "translateY".into(),
        "translatez" => "translateZ".into(),
        "scalex" => "scaleX".into(),
        "scaley" => "scaleY".into(),
        "scalez" => "scaleZ".into(),
        "rotatex" => "rotateX".into(),
        "rotatey" => "rotateY".into(),
        "rotatez" => "rotateZ".into(),
        "skewx" => "skewX".into(),
        "skewy" => "skewY".into(),
        other => other.to_string(),
    }
}

fn lerp_transform_pair(f1: &TFn, f2: &TFn, t: f32) -> Option<String> {
    // Same-name pairs keep their function form (`translateX` stays
    // `translateX`); rotate pairs fall through to the axis-aware path.
    if f1.0 == f2.0
        && !matches!(
            f1.0.as_str(),
            "rotate" | "rotatex" | "rotatey" | "rotatez" | "rotate3d"
        )
    {
        let mut a1 = f1.1.clone();
        let mut a2 = f2.1.clone();
        let target = a1.len().max(a2.len());
        if f1.0 == "translate" || f1.0 == "skew" {
            let fill = if f1.0 == "skew" { "0deg" } else { "0px" };
            while a1.len() < target {
                a1.push(fill.into());
            }
            while a2.len() < target {
                a2.push(fill.into());
            }
        } else if f1.0 == "scale" {
            while a1.len() < target {
                a1.push(a1[0].clone());
            }
            while a2.len() < target {
                a2.push(a2[0].clone());
            }
        }
        if a1.len() != a2.len() || a1.is_empty() {
            return None;
        }
        let parts: Option<Vec<String>> = a1
            .iter()
            .zip(a2.iter())
            .map(|(x, y)| lerp_numeric_token_loose(x, y, t))
            .collect();
        return Some(format!(
            "{}({})",
            canonical_tfn_name(&f1.0),
            parts?.join(", ")
        ));
    }
    if let (Some((d1, a1)), Some((d2, a2))) = (translate_family(f1), translate_family(f2)) {
        let is3d = d1 || d2;
        let pad = |mut v: Vec<String>| {
            while v.len() < 3 {
                v.push("0px".into());
            }
            v
        };
        // Preserve the single-arg form when both sides are `translate(x)`.
        let single_arg = f1.0 == "translate" && f2.0 == "translate" && f1.1.len() == 1 && f2.1.len() == 1;
        let (a1, a2) = if is3d {
            (pad(a1), pad(a2))
        } else if single_arg {
            (a1[..1].to_vec(), a2[..1].to_vec())
        } else {
            (a1, a2)
        };
        let parts: Option<Vec<String>> = a1
            .iter()
            .zip(a2.iter())
            .map(|(x, y)| lerp_numeric_token_loose(x, y, t))
            .collect();
        let parts = parts?;
        return Some(if is3d {
            format!("translate3d({})", parts.join(", "))
        } else {
            format!("translate({})", parts.join(", "))
        });
    }
    if let (Some((d1, a1)), Some((d2, a2))) = (scale_family(f1), scale_family(f2)) {
        let is3d = d1 || d2;
        let pad = |mut v: Vec<String>| {
            while v.len() < 3 {
                v.push("1".into());
            }
            v
        };
        let single_arg = f1.0 == "scale" && f2.0 == "scale" && f1.1.len() == 1 && f2.1.len() == 1;
        let (a1, a2) = if is3d {
            (pad(a1), pad(a2))
        } else if single_arg {
            (a1[..1].to_vec(), a2[..1].to_vec())
        } else {
            (a1, a2)
        };
        let parts: Option<Vec<String>> = a1
            .iter()
            .zip(a2.iter())
            .map(|(x, y)| lerp_numeric_token_loose(x, y, t))
            .collect();
        let parts = parts?;
        return Some(if is3d {
            format!("scale3d({})", parts.join(", "))
        } else {
            format!("scale({})", parts.join(", "))
        });
    }
    if let (Some((ax1, ang1, _)), Some((ax2, ang2, _))) =
        (rotate_family(f1), rotate_family(f2))
    {
        let dot: f32 = ax1.iter().zip(ax2.iter()).map(|(x, y)| x * y).sum();
        if dot > 0.9999 {
            let angle = lerp_angle_tokens(&ang1, &ang2, t)?;
            return Some(if f1.0 == "rotate3d" {
                format!(
                    "rotate3d({}, {}, {}, {}deg)",
                    f1.1[0],
                    f1.1[1],
                    f1.1[2],
                    format_num(angle)
                )
            } else {
                format!("{}({}deg)", canonical_tfn_name(&f1.0), format_num(angle))
            });
        }
        return None; // caller slerps mismatched axes
    }
    if f1.0 == f2.0 {
        let mut a1 = f1.1.clone();
        let mut a2 = f2.1.clone();
        if f1.0 == "skew" {
            let target = a1.len().max(a2.len());
            while a1.len() < target {
                a1.push("0deg".into());
            }
            while a2.len() < target {
                a2.push("0deg".into());
            }
        }
        if a1.len() != a2.len() {
            return None;
        }
        let parts: Option<Vec<String>> = a1
            .iter()
            .zip(a2.iter())
            .map(|(x, y)| lerp_numeric_token_loose(x, y, t))
            .collect();
        return Some(format!("{}({})", f1.0, parts?.join(", ")));
    }
    None
}

fn slerp_rotation_pair(f1: &TFn, f2: &TFn, t: f32) -> Option<String> {
    let (ax1, ang1, _) = rotate_family(f1)?;
    let (ax2, ang2, _) = rotate_family(f2)?;
    let quat = |axis: [f32; 3], deg: f32| -> [f32; 4] {
        let half = deg.to_radians() / 2.0;
        let s = half.sin();
        [axis[0] * s, axis[1] * s, axis[2] * s, half.cos()]
    };
    let da = j2v_types::style::parse_css_angle_deg(&ang1)?;
    let db = j2v_types::style::parse_css_angle_deg(&ang2)?;
    let mut q1 = quat(ax1, da);
    let mut q2 = quat(ax2, db);
    let dot: f32 = q1.iter().zip(q2.iter()).map(|(x, y)| x * y).sum();
    if dot < 0.0 {
        for v in q2.iter_mut() {
            *v = -*v;
        }
    }
    let d: f32 = q1.iter().zip(q2.iter()).map(|(x, y)| x * y).sum();
    let q = if d > 0.9995 {
        let mut v: Vec<f32> = q1
            .iter()
            .zip(q2.iter())
            .map(|(x, y)| x + (y - x) * t)
            .collect();
        let len = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        v.iter_mut().for_each(|x| *x /= len);
        [v[0], v[1], v[2], v[3]]
    } else {
        let theta = d.clamp(-1.0, 1.0).acos();
        let sin_theta = theta.sin();
        let wa = ((theta * (1.0 - t)).sin() / sin_theta).max(0.0);
        let wb = ((theta * t).sin() / sin_theta).max(0.0);
        [
            q1[0] * wa + q2[0] * wb,
            q1[1] * wa + q2[1] * wb,
            q1[2] * wa + q2[2] * wb,
            q1[3] * wa + q2[3] * wb,
        ]
    };
    let _ = &mut q1;
    let w = q[3].clamp(-1.0, 1.0);
    let angle_deg = 2.0 * w.acos().to_degrees();
    let sin_half = (1.0 - w * w).max(0.0).sqrt();
    if sin_half < 1e-4 || angle_deg < 1e-3 {
        return Some(
            if f1.0 == "rotate3d" && f2.0 == "rotate3d" {
                "rotate3d(0, 0, 1, 0deg)".to_string()
            } else {
                "matrix(1, 0, 0, 1, 0, 0)".to_string()
            },
        );
    }
    let mut axis = [q[0] / sin_half, q[1] / sin_half, q[2] / sin_half];
    let mut angle = angle_deg;
    // Canonical sign: dominant axis component positive (angle negates).
    let dom = axis
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().partial_cmp(&b.1.abs()).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
        .unwrap_or(0);
    if axis[dom] < 0.0 {
        for v in axis.iter_mut() {
            *v = -*v;
        }
        angle = -angle;
    }
    let near = |v: f32, target: f32| (v - target).abs() < 1e-3;
    if f1.0 != "rotate3d" {
        if near(axis[0].abs(), 1.0) && near(axis[1], 0.0) && near(axis[2], 0.0) {
            return Some(format!("rotateX({}deg)", format_num(angle)));
        }
        if near(axis[1].abs(), 1.0) && near(axis[0], 0.0) && near(axis[2], 0.0) {
            return Some(format!("rotateY({}deg)", format_num(angle)));
        }
        if near(axis[2].abs(), 1.0) && near(axis[0], 0.0) && near(axis[1], 0.0) {
            let name = if f1.0 == "rotate" { "rotate" } else { "rotateZ" };
            return Some(format!("{name}({}deg)", format_num(angle)));
        }
    }
    Some(format!(
        "rotate3d({}, {}, {}, {}deg)",
        format_num(axis[0]),
        format_num(axis[1]),
        format_num(axis[2]),
        format_num(angle)
    ))
}

type Mat2 = [f32; 6];

fn mat2_identity() -> Mat2 {
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
}

fn mat2_mul(m1: Mat2, m2: Mat2) -> Mat2 {
    [
        m1[0] * m2[0] + m1[2] * m2[1],
        m1[1] * m2[0] + m1[3] * m2[1],
        m1[0] * m2[2] + m1[2] * m2[3],
        m1[1] * m2[2] + m1[3] * m2[3],
        m1[0] * m2[4] + m1[2] * m2[5] + m1[4],
        m1[1] * m2[4] + m1[3] * m2[5] + m1[5],
    ]
}

fn tfn_to_mat2(f: &TFn) -> Option<Mat2> {
    let num = |i: usize, fallback: f32| -> Option<f32> {
        f.1.get(i)
            .and_then(|s| split_numeric_token(s))
            .map(|(v, _)| v)
            .or(Some(fallback))
    };
    let angle = |i: usize| -> Option<f32> {
        f.1.get(i)
            .and_then(|s| j2v_types::style::parse_css_angle_deg(s))
            .map(|d| d.to_radians())
    };
    Some(match f.0.as_str() {
        "translatex" => [1.0, 0.0, 0.0, 1.0, num(0, 0.0)?, 0.0],
        "translatey" => [1.0, 0.0, 0.0, 1.0, 0.0, num(0, 0.0)?],
        "translate" => [
            1.0,
            0.0,
            0.0,
            1.0,
            num(0, 0.0)?,
            num(1, 0.0)?,
        ],
        "scalex" => [num(0, 1.0)?, 0.0, 0.0, 1.0, 0.0, 0.0],
        "scaley" => [1.0, 0.0, 0.0, num(0, 1.0)?, 0.0, 0.0],
        "scale" => {
            let sx = num(0, 1.0)?;
            [sx, 0.0, 0.0, num(1, sx)?, 0.0, 0.0]
        }
        "rotate" | "rotatez" => {
            let a = angle(0)?;
            let (s, c) = a.sin_cos();
            [c, s, -s, c, 0.0, 0.0]
        }
        "skew" => {
            let ax = angle(0).unwrap_or(0.0);
            let ay = angle(1).unwrap_or(0.0);
            [1.0, ay.tan(), ax.tan(), 1.0, 0.0, 0.0]
        }
        "skewx" => [1.0, 0.0, angle(0)?.tan(), 1.0, 0.0, 0.0],
        "skewy" => [1.0, angle(0)?.tan(), 0.0, 1.0, 0.0, 0.0],
        "matrix" => [
            num(0, 0.0)?,
            num(1, 0.0)?,
            num(2, 0.0)?,
            num(3, 0.0)?,
            num(4, 0.0)?,
            num(5, 0.0)?,
        ],
        _ => return None,
    })
}

fn decompose2(m: Mat2) -> Option<(f32, f32, f32, f32, f32, f32)> {
    let (a, b, c, d, e, f) = (m[0], m[1], m[2], m[3], m[4], m[5]);
    let sx = (a * a + b * b).sqrt();
    if sx < 1e-9 {
        return None;
    }
    let theta = b.atan2(a);
    let (sin_t, cos_t) = theta.sin_cos();
    let u = cos_t * c + sin_t * d;
    let v = -sin_t * c + cos_t * d;
    if v.abs() < 1e-12 {
        return None;
    }
    let phi = (u / v).atan();
    Some((e, f, theta, sx, v, phi))
}

fn lerp_matrix_suffix(list1: &[TFn], list2: &[TFn], t: f32) -> Option<String> {
    let to_mat = |list: &[TFn]| -> Option<Mat2> {
        let mut m = mat2_identity();
        for f in list {
            m = mat2_mul(m, tfn_to_mat2(f)?);
        }
        Some(m)
    };
    let m1 = to_mat(list1)?;
    let m2 = to_mat(list2)?;
    let (e1, f1, th1, sx1, sy1, ph1) = decompose2(m1)?;
    let (e2, f2, th2, sx2, sy2, ph2) = decompose2(m2)?;
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    let theta = lerp(th1, th2);
    let phi = lerp(ph1, ph2);
    let sx = lerp(sx1, sx2);
    let sy = lerp(sy1, sy2);
    let (s, c) = theta.sin_cos();
    let tan_phi = phi.tan();
    let a = c * sx;
    let b = s * sx;
    let cc = sy * (c * tan_phi - s);
    let dd = sy * (s * tan_phi + c);
    Some(format!(
        "matrix({}, {}, {}, {}, {}, {})",
        format_num(a),
        format_num(b),
        format_num(cc),
        format_num(dd),
        format_num(lerp(e1, e2)),
        format_num(lerp(f1, f2))
    ))
}

/// CSS Transforms 2 pairwise interpolation: matching function pairs
/// (with translate/scale/rotate family conversions) interpolate
/// pairwise; a mismatched pair sends the remaining suffixes through
/// 2D matrix decomposition. Multi-turn angles survive on pairs.
fn lerp_transform_value(s1: &str, s2: &str, t: f32) -> Option<String> {
    let parse = |s: &str| -> Option<Vec<TFn>> {
        let t2 = s.trim();
        if t2.eq_ignore_ascii_case("none") || t2.is_empty() {
            Some(Vec::new())
        } else {
            parse_css_function_list(t2)
        }
    };
    let list1 = parse(s1)?;
    let list2 = parse(s2)?;
    if list1.is_empty() && list2.is_empty() {
        return Some("none".to_string());
    }
    let max_len = list1.len().max(list2.len());
    let mut out: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < max_len {
        if i >= list1.len() {
            let id = identity_tfn(&list2[i]);
            out.push(lerp_transform_pair(&id, &list2[i], t)?);
            i += 1;
            continue;
        }
        if i >= list2.len() {
            let id = identity_tfn(&list1[i]);
            out.push(lerp_transform_pair(&list1[i], &id, t)?);
            i += 1;
            continue;
        }
        if let Some(v) = lerp_transform_pair(&list1[i], &list2[i], t) {
            out.push(v);
            i += 1;
            continue;
        }
        if rotate_family(&list1[i]).is_some() && rotate_family(&list2[i]).is_some() {
            out.push(slerp_rotation_pair(&list1[i], &list2[i], t)?);
            i += 1;
            continue;
        }
        out.push(lerp_matrix_suffix(&list1[i..], &list2[i..], t)?);
        break;
    }
    Some(out.join(" "))
}

fn is_transform_string(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower == "none"
        || lower.contains("translate")
        || lower.contains("rotate")
        || lower.contains("scale")
        || lower.contains("skew")
        || lower.contains("matrix")
}

    // 2b. Structured numeric lists (`background-size` layers etc.) whose
    // token shapes differ only by a unitless zero.
    if let Some(v) = lerp_whitespace_numeric(trimmed1, trimmed2, t) {
        return v;
    }

    // 3. Transform interpolation: pairwise functions with a 2D matrix
    // suffix fallback; legacy decomposition only when that fails.
    if is_transform_string(trimmed1) && is_transform_string(trimmed2) {
        if let Some(v) = lerp_transform_value(trimmed1, trimmed2, t) {
            return v;
        }
        let dt1 = DecomposedTransform::parse_css(trimmed1);
        let dt2 = DecomposedTransform::parse_css(trimmed2);
        let dt = dt1.lerp(&dt2, t);
        return format!(
            "translate({}px, {}px) rotate({}rad) scale({}, {})",
            format_num(dt.translation.x),
            format_num(dt.translation.y),
            format_num(dt.rotation),
            format_num(dt.scale.x),
            format_num(dt.scale.y)
        );
    }

    // 4. Step fallback
    if t < 0.5 {
        trimmed1.to_string()
    } else {
        trimmed2.to_string()
    }
}

pub(crate) fn json_val_to_str(val: &serde_json::Value) -> String {
    match val {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::Bool(b) => b.to_string(),
        _ => val.to_string(),
    }
}

pub fn lerp_property(
    from: Option<&serde_json::Value>,
    to: &serde_json::Value,
    fallback: &str,
    t: f32,
) -> String {
    lerp_property_with_opts(from, to, fallback, t, ColorLerpOpts::default())
}

pub fn lerp_property_with_opts(
    from: Option<&serde_json::Value>,
    to: &serde_json::Value,
    fallback: &str,
    t: f32,
    opts: ColorLerpOpts,
) -> String {
    let to_str = json_val_to_str(to);
    let from_str = from.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
    lerp_css_string_with_opts(&from_str, &to_str, t, opts)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedShadow {
    pub inset: bool,
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub has_spread: bool,
    pub color: Color,
}

pub fn parse_shadow_list(s: &str) -> Vec<ParsedShadow> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Vec::new();
    }
    let mut shadows = Vec::new();
    let mut current = String::new();
    let mut depth = 0;
    for ch in trimmed.chars() {
        if ch == '(' {
            depth += 1;
            current.push(ch);
        } else if ch == ')' {
            depth -= 1;
            current.push(ch);
        } else if ch == ',' && depth == 0 {
            if let Some(sh) = parse_shadow_item(current.trim()) {
                shadows.push(sh);
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if let Some(sh) = parse_shadow_item(current.trim()) {
        shadows.push(sh);
    }
    shadows
}

fn parse_shadow_item(s: &str) -> Option<ParsedShadow> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return None;
    }
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    for ch in trimmed.chars() {
        if ch == '(' {
            depth += 1;
            cur.push(ch);
        } else if ch == ')' {
            depth -= 1;
            cur.push(ch);
        } else if ch.is_whitespace() && depth == 0 {
            if !cur.trim().is_empty() {
                tokens.push(cur.trim().to_string());
                cur.clear();
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        tokens.push(cur.trim().to_string());
    }

    let mut inset = false;
    let mut lengths: Vec<f32> = Vec::new();
    let mut color = None;

    for tok in tokens {
        if tok.eq_ignore_ascii_case("inset") {
            inset = true;
            continue;
        }
        let clean = tok.trim_end_matches("px");
        if let Ok(v) = clean.parse::<f32>() {
            lengths.push(v);
        } else if let Some(c) = Color::parse(&tok) {
            color = Some(c);
        }
    }

    if lengths.len() < 2 {
        return None;
    }

    let dx = lengths[0];
    let dy = lengths[1];
    let blur = lengths.get(2).copied().unwrap_or(0.0);
    let has_spread = lengths.len() >= 4;
    let spread = lengths.get(3).copied().unwrap_or(0.0);
    let color = color.unwrap_or(Color::BLACK);

    Some(ParsedShadow {
        inset,
        dx,
        dy,
        blur,
        spread,
        has_spread,
        color,
    })
}

pub fn lerp_box_shadow(from_str: &str, to_str: &str, t: f32) -> String {
    lerp_box_shadow_with_opts(from_str, to_str, t, ColorLerpOpts::default())
}

pub fn lerp_box_shadow_with_opts(
    from_str: &str,
    to_str: &str,
    t: f32,
    opts: ColorLerpOpts,
) -> String {
    let t = t.clamp(0.0, 1.0);
    let s1 = from_str.trim();
    let s2 = to_str.trim();
    let is_none1 = s1.is_empty() || s1.eq_ignore_ascii_case("none");
    let is_none2 = s2.is_empty() || s2.eq_ignore_ascii_case("none");

    if is_none1 && is_none2 {
        return "none".to_string();
    }
    if t <= 0.0001 && is_none1 {
        return "none".to_string();
    }
    if t >= 0.9999 && is_none2 {
        return "none".to_string();
    }

    // If tokenize_css can cleanly interpolate matching structures, preserve exact formatting.
    // CSS Color 4 `color(...)` tokens must go through the parsed-shadow
    // path so colors interpolate in Oklab, not component-wise in sRGB.
    let has_color_fn = s1.to_ascii_lowercase().contains("color(")
        || s2.to_ascii_lowercase().contains("color(");
    let toks1 = tokenize_css(s1);
    let toks2 = tokenize_css(s2);
    if !has_color_fn && toks1.len() == toks2.len() && !toks1.is_empty() {
        let texts_match = toks1.iter().zip(toks2.iter()).all(|(a, b)| match (a, b) {
            (Token::Text(t1), Token::Text(t2)) => t1.eq_ignore_ascii_case(t2),
            (Token::Num(_), Token::Num(_)) => true,
            _ => false,
        });
        if texts_match {
            return lerp_css_string_with_opts(s1, s2, t, opts);
        }
    }

    let mut list1 = if is_none1 { Vec::new() } else { parse_shadow_list(s1) };
    let mut list2 = if is_none2 { Vec::new() } else { parse_shadow_list(s2) };

    if (!is_none1 && list1.is_empty()) || (!is_none2 && list2.is_empty()) {
        return lerp_css_string_with_opts(s1, s2, t, opts);
    }

    if list1.is_empty() {
        list1 = list2
            .iter()
            .map(|s| ParsedShadow {
                color: Color::new(s.color.r, s.color.g, s.color.b, 0.0),
                ..*s
            })
            .collect();
    } else if list2.is_empty() {
        list2 = list1
            .iter()
            .map(|s| ParsedShadow {
                color: Color::new(s.color.r, s.color.g, s.color.b, 0.0),
                ..*s
            })
            .collect();
    }

    let max_len = list1.len().max(list2.len());
    while list1.len() < max_len {
        let last = list1.last().cloned().unwrap();
        list1.push(ParsedShadow {
            color: Color::new(last.color.r, last.color.g, last.color.b, 0.0),
            ..last
        });
    }
    while list2.len() < max_len {
        let last = list2.last().cloned().unwrap();
        list2.push(ParsedShadow {
            color: Color::new(last.color.r, last.color.g, last.color.b, 0.0),
            ..last
        });
    }

    let results: Vec<String> = list1
        .iter()
        .zip(list2.iter())
        .map(|(s1, s2)| {
            let inset = if t < 0.5 { s1.inset } else { s2.inset };
            let dx = s1.dx + (s2.dx - s1.dx) * t;
            let dy = s1.dy + (s2.dy - s1.dy) * t;
            let blur = (s1.blur + (s2.blur - s1.blur) * t).max(0.0);
            let spread = s1.spread + (s2.spread - s1.spread) * t;
            let has_spread = s1.has_spread || s2.has_spread;
            let color = lerp_color(s1.color, s2.color, t, opts);

            let mut out = String::new();
            if inset {
                out.push_str("inset ");
            }
            out.push_str(&format!(
                "{}px {}px {}px",
                format_num(dx),
                format_num(dy),
                format_num(blur)
            ));
            if has_spread {
                out.push_str(&format!(" {}px", format_num(spread)));
            }
            out.push(' ');
            out.push_str(&color.to_string());
            out
        })
        .collect();

    results.join(", ")
}

fn parse_mix_blend_mode(s: &str) -> Option<MixBlendMode> {
    match s.trim().to_ascii_lowercase().replace(['_', '-'], "").as_str() {
        "normal" => Some(MixBlendMode::Normal),
        "multiply" => Some(MixBlendMode::Multiply),
        "screen" => Some(MixBlendMode::Screen),
        "overlay" => Some(MixBlendMode::Overlay),
        "darken" => Some(MixBlendMode::Darken),
        "lighten" => Some(MixBlendMode::Lighten),
        "colordodge" => Some(MixBlendMode::ColorDodge),
        "colorburn" => Some(MixBlendMode::ColorBurn),
        "hardlight" => Some(MixBlendMode::HardLight),
        "softlight" => Some(MixBlendMode::SoftLight),
        "difference" => Some(MixBlendMode::Difference),
        "exclusion" => Some(MixBlendMode::Exclusion),
        "hue" => Some(MixBlendMode::Hue),
        "saturation" => Some(MixBlendMode::Saturation),
        "color" => Some(MixBlendMode::Color),
        "luminosity" => Some(MixBlendMode::Luminosity),
        "pluslighter" => Some(MixBlendMode::PlusLighter),
        _ => None,
    }
}

fn mix_blend_mode_name(m: MixBlendMode) -> &'static str {
    match m {
        MixBlendMode::Normal => "normal",
        MixBlendMode::Multiply => "multiply",
        MixBlendMode::Screen => "screen",
        MixBlendMode::Overlay => "overlay",
        MixBlendMode::Darken => "darken",
        MixBlendMode::Lighten => "lighten",
        MixBlendMode::ColorDodge => "color-dodge",
        MixBlendMode::ColorBurn => "color-burn",
        MixBlendMode::HardLight => "hard-light",
        MixBlendMode::SoftLight => "soft-light",
        MixBlendMode::Difference => "difference",
        MixBlendMode::Exclusion => "exclusion",
        MixBlendMode::Hue => "hue",
        MixBlendMode::Saturation => "saturation",
        MixBlendMode::Color => "color",
        MixBlendMode::Luminosity => "luminosity",
        MixBlendMode::PlusLighter => "plus-lighter",
    }
}

fn parse_font_weight_val(val: &serde_json::Value) -> Option<f32> {
    match val {
        serde_json::Value::Number(n) => n.as_f64().map(|v| v as f32),
        serde_json::Value::String(s) => parse_font_weight_str(s),
        _ => None,
    }
}

fn parse_font_weight_str(s: &str) -> Option<f32> {
    let trimmed = s.trim().to_ascii_lowercase();
    if let Ok(num) = trimmed.parse::<f32>() {
        return Some(num);
    }
    match trimmed.as_str() {
        "normal" => Some(400.0),
        "bold" => Some(700.0),
        "bolder" => Some(900.0),
        "lighter" => Some(300.0),
        _ => None,
    }
}

/// Canonical key used to follow one animated property across multiple
/// keyframe entries (`color`, `style.color`, and `style-color` are the same
/// target).
fn animation_property_key(prop: &str) -> String {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop);
    stripped.to_lowercase().replace(['-', '_'], "")
}

/// Evaluates property animations for a node against current local_time,
/// mutating the node's Style and attrs in-place and returning any animated content override.
pub fn evaluate_property_animations(
    style: &mut Style,
    attrs: &mut std::collections::HashMap<String, serde_json::Value>,
    animations: &[PropertyAnimation],
    local_time: f64,
    fps: u32,
) -> Option<String> {
    if animations.is_empty() {
        return None;
    }

    let mut animated_content = None;

    // Evaluate animations in trigger order. Before an animation starts it may
    // only seed its own `from` value; it must never override a property that a
    // previous (earlier-triggered) animation already owns. Otherwise every
    // keyframe chain leaks its final `from` state backwards and sequential
    // color animations look like an instant snap instead of an interpolation.
    let mut ordered: Vec<(f32, &PropertyAnimation)> = animations
        .iter()
        .map(|anim| (parse_time_secs(&anim.trigger, fps as f32), anim))
        .collect();
    ordered.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut seen_properties: HashSet<String> = HashSet::new();

    for (trigger_sec, anim) in ordered {
        let trigger_sec = trigger_sec as f64;
        let dur_sec = parse_time_secs(&anim.duration, fps as f32) as f64;
        let started = local_time >= trigger_sec;

        let t = if !started {
            0.0
        } else if dur_sec <= 0.0001 || local_time >= trigger_sec + dur_sec {
            1.0
        } else {
            ((local_time - trigger_sec) / dur_sec).clamp(0.0, 1.0) as f32
        };

        let easing_fn = anim.easing.as_deref().map(Easing::parse).unwrap_or(Easing::EaseInOut);
        let eased_t = easing_fn.evaluate(t);
        let color_opts = ColorLerpOpts {
            space: anim
                .color_space
                .as_deref()
                .map(ColorSpace::parse)
                .unwrap_or_default(),
            hue: anim.hue.as_deref().map(HueInterp::parse).unwrap_or_default(),
            premultiply_alpha: true,
        };

        for (prop, kf) in &anim.properties {
            let prop_key = animation_property_key(prop);
            if !started {
                if seen_properties.contains(&prop_key) {
                    // A previous keyframe owns this property until this
                    // animation's trigger is reached.
                    continue;
                }
                seen_properties.insert(prop_key);
                // Without an explicit `from` the node's base style is the
                // correct pre-trigger state; don't synthesize one from the
                // property's fallback (e.g. empty content).
                if kf.from.is_none() {
                    continue;
                }
            } else {
                seen_properties.insert(prop_key);
            }

            let from_val = kf.from.as_ref();
            let to_val = &kf.to;

            // Check if animating a node attribute (e.g. attrs.panX or attr.zoom, or direct camera attribute)
            let stripped_attr = prop.strip_prefix("attrs.").or_else(|| prop.strip_prefix("attr."));
            let attr_name_opt = stripped_attr.or_else(|| {
                if prop.starts_with("style.") {
                    None
                } else if attrs.contains_key(prop)
                    || matches!(
                        prop.to_lowercase().replace('_', "").as_str(),
                        "zoom"
                            | "panx"
                            | "pany"
                            | "rotation"
                            | "roll"
                            | "originx"
                            | "originy"
                            | "clip"
                            | "pitch"
                            | "tilt"
                            | "tiltx"
                            | "rotatex"
                            | "yaw"
                            | "rotatey"
                            | "dolly"
                            | "panz"
                            | "fov"
                            | "fieldofview"
                            | "defocus"
                            | "vignette"
                            | "vignetteintensity"
                            | "flash"
                            | "exposure"
                            | "cinematicbars"
                            | "letterbox"
                            | "shakeamplitude"
                            | "shakeintensity"
                            | "shakefrequency"
                            | "shakespeed"
                            | "shakedecay"
                            | "trackoffsetx"
                            | "trackoffsety"
                            | "viewfinder"
                    )
                {
                    Some(prop.as_str())
                } else if (prop.eq_ignore_ascii_case("scale") || prop.eq_ignore_ascii_case("rotate"))
                    && (attrs.contains_key(prop) || attrs.contains_key("zoom") || attrs.contains_key("fov"))
                {
                    Some(prop.as_str())
                } else {
                    None
                }
            });

            if let Some(attr_name) = attr_name_opt {
                let fallback_str = attrs
                    .get(attr_name)
                    .map(json_val_to_str)
                    .unwrap_or_else(|| "0".to_string());

                let to_is_num = to_val.is_number()
                    || to_val.as_str().map(|s| s.parse::<f64>().is_ok()).unwrap_or(false);

                let updated_val = if to_is_num {
                    let to_f = match to_val {
                        serde_json::Value::Number(n) => n.as_f64().unwrap_or(0.0),
                        serde_json::Value::String(s) => s.parse::<f64>().unwrap_or(0.0),
                        _ => 0.0,
                    };
                    let from_f = match from_val {
                        Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
                        Some(serde_json::Value::String(s)) => s.parse::<f64>().unwrap_or(0.0),
                        _ => fallback_str.parse::<f64>().unwrap_or(0.0),
                    };
                    let lerped = from_f + (to_f - from_f) * (eased_t as f64);
                    serde_json::json!(lerped)
                } else if to_val.is_boolean() {
                    let to_b = to_val.as_bool().unwrap_or(false);
                    let from_b = from_val.and_then(|v| v.as_bool()).unwrap_or(false);
                    serde_json::json!(if eased_t >= 0.5 { to_b } else { from_b })
                } else {
                    let lerped_str = lerp_property_with_opts(from_val, to_val, &fallback_str, eased_t, color_opts);
                    serde_json::json!(lerped_str)
                };

                attrs.insert(attr_name.to_string(), updated_val.clone());

                // Synchronize aliases so both camelCase and snake_case representations in attrs stay in sync
                match attr_name.to_lowercase().replace('_', "").as_str() {
                    "panx" => {
                        attrs.insert("panX".to_string(), updated_val.clone());
                        attrs.insert("pan_x".to_string(), updated_val);
                    }
                    "pany" => {
                        attrs.insert("panY".to_string(), updated_val.clone());
                        attrs.insert("pan_y".to_string(), updated_val);
                    }
                    "originx" => {
                        attrs.insert("originX".to_string(), updated_val.clone());
                        attrs.insert("origin_x".to_string(), updated_val);
                    }
                    "originy" => {
                        attrs.insert("originY".to_string(), updated_val.clone());
                        attrs.insert("origin_y".to_string(), updated_val);
                    }
                    "trackoffsetx" => {
                        attrs.insert("trackOffsetX".to_string(), updated_val.clone());
                        attrs.insert("track_offset_x".to_string(), updated_val);
                    }
                    "trackoffsety" => {
                        attrs.insert("trackOffsetY".to_string(), updated_val.clone());
                        attrs.insert("track_offset_y".to_string(), updated_val);
                    }
                    "cinematicbars" => {
                        attrs.insert("cinematicBars".to_string(), updated_val.clone());
                        attrs.insert("cinematic_bars".to_string(), updated_val);
                    }
                    "shakeamplitude" => {
                        attrs.insert("shakeAmplitude".to_string(), updated_val.clone());
                        attrs.insert("shake_amplitude".to_string(), updated_val);
                    }
                    "shakefrequency" => {
                        attrs.insert("shakeFrequency".to_string(), updated_val.clone());
                        attrs.insert("shake_frequency".to_string(), updated_val);
                    }
                    "shakedecay" => {
                        attrs.insert("shakeDecay".to_string(), updated_val.clone());
                        attrs.insert("shake_decay".to_string(), updated_val);
                    }
                    _ => {}
                }
                continue;
            }

            let stripped_style = prop.strip_prefix("style.").unwrap_or(prop.as_str());
            let prop_clean = stripped_style.to_lowercase().replace(['-', '_'], "");

            match prop_clean.as_str() {
                "transform" => {
                    let fallback = style.transform.as_deref().unwrap_or("none");
                    style.transform = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "transformorigin" => {
                    let fallback = style.transform_origin.as_deref().unwrap_or("center");
                    style.transform_origin = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "perspective" => {
                    let fallback = style
                        .perspective
                        .as_ref()
                        .map(|p| match p {
                            Perspective::Number(n) => format!("{}px", n),
                            Perspective::Length(s) => s.clone(),
                        })
                        .unwrap_or_else(|| "none".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if val_str.trim().eq_ignore_ascii_case("none") {
                        style.perspective = None;
                    } else if let Ok(px) = parse_px_or_float(&val_str) {
                        style.perspective = Some(Perspective::Number(px));
                    }
                }
                "perspectiveorigin" => {
                    let fallback = style.perspective_origin.as_deref().unwrap_or("50% 50%");
                    style.perspective_origin =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "opacity" => {
                    let fallback = style.opacity.map(|o| format!("{}", o)).unwrap_or_else(|| "1".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.opacity = Some(v);
                    }
                }
                "visibility" => {
                    let fallback = match style.visibility {
                        Some(Visibility::Hidden) => "hidden",
                        Some(Visibility::Collapse) => "collapse",
                        Some(Visibility::Visible) | None => "visible",
                    };
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if to_str.trim().eq_ignore_ascii_case("visible") {
                        if eased_t > 0.0 { "visible" } else { from_str.as_str() }
                    } else if from_str.trim().eq_ignore_ascii_case("visible") {
                        if eased_t < 1.0 { "visible" } else { to_str.as_str() }
                    } else if eased_t < 0.5 {
                        from_str.as_str()
                    } else {
                        to_str.as_str()
                    };
                    style.visibility = match val_str.trim().to_ascii_lowercase().as_str() {
                        "visible" => Some(Visibility::Visible),
                        "hidden" => Some(Visibility::Hidden),
                        "collapse" => Some(Visibility::Collapse),
                        _ => style.visibility,
                    };
                }
                "zindex" => {
                    // `zIndex` is an integer in the style model, but animation
                    // keyframes interpolate continuously (and JSON may spell
                    // the endpoints as floats). Round the interpolated value
                    // so stacking order updates as the animation progresses.
                    let fallback = style.z_index.map(|z| z.to_string()).unwrap_or_else(|| "0".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.z_index = Some(v.round() as i32);
                    }
                }
                "order" => {
                    let fallback = style.order.map(|o| o.to_string()).unwrap_or_else(|| "0".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.order = Some(v.round() as i32);
                    }
                }
                "backgroundcolor" | "background" => {
                    let fallback = style
                        .background_color
                        .map(|c| c.to_string())
                        .or_else(|| style.background.clone())
                        .unwrap_or_else(|| "#000000".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.background_color = Some(c);
                    }
                    style.background = Some(val_str);
                }
                "backgroundsize" => {
                    let fallback = style.background_size.as_deref().unwrap_or("auto");
                    style.background_size =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "backgroundposition" => {
                    let fallback = style.background_position.as_deref().unwrap_or("0% 0%");
                    style.background_position =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "backgroundpositionx" => {
                    let fallback = style.background_position_x.as_deref().unwrap_or("0%");
                    style.background_position_x =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "backgroundpositiony" => {
                    let fallback = style.background_position_y.as_deref().unwrap_or("0%");
                    style.background_position_y =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderimageslice" => {
                    let fallback = style.border_image_slice.as_deref().unwrap_or("100%");
                    style.border_image_slice =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderimagewidth" => {
                    let fallback = style.border_image_width.as_deref().unwrap_or("1");
                    style.border_image_width =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderimageoutset" => {
                    let fallback = style.border_image_outset.as_deref().unwrap_or("0");
                    style.border_image_outset =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "columncount" => {
                    let fallback = style.column_count.as_deref().unwrap_or("auto");
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    if val_str.trim().eq_ignore_ascii_case("auto") {
                        style.column_count = Some("auto".to_string());
                    } else if let Ok(n) = val_str.trim().parse::<f32>() {
                        style.column_count = Some(format!("{}", n.round().max(1.0) as i64));
                    }
                }
                "columnwidth" => {
                    let fallback = style
                        .column_width
                        .as_ref()
                        .map(|w| match w {
                            LengthPercentageAuto::Auto => "auto".to_string(),
                            LengthPercentageAuto::Points(p) => format!("{p}px"),
                            LengthPercentageAuto::Percent(p) => format!("{}%", p * 100.0),
                            LengthPercentageAuto::Relative(r) => r.to_string(),
                            LengthPercentageAuto::Calc(c) => c.to_css_string(),
                        })
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    style.column_width =
                        j2v_types::style_string::parse_column_width_value(&val_str);
                }
                "columnrulewidth" => {
                    let fallback = style.column_rule_width.as_deref().unwrap_or("medium");
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    style.column_rule_width =
                        j2v_types::style_string::canonicalize_column_rule_width(&val_str);
                }
                "columnrulecolor" => {
                    let fallback = style.column_rule_color.map(|c| c.to_string()).unwrap_or_else(|| "#000000".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.column_rule_color = Some(c);
                    }
                }
                "columns" => {
                    let fallback = style.columns.as_deref().unwrap_or("auto");
                    style.columns =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "liststyleimage" => {
                    let fallback = style.list_style_image.as_deref().unwrap_or("none");
                    style.list_style_image =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "color" => {
                    let fallback = style.color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.color = Some(c);
                    }
                }
                "filter" => {
                    let fallback = style.filter.as_deref().unwrap_or("none");
                    style.filter = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "backdropfilter" => {
                    let fallback = style.backdrop_filter.as_deref().unwrap_or("none");
                    style.backdrop_filter = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "outline" => {
                    let fallback = style.outline.as_deref().unwrap_or("none");
                    style.outline = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "outlineoffset" => {
                    let fallback = style.outline_offset.clone().map(|o| format!("{}px", o)).unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.outline_offset = Some(px.into());
                    }
                }
                "outlinewidth" => {
                    let fallback = style.outline_width.clone().map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.outline_width = Some(px.into());
                    }
                }
                "outlinecolor" => {
                    let fallback = style.outline_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.outline_color = Some(c);
                    }
                }
                "borderradius" => {
                    let fallback = style
                        .border_radius.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.border_radius = Some(lp);
                    }
                }
                "bordertopleftradius" => {
                    let fallback = style
                        .border_top_left_radius.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.border_top_left_radius = Some(lp);
                    }
                }
                "bordertoprightradius" => {
                    let fallback = style
                        .border_top_right_radius.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.border_top_right_radius = Some(lp);
                    }
                }
                "borderbottomleftradius" => {
                    let fallback = style
                        .border_bottom_left_radius.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.border_bottom_left_radius = Some(lp);
                    }
                }
                "borderbottomrightradius" => {
                    let fallback = style
                        .border_bottom_right_radius.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.border_bottom_right_radius = Some(lp);
                    }
                }
                "border" => {
                    let fallback = style.border.as_deref().unwrap_or("none");
                    style.border = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "bordertop" => {
                    let fallback = style
                        .border_top
                        .as_deref()
                        .or(style.border.as_deref())
                        .unwrap_or("none");
                    style.border_top = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderright" => {
                    let fallback = style
                        .border_right
                        .as_deref()
                        .or(style.border.as_deref())
                        .unwrap_or("none");
                    style.border_right = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderbottom" => {
                    let fallback = style
                        .border_bottom
                        .as_deref()
                        .or(style.border.as_deref())
                        .unwrap_or("none");
                    style.border_bottom = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderleft" => {
                    let fallback = style
                        .border_left
                        .as_deref()
                        .or(style.border.as_deref())
                        .unwrap_or("none");
                    style.border_left = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "borderwidth" => {
                    let fallback = style.border_width.clone().map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_width = Some(px.into());
                    }
                }
                "bordertopwidth" => {
                    let fallback = style.border_top_width.clone().map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_top_width = Some(px.into());
                    }
                }
                "borderrightwidth" => {
                    let fallback = style.border_right_width.clone().map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_right_width = Some(px.into());
                    }
                }
                "borderbottomwidth" => {
                    let fallback = style.border_bottom_width.clone().map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_bottom_width = Some(px.into());
                    }
                }
                "borderleftwidth" => {
                    let fallback = style.border_left_width.clone().map(|w| format!("{}px", w)).unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.border_left_width = Some(px.into());
                    }
                }
                "bordercolor" => {
                    let fallback = style.border_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.border_color = Some(c);
                    }
                }
                "bordertopcolor" => {
                    let fallback = style.border_top_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.border_top_color = Some(c);
                    }
                }
                "borderrightcolor" => {
                    let fallback = style.border_right_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.border_right_color = Some(c);
                    }
                }
                "borderbottomcolor" => {
                    let fallback = style.border_bottom_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.border_bottom_color = Some(c);
                    }
                }
                "borderleftcolor" => {
                    let fallback = style.border_left_color.map(|c| c.to_string()).unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.border_left_color = Some(c);
                    }
                }
                "fontsize" => {
                    let fallback = style
                        .font_size.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "20px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.font_size = Some(lp);
                    }
                }
                "fontweight" => {
                    let fallback_num = style
                        .font_weight
                        .map(|w| w.to_u16() as f32)
                        .unwrap_or(400.0);
                    let from_num = from_val.and_then(parse_font_weight_val).unwrap_or(fallback_num);
                    let to_num = parse_font_weight_val(to_val).unwrap_or(fallback_num);
                    let w = from_num + (to_num - from_num) * eased_t;
                    let rounded = (w.round() as u16).clamp(100, 900);
                    style.font_weight = Some(FontWeight::Numeric(rounded));
                }
                "fontstyle" => {
                    let to_str = json_val_to_str(to_val);
                    let fallback = style
                        .font_style
                        .map(|f| f.as_css_str())
                        .unwrap_or_else(|| "normal".to_string());
                    let from_str = from_val
                        .map(json_val_to_str)
                        .unwrap_or_else(|| fallback.clone());
                    let from_fs = FontStyle::from_css_str(&from_str);
                    let to_fs = FontStyle::from_css_str(&to_str);
                    let oblique_angle = |fs: Option<FontStyle>| match fs {
                        Some(FontStyle::Oblique(a)) => Some(a.unwrap_or(14.0)),
                        Some(FontStyle::Normal) => Some(0.0),
                        _ => None,
                    };
                    style.font_style = match (oblique_angle(from_fs), oblique_angle(to_fs)) {
                        (Some(a), Some(b)) => {
                            let angle = (a + (b - a) * eased_t).clamp(-90.0, 90.0);
                            if angle.abs() < 1e-6 {
                                Some(FontStyle::Normal)
                            } else {
                                Some(FontStyle::Oblique(Some(angle)))
                            }
                        }
                        _ => {
                            let chosen = if eased_t < 0.5 { from_fs } else { to_fs };
                            chosen.or(style.font_style)
                        }
                    };
                }
                "lineheight" => {
                    let fallback = style.line_height.clone().map(|lh| format!("{}", lh)).unwrap_or_else(|| "1.2".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.line_height = Some(v.into());
                    }
                }
                "gap" | "rowgap" | "columngap" | "gridgap" | "gridrowgap" | "gridcolumngap" => {
                    let fallback = match prop_clean.as_str() {
                        "rowgap" | "gridrowgap" => style.row_gap.clone().or(style.grid_row_gap.clone()).or(style.gap.clone()).or(style.grid_gap.clone()),
                        "columngap" | "gridcolumngap" => style.column_gap.clone().or(style.grid_column_gap.clone()).or(style.gap.clone()).or(style.grid_gap.clone()),
                        _ => style.gap.clone().or(style.grid_gap.clone()).or(style.row_gap.clone()).or(style.column_gap.clone()),
                    }
                    .map(format_length_percentage)
                    .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        match prop_clean.as_str() {
                            "rowgap" => style.row_gap = Some(lp),
                            "gridrowgap" => style.grid_row_gap = Some(lp),
                            "columngap" => style.column_gap = Some(lp),
                            "gridcolumngap" => style.grid_column_gap = Some(lp),
                            "gridgap" => style.grid_gap = Some(lp),
                            _ => style.gap = Some(lp),
                        }
                    }
                }
                "padding" => {
                    let fallback = style
                        .padding.clone()
                        .map(|p| format_box_edges(&p))
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(edges) =
                        serde_json::from_value::<BoxEdges>(serde_json::json!(val_str))
                    {
                        style.padding = Some(edges);
                    }
                }
                "paddingtop" => {
                    let fallback = style
                        .padding_top.clone()
                        .or_else(|| style.padding.clone().map(|p| p.top))
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.padding_top = Some(lp);
                    }
                }
                "paddingright" => {
                    let fallback = style
                        .padding_right.clone()
                        .or_else(|| style.padding.clone().map(|p| p.right))
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.padding_right = Some(lp);
                    }
                }
                "paddingbottom" => {
                    let fallback = style
                        .padding_bottom.clone()
                        .or_else(|| style.padding.clone().map(|p| p.bottom))
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.padding_bottom = Some(lp);
                    }
                }
                "paddingleft" => {
                    let fallback = style
                        .padding_left.clone()
                        .or_else(|| style.padding.clone().map(|p| p.left))
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.padding_left = Some(lp);
                    }
                }
                "margin" => {
                    let fallback = style
                        .margin.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.margin = Some(lpa);
                    }
                }
                "margintop" => {
                    let fallback = style
                        .margin_top.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.margin_top = Some(lpa);
                    }
                }
                "marginright" => {
                    let fallback = style
                        .margin_right.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.margin_right = Some(lpa);
                    }
                }
                "marginbottom" => {
                    let fallback = style
                        .margin_bottom.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.margin_bottom = Some(lpa);
                    }
                }
                "marginleft" => {
                    let fallback = style
                        .margin_left.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.margin_left = Some(lpa);
                    }
                }
                "flexgrow" => {
                    let fallback = style
                        .flex_grow
                        .map(|v| format!("{}", v))
                        .unwrap_or_else(|| "0".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.flex_grow = Some(v);
                    }
                }
                "flexshrink" => {
                    let fallback = style
                        .flex_shrink
                        .map(|v| format!("{}", v))
                        .unwrap_or_else(|| "1".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        style.flex_shrink = Some(v);
                    }
                }
                "flexbasis" => {
                    let fallback = style
                        .flex_basis.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.flex_basis = Some(lpa);
                    }
                }
                "aspectratio" => {
                    let fallback = style
                        .aspect_ratio
                        .and_then(|r| r.ratio_value())
                        .map(|r| format!("{}", r))
                        .unwrap_or_else(|| "1".to_string());
                    let from_str = from_val
                        .map(json_val_to_str)
                        .unwrap_or_else(|| fallback.clone());
                    let to_str = json_val_to_str(to_val);
                    if let (Some(r1), Some(r2)) =
                        (parse_aspect_ratio(&from_str), parse_aspect_ratio(&to_str))
                    {
                        let v = r1 + (r2 - r1) * eased_t;
                        style.aspect_ratio = Some(j2v_types::style::AspectRatio::Ratio(v, 1.0));
                    } else {
                        let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                        if let Some(r) = parse_aspect_ratio(&val_str) {
                            style.aspect_ratio =
                                Some(j2v_types::style::AspectRatio::Ratio(r, 1.0));
                        }
                    }
                }
                "objectposition" => {
                    let fallback = style.object_position.as_deref().unwrap_or("50% 50%");
                    style.object_position =
                        Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "objectfit" => {
                    let fallback = style
                        .object_fit
                        .map(object_fit_name)
                        .unwrap_or("fill");
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    style.object_fit = match val_str.trim().to_ascii_lowercase().as_str() {
                        "fill" => Some(ObjectFit::Fill),
                        "contain" => Some(ObjectFit::Contain),
                        "cover" => Some(ObjectFit::Cover),
                        "none" => Some(ObjectFit::None),
                        _ => style.object_fit,
                    };
                }
                "lineclamp" | "maxlines" => {
                    let fallback = if prop_clean == "maxlines" {
                        style.max_lines.or(style.line_clamp)
                    } else {
                        style.line_clamp.or(style.max_lines)
                    }
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "0".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(v) = val_str.parse::<f32>() {
                        let clamp = v.max(0.0).round() as usize;
                        if prop_clean == "maxlines" {
                            style.max_lines = Some(clamp);
                        } else {
                            style.line_clamp = Some(clamp);
                        }
                    }
                }
                "borderspacing" => {
                    let fallback = style
                        .border_spacing.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.border_spacing = Some(lp);
                    }
                }
                "width" => {
                    let fallback = style
                        .width.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.width = Some(lpa);
                    }
                }
                "height" => {
                    let fallback = style
                        .height.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.height = Some(lpa);
                    }
                }
                "minwidth" => {
                    let fallback = style
                        .min_width.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.min_width = Some(lpa);
                    }
                }
                "minheight" => {
                    let fallback = style
                        .min_height.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.min_height = Some(lpa);
                    }
                }
                "maxwidth" => {
                    let fallback = style
                        .max_width.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.max_width = Some(lpa);
                    }
                }
                "maxheight" => {
                    let fallback = style
                        .max_height.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.max_height = Some(lpa);
                    }
                }
                "top" => {
                    let fallback = style
                        .top.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.top = Some(lpa);
                    }
                }
                "bottom" => {
                    let fallback = style
                        .bottom.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.bottom = Some(lpa);
                    }
                }
                "left" => {
                    let fallback = style
                        .left.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.left = Some(lpa);
                    }
                }
                "right" => {
                    let fallback = style
                        .right.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.right = Some(lpa);
                    }
                }
                "x" => {
                    let fallback = style
                        .x.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.x = Some(lpa);
                    }
                }
                "y" => {
                    let fallback = style
                        .y.clone()
                        .map(format_length_percentage_auto)
                        .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lpa) = parse_length_percentage_auto(&val_str) {
                        style.y = Some(lpa);
                    }
                }
                "scale" => {
                    let fallback = "1";
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    let cur_tf = style.transform.as_deref().unwrap_or("").trim();
                    if cur_tf.is_empty() || cur_tf == "none" {
                        style.transform = Some(format!("scale({})", val_str));
                    } else {
                        style.transform = Some(format!("{} scale({})", cur_tf, val_str));
                    }
                }
                "rotate" => {
                    let fallback = "0deg";
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    let cur_tf = style.transform.as_deref().unwrap_or("").trim();
                    if cur_tf.is_empty() || cur_tf == "none" {
                        style.transform = Some(format!("rotate({})", val_str));
                    } else {
                        style.transform = Some(format!("{} rotate({})", cur_tf, val_str));
                    }
                }
                "boxshadow" => {
                    let fallback = style.box_shadow.as_deref().unwrap_or("none");
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    style.box_shadow = Some(lerp_box_shadow_with_opts(&from_str, &to_str, eased_t, color_opts));
                }
                "backgroundclip" => {
                    let fallback = style.background_clip.clone().unwrap_or_else(|| "border-box".to_string());
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    if let Some(c) = j2v_types::style_string::canonicalize_background_clip_list(&val_str) {
                        style.background_clip = Some(c);
                    }
                }
                "backgroundblendmode" => {
                    let fallback = style
                        .background_blend_mode
                        .clone()
                        .unwrap_or_else(|| "normal".to_string());
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    if let Some(c) = j2v_types::style_string::canonicalize_blend_mode_list(&val_str) {
                        style.background_blend_mode = Some(c);
                    }
                }
                "mixblendmode" => {
                    let fallback = style
                        .mix_blend_mode
                        .map(mix_blend_mode_name)
                        .unwrap_or("normal");
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    if let Some(m) = parse_mix_blend_mode(&val_str) {
                        style.mix_blend_mode = Some(m);
                    }
                }
                "clippath" => {
                    let fallback = style.clip_path.as_deref().unwrap_or("none");
                    style.clip_path = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "mask" | "maskimage" => {
                    let fallback = style.mask_image.as_deref().or(style.mask.as_deref()).unwrap_or("none");
                    style.mask_image = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "masksize" => {
                    let fallback = style.mask_size.as_deref().unwrap_or("auto");
                    style.mask_size = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "maskposition" => {
                    let fallback = style.mask_position.as_deref().unwrap_or("0% 0%");
                    style.mask_position = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "letterspacing" => {
                    let fallback = style.letter_spacing.clone().map(|ls| format!("{}px", ls)).unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.letter_spacing = Some(px.into());
                    }
                }
                "wordspacing" => {
                    let fallback = style.word_spacing.clone().map(|ws| format!("{}px", ws)).unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Ok(px) = parse_px_or_float(&val_str) {
                        style.word_spacing = Some(px.into());
                    }
                }
                "textshadow" => {
                    let fallback = style.text_shadow.as_deref().unwrap_or("none");
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    style.text_shadow = Some(lerp_box_shadow_with_opts(&from_str, &to_str, eased_t, color_opts));
                }
                "textstrokewidth" => {
                    let fallback = style
                        .text_stroke_width.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.text_stroke_width = Some(lp);
                    }
                }
                "textstrokecolor" => {
                    let fallback = style
                        .text_stroke_color
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.text_stroke_color = Some(c);
                    }
                }
                "textstroke" => {
                    let fallback = style.text_stroke.as_deref().unwrap_or("1px #ffffff");
                    style.text_stroke = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "textdecorationcolor" => {
                    let fallback = style
                        .text_decoration_color
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(c) = Color::parse(&val_str) {
                        style.text_decoration_color = Some(c);
                    }
                }
                "textdecorationthickness" => {
                    let fallback = style
                        .text_decoration_thickness.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "1px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.text_decoration_thickness = Some(lp);
                    }
                }
                "textdecoration" => {
                    let fallback = match style.text_decoration {
                        Some(TextDecoration::Underline) => "underline",
                        Some(TextDecoration::LineThrough) => "line-through",
                        Some(TextDecoration::Overline) => "overline",
                        Some(TextDecoration::None) | None => "none",
                    };
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    style.text_decoration = match val_str
                        .trim()
                        .to_ascii_lowercase()
                        .replace('_', "-")
                        .as_str()
                    {
                        "none" => Some(TextDecoration::None),
                        "underline" => Some(TextDecoration::Underline),
                        "line-through" | "linethrough" => Some(TextDecoration::LineThrough),
                        "overline" => Some(TextDecoration::Overline),
                        _ => style.text_decoration,
                    };
                    // Sync the multi-flag longhand from any line keywords
                    // present in the interpolated shorthand value.
                    {
                        use j2v_types::style::TextDecorationLine;
                        let mut bits = 0u8;
                        for tok in val_str.split_whitespace() {
                            bits |= match tok.to_ascii_lowercase().as_str() {
                                "underline" => TextDecorationLine::UNDERLINE,
                                "overline" => TextDecorationLine::OVERLINE,
                                "line-through" => TextDecorationLine::LINE_THROUGH,
                                "blink" => TextDecorationLine::BLINK,
                                _ => 0,
                            };
                        }
                        style.text_decoration_line = Some(TextDecorationLine { bits });
                    }
                }
                "baselineshift" => {
                    let fallback = style
                        .baseline_shift.clone()
                        .map(format_length_percentage)
                        .unwrap_or_else(|| "0px".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    if let Some(lp) = parse_length_percentage(&val_str) {
                        style.baseline_shift = Some(lp);
                    }
                }
                "boxsizing" => {
                    let fallback = match style.box_sizing {
                        Some(BoxSizing::BorderBox) => "border-box",
                        Some(BoxSizing::ContentBox) | None => "content-box",
                    };
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.box_sizing = match val_str.trim().to_ascii_lowercase().replace('_', "-").as_str() {
                        "border-box" | "borderbox" => Some(BoxSizing::BorderBox),
                        "content-box" | "contentbox" => Some(BoxSizing::ContentBox),
                        _ => style.box_sizing,
                    };
                }
                "wordbreak" => {
                    let fallback = match style.word_break {
                        Some(WordBreak::BreakAll) => "break-all",
                        Some(WordBreak::KeepAll) => "keep-all",
                        Some(WordBreak::BreakWord) => "break-word",
                        Some(WordBreak::Normal) | None => "normal",
                    };
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.word_break = match val_str.trim().to_ascii_lowercase().replace('_', "-").as_str() {
                        "break-all" | "breakall" => Some(WordBreak::BreakAll),
                        "keep-all" | "keepall" => Some(WordBreak::KeepAll),
                        "break-word" | "breakword" => Some(WordBreak::BreakWord),
                        "normal" => Some(WordBreak::Normal),
                        _ => style.word_break,
                    };
                }
                "overflowx" | "overflowy" => {
                    let fallback = match prop_clean.as_str() {
                        "overflowx" => style.overflow_x.or(style.overflow),
                        _ => style.overflow_y.or(style.overflow),
                    }
                    .map(|o| match o {
                        Overflow::Visible => "visible",
                        Overflow::Hidden => "hidden",
                        Overflow::Clip => "clip",
                        Overflow::Scroll => "scroll",
                        Overflow::Auto => "auto",
                    })
                    .unwrap_or("visible");
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    let parsed = match val_str.trim().to_ascii_lowercase().as_str() {
                        "visible" => Some(Overflow::Visible),
                        "hidden" => Some(Overflow::Hidden),
                        "clip" => Some(Overflow::Clip),
                        "scroll" => Some(Overflow::Scroll),
                        "auto" => Some(Overflow::Auto),
                        _ => None,
                    };
                    if prop_clean == "overflowx" {
                        style.overflow_x = parsed;
                    } else {
                        style.overflow_y = parsed;
                    }
                }
                "justifyitems" => {
                    let fallback = match style.justify_items {
                        Some(AlignItems::FlexStart) => "start",
                        Some(AlignItems::FlexEnd) => "end",
                        Some(AlignItems::Center) => "center",
                        Some(AlignItems::Baseline) => "baseline",
                        Some(AlignItems::Stretch) => "stretch",
                        None => "stretch",
                    };
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.justify_items = match val_str.trim().to_ascii_lowercase().replace('_', "-").as_str() {
                        "start" | "flex-start" => Some(AlignItems::FlexStart),
                        "end" | "flex-end" => Some(AlignItems::FlexEnd),
                        "center" => Some(AlignItems::Center),
                        "baseline" => Some(AlignItems::Baseline),
                        "stretch" => Some(AlignItems::Stretch),
                        _ => style.justify_items,
                    };
                }
                "justifyself" => {
                    let fallback = match style.justify_self {
                        Some(AlignSelf::FlexStart) => "start",
                        Some(AlignSelf::FlexEnd) => "end",
                        Some(AlignSelf::Center) => "center",
                        Some(AlignSelf::Baseline) => "baseline",
                        Some(AlignSelf::Stretch) => "stretch",
                        Some(AlignSelf::Auto) | None => "auto",
                    };
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.justify_self = match val_str.trim().to_ascii_lowercase().replace('_', "-").as_str() {
                        "start" | "flex-start" => Some(AlignSelf::FlexStart),
                        "end" | "flex-end" => Some(AlignSelf::FlexEnd),
                        "center" => Some(AlignSelf::Center),
                        "baseline" => Some(AlignSelf::Baseline),
                        "stretch" => Some(AlignSelf::Stretch),
                        "auto" => Some(AlignSelf::Auto),
                        _ => style.justify_self,
                    };
                }
                "gridautocolumns" => {
                    let fallback = style.grid_auto_columns.as_deref().unwrap_or("auto");
                    style.grid_auto_columns = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "gridautorows" => {
                    let fallback = style.grid_auto_rows.as_deref().unwrap_or("auto");
                    style.grid_auto_rows = Some(lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts));
                }
                "gridautoflow" => {
                    let fallback = match style.grid_auto_flow {
                        Some(GridAutoFlow::Row) => "row",
                        Some(GridAutoFlow::Column) => "column",
                        Some(GridAutoFlow::RowDense) => "row dense",
                        Some(GridAutoFlow::ColumnDense) => "column dense",
                        None => "row",
                    };
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.grid_auto_flow = match val_str.trim().to_ascii_lowercase().replace(['-', '_'], " ").as_str() {
                        "column" => Some(GridAutoFlow::Column),
                        "row dense" | "rowdense" => Some(GridAutoFlow::RowDense),
                        "column dense" | "columndense" => Some(GridAutoFlow::ColumnDense),
                        _ => Some(GridAutoFlow::Row),
                    };
                }
                "gridcolumnstart" | "gridcolumnend" | "gridrowstart" | "gridrowend" => {
                    let fallback = match prop_clean.as_str() {
                        "gridcolumnstart" => style.grid_column_start.as_ref().map(|p| p.as_str().into_owned()),
                        "gridcolumnend" => style.grid_column_end.as_ref().map(|p| p.as_str().into_owned()),
                        "gridrowstart" => style.grid_row_start.as_ref().map(|p| p.as_str().into_owned()),
                        _ => style.grid_row_end.as_ref().map(|p| p.as_str().into_owned()),
                    }
                    .unwrap_or_else(|| "auto".to_string());
                    let val_str = lerp_property_with_opts(from_val, to_val, &fallback, eased_t, color_opts);
                    let placement = if let Ok(n) = val_str.trim().parse::<i16>() {
                        GridPlacementValue::Index(n)
                    } else if let Ok(f) = val_str.trim().parse::<f32>() {
                        GridPlacementValue::Index(f.round() as i16)
                    } else {
                        GridPlacementValue::Custom(val_str.trim().to_string())
                    };
                    match prop_clean.as_str() {
                        "gridcolumnstart" => style.grid_column_start = Some(placement),
                        "gridcolumnend" => style.grid_column_end = Some(placement),
                        "gridrowstart" => style.grid_row_start = Some(placement),
                        _ => style.grid_row_end = Some(placement),
                    }
                }
                "gridtemplateareas" => {
                    let fallback = style
                        .grid_template_areas
                        .as_ref()
                        .map(|a| a.to_rows().join("; "))
                        .unwrap_or_default();
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.clone());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.grid_template_areas = Some(GridTemplateAreasValue::Single(val_str));
                }
                "gridarea" => {
                    let fallback = style.grid_area.as_deref().unwrap_or("");
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    let to_str = json_val_to_str(to_val);
                    let val_str = if eased_t < 0.5 { from_str } else { to_str };
                    style.grid_area = Some(val_str);
                }
                "content" => {
                    let fallback = "";
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str).unwrap_or_else(|| fallback.to_string());
                    if let (Ok(n1), Ok(n2)) = (from_str.parse::<f64>(), to_str.parse::<f64>()) {
                        let v = n1 + (n2 - n1) * eased_t as f64;
                        animated_content = Some(format_num(v as f32));
                    } else if eased_t < 0.5 {
                        animated_content = Some(from_str);
                    } else {
                        animated_content = Some(to_str);
                    }
                }
                // Phase 6 typography tracks (JSON PropertyAnimation path).
                "fontstretch" | "fontwidth" => {
                    use j2v_types::style::FontStretch;
                    let fallback_num = style
                        .font_stretch
                        .as_ref()
                        .and_then(|f| f.percent_value())
                        .unwrap_or(100.0);
                    let from_num = from_val
                        .and_then(|v| {
                            FontStretch::from_css_str(&json_val_to_str(v))
                                .and_then(|f| f.percent_value())
                        })
                        .unwrap_or(fallback_num);
                    let to_num = FontStretch::from_css_str(&json_val_to_str(to_val))
                        .and_then(|f| f.percent_value())
                        .unwrap_or(fallback_num);
                    style.font_stretch = Some(FontStretch::Percent(
                        (from_num + (to_num - from_num) * eased_t).max(0.0),
                    ));
                }
                "textindent" => {
                    use j2v_types::style::TextIndent;
                    let fallback = style
                        .text_indent
                        .clone()
                        .unwrap_or(TextIndent {
                            length: LengthPercentage::Points(0.0),
                            hanging: false,
                            each_line: false,
                        });
                    let from_ti = from_val
                        .and_then(|v| TextIndent::from_css_str(&json_val_to_str(v)))
                        .unwrap_or_else(|| fallback.clone());
                    let to_ti = TextIndent::from_css_str(&json_val_to_str(to_val))
                        .unwrap_or_else(|| fallback.clone());
                    if from_ti.hanging != to_ti.hanging
                        || from_ti.each_line != to_ti.each_line
                    {
                        style.text_indent = Some(if eased_t < 0.5 { from_ti } else { to_ti });
                    } else {
                        let val_str = lerp_property_with_opts(
                            Some(&serde_json::json!(format_length_percentage(from_ti.length.clone()))),
                            &serde_json::json!(format_length_percentage(to_ti.length.clone())),
                            &format_length_percentage(fallback.length.clone()),
                            eased_t,
                            color_opts,
                        );
                        if let Some(lp) = parse_length_percentage(&val_str) {
                            style.text_indent = Some(TextIndent {
                                length: lp,
                                hanging: from_ti.hanging,
                                each_line: from_ti.each_line,
                            });
                        }
                    }
                }
                "textunderlineoffset" => {
                    use j2v_types::style::TextUnderlineOffset;
                    let fallback = style
                        .text_underline_offset
                        .clone()
                        .unwrap_or(TextUnderlineOffset::Auto);
                    let from_v = from_val
                        .and_then(|v| TextUnderlineOffset::from_css_str(&json_val_to_str(v)))
                        .unwrap_or_else(|| fallback.clone());
                    let to_v = TextUnderlineOffset::from_css_str(&json_val_to_str(to_val))
                        .unwrap_or_else(|| fallback.clone());
                    style.text_underline_offset = Some(match (from_v, to_v) {
                        (
                            TextUnderlineOffset::Length(la),
                            TextUnderlineOffset::Length(lb),
                        ) => {
                            let fb = match &fallback {
                                TextUnderlineOffset::Length(lp) => format_length_percentage(lp.clone()),
                                TextUnderlineOffset::Auto => "0px".to_string(),
                            };
                            let val_str = lerp_property_with_opts(
                                Some(&serde_json::json!(format_length_percentage(la))),
                                &serde_json::json!(format_length_percentage(lb)),
                                &fb,
                                eased_t,
                                color_opts,
                            );
                            parse_length_percentage(&val_str)
                                .map(TextUnderlineOffset::Length)
                                .unwrap_or(TextUnderlineOffset::Auto)
                        }
                        (x, y) => {
                            if eased_t < 0.5 {
                                x
                            } else {
                                y
                            }
                        }
                    });
                }
                "tabsize" => {
                    use j2v_types::style::TabSize;
                    let fallback = style.tab_size.clone().unwrap_or(TabSize::INITIAL);
                    let from_v = from_val
                        .and_then(|v| TabSize::from_css_str(&json_val_to_str(v)))
                        .unwrap_or_else(|| fallback.clone());
                    let to_v = TabSize::from_css_str(&json_val_to_str(to_val))
                        .unwrap_or_else(|| fallback.clone());
                    style.tab_size = Some(match (from_v, to_v) {
                        (TabSize::Number(na), TabSize::Number(nb)) => {
                            TabSize::Number((na + (nb - na) * eased_t).max(0.0))
                        }
                        (TabSize::Length(la), TabSize::Length(lb)) => {
                            let fb = match &fallback {
                                TabSize::Length(lp) => format_length_percentage(lp.clone()),
                                TabSize::Number(_) => "8px".to_string(),
                            };
                            let val_str = lerp_property_with_opts(
                                Some(&serde_json::json!(format_length_percentage(la))),
                                &serde_json::json!(format_length_percentage(lb)),
                                &fb,
                                eased_t,
                                color_opts,
                            );
                            parse_length_percentage(&val_str)
                                .map(|lp| match lp {
                                    LengthPercentage::Points(p) => {
                                        TabSize::Length(LengthPercentage::Points(p.max(0.0)))
                                    }
                                    other => TabSize::Length(other),
                                })
                                .unwrap_or(TabSize::INITIAL)
                        }
                        (x, y) => {
                            if eased_t < 0.5 {
                                x
                            } else {
                                y
                            }
                        }
                    });
                }
                "textdecorationline" => {
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val
                        .map(json_val_to_str)
                        .unwrap_or_else(|| "none".to_string());
                    let chosen = if eased_t < 0.5 { from_str } else { to_str };
                    if let Some(line) =
                        j2v_types::style::TextDecorationLine::from_css_str(&chosen)
                    {
                        style.text_decoration_line = Some(line);
                        style.text_decoration = Some(line.to_text_decoration());
                    }
                }
                "webkittextfillcolor" => {
                    let fallback = style
                        .webkit_text_fill_color
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "#ffffff".to_string());
                    let val_str = lerp_property_with_opts(
                        from_val,
                        to_val,
                        &fallback,
                        eased_t,
                        color_opts,
                    );
                    if let Some(c) = Color::parse(&val_str) {
                        style.webkit_text_fill_color = Some(c);
                    }
                }
                "font" | "fontvariant" | "fontkerning" | "fontvariantcaps"
                | "fontvariantligatures" | "fontvariationsettings" | "textalignlast"
                | "textunderlineposition" | "textdecorationskipink" | "textwrapmode"
                | "textwrapstyle" | "whitespacecollapse" => {
                    // Discrete properties: hold the from-value until the
                    // midpoint, then jump (CSS discrete animation).
                    let to_str = json_val_to_str(to_val);
                    let from_str = from_val.map(json_val_to_str);
                    let chosen = if eased_t < 0.5 {
                        from_str.unwrap_or_else(|| to_str.clone())
                    } else {
                        to_str
                    };
                    j2v_types::apply_declaration(style, stripped_style, &chosen);
                }
                _ => {
                    let fallback = "";
                    let val_str = lerp_property_with_opts(from_val, to_val, fallback, eased_t, color_opts);
                    let json_val = if let Ok(u) = val_str.parse::<u64>() {
                        serde_json::json!(u)
                    } else if let Ok(n) = val_str.parse::<f64>() {
                        serde_json::json!(n)
                    } else if let Ok(b) = val_str.parse::<bool>() {
                        serde_json::json!(b)
                    } else {
                        serde_json::json!(val_str)
                    };

                    let mut camel_name = String::new();
                    let mut capitalize_next = false;
                    for c in stripped_style.chars() {
                        if c == '-' || c == '_' {
                            capitalize_next = true;
                        } else if capitalize_next {
                            camel_name.push(c.to_ascii_uppercase());
                            capitalize_next = false;
                        } else {
                            camel_name.push(c);
                        }
                    }

                    if let Ok(mut map) = serde_json::to_value(&*style) {
                        if let serde_json::Value::Object(ref mut m) = map {
                            m.insert(camel_name, json_val);
                            if let Ok(updated) = serde_json::from_value::<Style>(serde_json::Value::Object(m.clone())) {
                                *style = updated;
                            }
                        }
                    }
                }
            }
        }
    }

    animated_content
}

/// Resolves `el(...)` / `var(--j2v-*)` runtime expressions inside a
/// `PropertyAnimation`'s `from` / `to` values. Returns true when any value
/// changed. Pure: no node/project state is consulted beyond the supplied clock
/// and bounds lookup.
pub fn resolve_property_animation_exprs(
    anim: &mut PropertyAnimation,
    clock: Option<&j2v_types::FrameClock>,
    bounds: Option<&dyn j2v_types::BoundsLookup>,
    style_ctx: &j2v_types::computed::StyleContext,
    em_base: f32,
) -> bool {
    fn resolve_value(
        value: &mut serde_json::Value,
        prop: &str,
        clock: Option<&j2v_types::FrameClock>,
        bounds: Option<&dyn j2v_types::BoundsLookup>,
        style_ctx: &j2v_types::computed::StyleContext,
        em_base: f32,
    ) -> bool {
        let serde_json::Value::String(s) = value else {
            return false;
        };
        if !j2v_types::contains_time_var(s) && !j2v_types::contains_el_fn(s) {
            return false;
        }
        match j2v_types::css_math::resolve_runtime_css_expr_with_prop(
            s,
            clock,
            bounds,
            style_ctx,
            em_base,
            Some(prop),
        ) {
            Some(resolved) if resolved != *s => {
                *s = resolved;
                true
            }
            _ => false,
        }
    }

    let mut changed = false;
    for (prop, kf) in anim.properties.iter_mut() {
        if let Some(from) = kf.from.as_mut() {
            changed |= resolve_value(from, prop, clock, bounds, style_ctx, em_base);
        }
        changed |= resolve_value(&mut kf.to, prop, clock, bounds, style_ctx, em_base);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lerp_translate_zero_to_percent() {
        let s1 = "translateY(0)";
        let s2 = "translateY(-25%)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "translateY(-12.5%)");
    }

    #[test]
    fn test_tokenize_and_lerp_rotate_y() {
        let s1 = "rotateY(0deg)";
        let s2 = "rotateY(180deg)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "rotateY(90deg)");
    }

    #[test]
    fn test_lerp_complex_transform() {
        let s1 = "rotate(-30deg) scale(0.9)";
        let s2 = "rotate(30deg) scale(1.1)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "rotate(0deg) scale(1)");
    }

    #[test]
    fn test_transform_pairwise_prefix_and_matrix_suffix() {
        assert_eq!(
            lerp_css_string("rotate(0deg) translate(100px)", "rotate(720deg) scale(2) translate(200px)", 0.25),
            "rotate(180deg) matrix(1.25, 0, 0, 1.25, 175, 0)"
        );
        assert_eq!(
            lerp_css_string("scale(2) rotate(0deg) translate(100px)", "rotate(720deg) scale(2) translate(200px)", 0.25),
            "matrix(2, 0, 0, 2, 250, 0)"
        );
        assert_eq!(
            lerp_css_string("translateX(100px) scaleX(3)", "translateY(200px) scale(5)", 0.25),
            "translate(75px, 50px) scale(3.5, 2)"
        );
        assert_eq!(
            lerp_css_string("rotateX(90deg) translateX(100px)", "rotateY(0deg) translateY(200px)", 0.25),
            "rotateX(67.5deg) translate(75px, 50px)"
        );
        assert_eq!(
            lerp_css_string("rotateY(360deg)", "rotateX(720deg)", 0.5),
            "matrix(1, 0, 0, 1, 0, 0)"
        );
        assert_eq!(
            lerp_css_string("0px 0px", "80px 80px", 0.25),
            "20px 20px"
        );
        assert_eq!(lerp_css_string("0", "80px", 0.25), "20px");
    }

    #[test]
    fn test_lerp_outline_offset() {
        let s1 = "2px";
        let s2 = "16px";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "9px");
    }

    #[test]
    fn test_lerp_filter() {
        let s1 = "blur(0px) brightness(1)";
        let s2 = "blur(8px) brightness(1.5)";
        let mid = lerp_css_string(s1, s2, 0.5);
        assert_eq!(mid, "blur(4px) brightness(1.25)");
    }

    #[test]
    fn test_lerp_filter_none_and_empty_arg_identities() {
        assert_eq!(lerp_css_string("brightness(0)", "none", 0.5), "brightness(0.5)");
        assert_eq!(lerp_css_string("brightness(0)", "brightness()", 0.5), "brightness(0.5)");
        assert_eq!(lerp_css_string("none", "blur(10px)", 0.5), "blur(5px)");
        assert_eq!(lerp_css_string("grayscale(0)", "grayscale()", 0.5), "grayscale(0.5)");
    }

    #[test]
    fn test_lerp_position_keywords() {
        assert_eq!(
            lerp_css_string("center center", "left 20px top 20px", 0.25),
            "calc(5px + 37.5%) calc(5px + 37.5%)"
        );
        assert_eq!(
            lerp_css_string("center center", "right 20px bottom 20px", 1.0),
            "calc(-20px + 100%) calc(-20px + 100%)"
        );
        assert_eq!(lerp_css_string("center", "bottom", 0.5), "50% 75%");
        assert_eq!(lerp_css_string("center center", "center center", 0.5), "50% 50%");
    }

    #[test]
    fn test_lerp_color_oklab() {
        let c1 = "#000000";
        let c2 = "#ffffff";
        let mid = lerp_css_string(c1, c2, 0.5);
        // Midpoint should be around 50% gray
        assert!(mid.starts_with('#') || mid.starts_with("rgba"));
    }

    fn color_animation(trigger: &str, duration: &str, from: &str, to: &str) -> PropertyAnimation {
        let mut props = std::collections::HashMap::new();
        props.insert(
            "color".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(from)),
                to: serde_json::json!(to),
            },
        );
        PropertyAnimation {
            trigger_by: None,
            trigger: trigger.to_string(),
            duration: duration.to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }
    }

    fn color_components(c: Color) -> [u8; 3] {
        [
            (c.r * 255.0).round() as u8,
            (c.g * 255.0).round() as u8,
            (c.b * 255.0).round() as u8,
        ]
    }

    #[test]
    fn test_sequential_color_animations_do_not_leak_future_from_values() {
        let mut style = Style::default();
        style.color = Color::parse("#ffffff");
        let mut attrs = std::collections::HashMap::new();

        let anims = vec![
            color_animation("0.4s", "0.8s", "#38bdf8", "#ec4899"),
            color_animation("1.4s", "0.8s", "#ec4899", "#10b981"),
        ];

        // Before the first trigger the earliest `from` seeds the property;
        // the second animation's `from` must not leak backwards.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.0, 30);
        assert_eq!(color_components(style.color.unwrap()), [0x38, 0xbd, 0xf8]);

        // Mid-way through the first animation the color must be interpolated,
        // not already sitting on either endpoint.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.8, 30);
        let mid = color_components(style.color.unwrap());
        assert_ne!(mid, [0x38, 0xbd, 0xf8]);
        assert_ne!(mid, [0xec, 0x48, 0x99]);

        // End of the first animation.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 1.2, 30);
        assert_eq!(color_components(style.color.unwrap()), [0xec, 0x48, 0x99]);

        // Mid-way through the second animation.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 1.8, 30);
        let mid2 = color_components(style.color.unwrap());
        assert_ne!(mid2, [0xec, 0x48, 0x99]);
        assert_ne!(mid2, [0x10, 0xb9, 0x81]);
    }

    #[test]
    fn test_sequential_content_animation_does_not_show_future_state() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let mut props_a = std::collections::HashMap::new();
        props_a.insert(
            "content".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("A")),
                to: serde_json::json!("B"),
            },
        );
        let mut props_b = std::collections::HashMap::new();
        props_b.insert(
            "content".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("C")),
                to: serde_json::json!("D"),
            },
        );

        let anims = vec![
            PropertyAnimation {
                trigger_by: None,
                trigger: "0.5s".to_string(),
                duration: "0.5s".to_string(),
                easing: Some("linear".to_string()),
                color_space: None,
                hue: None,
                properties: props_a,
            },
            PropertyAnimation {
                trigger_by: None,
                trigger: "1.5s".to_string(),
                duration: "0.5s".to_string(),
                easing: Some("linear".to_string()),
                color_space: None,
                hue: None,
                properties: props_b,
            },
        ];

        let early = evaluate_property_animations(&mut style, &mut attrs, &anims, 0.0, 30);
        assert_eq!(early.as_deref(), Some("A"));

        let after_first = evaluate_property_animations(&mut style, &mut attrs, &anims, 1.25, 30);
        assert_eq!(after_first.as_deref(), Some("B"));

        let start_second = evaluate_property_animations(&mut style, &mut attrs, &anims, 1.5, 30);
        assert_eq!(start_second.as_deref(), Some("C"));
    }

    #[test]
    fn test_evaluate_attribute_animations() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();
        attrs.insert("zoom".to_string(), serde_json::json!(1.0));
        attrs.insert("panX".to_string(), serde_json::json!(0.0));

        let mut props = std::collections::HashMap::new();
        props.insert(
            "attrs.zoom".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(1.0)),
                to: serde_json::json!(3.0),
            },
        );
        props.insert(
            "attrs.panX".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(0.0)),
                to: serde_json::json!(400.0),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "2s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        evaluate_property_animations(&mut style, &mut attrs, &anims, 1.0, 30);
        let zoom_val = attrs.get("zoom").and_then(|v| v.as_f64()).unwrap();
        let pan_val = attrs.get("panX").and_then(|v| v.as_f64()).unwrap();
        assert!((zoom_val - 2.0).abs() < 1e-3, "zoom should be 2.0, got {}", zoom_val);
        assert!((pan_val - 200.0).abs() < 1e-3, "panX should be 200.0, got {}", pan_val);
    }

    #[test]
    fn test_lerp_float_unquantized() {
        // Opacity 0 to 1 at t=0.5 must produce 0.5, not 1 or 0
        let mid = lerp_css_string("0", "1", 0.5);
        assert_eq!(mid, "0.5");

        let q1 = lerp_css_string("0", "1", 0.25);
        assert_eq!(q1, "0.25");

        let px_mid = lerp_css_string("0px", "1px", 0.5);
        assert_eq!(px_mid, "0.5px");
    }

    #[test]
    fn test_style_dot_path_animation() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "style.opacity".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(0.0)),
                to: serde_json::json!(1.0),
            },
        );
        props.insert(
            "style.transform".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("scale(0.8)")),
                to: serde_json::json!("scale(1.0)"),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        let opacity = style.opacity.expect("style.opacity should be evaluated");
        assert!((opacity - 0.5).abs() < 1e-3, "opacity should be 0.5, got {}", opacity);
        assert!(style.transform.as_ref().unwrap().contains("scale(0.9)"));
    }

    #[test]
    fn test_extended_animatable_properties() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "fontSize".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("16px")),
                to: serde_json::json!("32px"),
            },
        );
        props.insert(
            "lineHeight".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(1.0)),
                to: serde_json::json!(2.0),
            },
        );
        props.insert(
            "width".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("100px")),
                to: serde_json::json!("200px"),
            },
        );
        props.insert(
            "top".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("0px")),
                to: serde_json::json!("50px"),
            },
        );
        props.insert(
            "borderTopColor".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("#000000")),
                to: serde_json::json!("#ffffff"),
            },
        );
        props.insert(
            "borderTopLeftRadius".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("0px")),
                to: serde_json::json!("20px"),
            },
        );
        props.insert(
            "style.scale".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(1.0)),
                to: serde_json::json!(2.0),
            },
        );
        props.insert(
            "style.rotate".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("0deg")),
                to: serde_json::json!("90deg"),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        match style.font_size {
            Some(LengthPercentage::Points(p)) => assert!((p - 24.0).abs() < 1e-3, "fontSize should be 24px, got {}", p),
            other => panic!("expected LengthPercentage::Points(24.0), got {:?}", other),
        }

        let lh = style.line_height.expect("lineHeight should be set").to_px();
        assert!((lh - 1.5).abs() < 1e-3, "lineHeight should be 1.5, got {}", lh);

        match style.width {
            Some(LengthPercentageAuto::Points(p)) => assert!((p - 150.0).abs() < 1e-3, "width should be 150px, got {}", p),
            other => panic!("expected LengthPercentageAuto::Points(150.0), got {:?}", other),
        }

        match style.top {
            Some(LengthPercentageAuto::Points(p)) => assert!((p - 25.0).abs() < 1e-3, "top should be 25px, got {}", p),
            other => panic!("expected LengthPercentageAuto::Points(25.0), got {:?}", other),
        }

        assert!(style.border_top_color.is_some(), "borderTopColor should be set");

        match style.border_top_left_radius {
            Some(LengthPercentage::Points(p)) => assert!((p - 10.0).abs() < 1e-3, "borderTopLeftRadius should be 10px, got {}", p),
            other => panic!("expected LengthPercentage::Points(10.0), got {:?}", other),
        }

        let tf = style.transform.expect("transform should have scale and rotate");
        assert!(tf.contains("scale(1.5)"), "transform should contain scale(1.5), got {}", tf);
        assert!(tf.contains("rotate(45deg)"), "transform should contain rotate(45deg), got {}", tf);
    }

    #[test]
    fn test_animated_visual_and_typography_styles() {
        let mut style = Style::default();
        style.text_shadow = Some("none".to_string());
        style.text_stroke = Some("1px #000000".to_string());
        style.border = Some("1px solid #000000".to_string());
        style.outline = Some("1px solid #000000".to_string());
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        let mut add = |name: &str, from: serde_json::Value, to: serde_json::Value| {
            props.insert(
                name.to_string(),
                j2v_types::animation::KeyframeProperty { from: Some(from), to },
            );
        };

        add(
            "textShadow",
            serde_json::json!("0 0 0px rgba(0,0,0,0)"),
            serde_json::json!("0 0 20px rgba(0,0,0,0.8)"),
        );
        add("textStrokeWidth", serde_json::json!("1px"), serde_json::json!("5px"));
        add("textStrokeColor", serde_json::json!("#000000"), serde_json::json!("#ffffff"));
        add("textStroke", serde_json::json!("1px #000000"), serde_json::json!("5px #ffffff"));
        add("textDecorationColor", serde_json::json!("#000000"), serde_json::json!("#ffffff"));
        add("textDecorationThickness", serde_json::json!("1px"), serde_json::json!("5px"));
        add("textDecoration", serde_json::json!("none"), serde_json::json!("underline"));
        add("baselineShift", serde_json::json!("0px"), serde_json::json!("20px"));
        add("perspective", serde_json::json!("400px"), serde_json::json!("800px"));
        add(
            "perspectiveOrigin",
            serde_json::json!("0% 0%"),
            serde_json::json!("100% 100%"),
        );
        add(
            "backgroundSize",
            serde_json::json!("10px 10px"),
            serde_json::json!("50px 50px"),
        );
        add(
            "backgroundPosition",
            serde_json::json!("0% 0%"),
            serde_json::json!("100% 100%"),
        );
        add(
            "maskSize",
            serde_json::json!("10px 10px"),
            serde_json::json!("50px 50px"),
        );
        add(
            "maskPosition",
            serde_json::json!("0% 0%"),
            serde_json::json!("100% 100%"),
        );
        add(
            "border",
            serde_json::json!("2px solid red"),
            serde_json::json!("6px solid red"),
        );
        add(
            "borderTop",
            serde_json::json!("2px solid red"),
            serde_json::json!("6px solid red"),
        );
        add(
            "borderRight",
            serde_json::json!("2px solid red"),
            serde_json::json!("6px solid red"),
        );
        add(
            "borderBottom",
            serde_json::json!("2px solid red"),
            serde_json::json!("6px solid red"),
        );
        add(
            "borderLeft",
            serde_json::json!("2px solid red"),
            serde_json::json!("6px solid red"),
        );
        add(
            "outline",
            serde_json::json!("1px solid red"),
            serde_json::json!("3px solid red"),
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        assert_eq!(style.text_shadow.as_deref(), Some("0 0 10px rgba(0,0,0,0.4)"));
        assert_eq!(style.text_stroke_width_px(), Some(3.0));
        assert!(style.text_stroke_color.is_some());
        assert_eq!(style.text_stroke.as_deref(), Some("5px #ffffff"));
        assert!(style.text_decoration_color.is_some());
        assert_eq!(style.text_decoration_thickness_px(), Some(3.0));
        assert_eq!(style.text_decoration, Some(TextDecoration::Underline));
        assert_eq!(style.baseline_shift_px(), Some(10.0));
        assert_eq!(style.perspective.as_ref().and_then(|p| p.to_px()), Some(600.0));
        assert_eq!(style.perspective_origin.as_deref(), Some("50% 50%"));
        assert_eq!(style.background_size.as_deref(), Some("30px 30px"));
        assert_eq!(style.background_position.as_deref(), Some("50% 50%"));
        assert_eq!(style.mask_size.as_deref(), Some("30px 30px"));
        assert_eq!(style.mask_position.as_deref(), Some("50% 50%"));
        assert_eq!(style.border.as_deref(), Some("4px solid red"));
        assert_eq!(style.border_top.as_deref(), Some("4px solid red"));
        assert_eq!(style.border_right.as_deref(), Some("4px solid red"));
        assert_eq!(style.border_bottom.as_deref(), Some("4px solid red"));
        assert_eq!(style.border_left.as_deref(), Some("4px solid red"));
        assert_eq!(style.outline.as_deref(), Some("2px solid red"));
    }

    #[test]
    fn test_generic_fallback_style_animation() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "fontWeight".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(300)),
                to: serde_json::json!(800),
            },
        );
        props.insert(
            "gap".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("10px")),
                to: serde_json::json!("50px"),
            },
        );
        props.insert(
            "flexDirection".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("row")),
                to: serde_json::json!("column"),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        // Test at t = 0.5
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        // Gap should interpolate from 10px to 50px -> 30px
        match style.gap {
            Some(LengthPercentage::Points(p)) => assert!((p - 30.0).abs() < 1e-3, "gap should be 30px, got {}", p),
            other => panic!("expected LengthPercentage::Points(30.0), got {:?}", other),
        }

        // FlexDirection discrete at t = 0.5 should be column
        assert_eq!(style.flex_direction, Some(j2v_types::style::FlexDirection::Column));

        // FontWeight numeric lerp from 300 to 800 at t = 0.5 -> 550
        assert_eq!(style.font_weight, Some(j2v_types::style::FontWeight::Numeric(550)));
    }

    #[test]
    fn test_font_weight_and_font_style_continuous_animation() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "fontWeight".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(300)),
                to: serde_json::json!(900),
            },
        );
        props.insert(
            "fontStyle".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("normal")),
                to: serde_json::json!("italic"),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        // At t = 0.25: fontWeight should be 300 + 600 * 0.25 = 450, fontStyle should be Normal
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.25, 30);
        assert_eq!(style.font_weight, Some(FontWeight::Numeric(450)));
        assert_eq!(style.font_style, Some(FontStyle::Normal));

        // At t = 0.75: fontWeight should be 300 + 600 * 0.75 = 750, fontStyle should be Italic
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.75, 30);
        assert_eq!(style.font_weight, Some(FontWeight::Numeric(750)));
        assert_eq!(style.font_style, Some(FontStyle::Italic));

        // Also test named weight interpolation "normal" (400) -> "bold" (700) at t = 0.5 -> 550
        let mut named_props = std::collections::HashMap::new();
        named_props.insert(
            "style.fontWeight".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("normal")),
                to: serde_json::json!("bold"),
            },
        );
        let named_anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: named_props,
        }];
        evaluate_property_animations(&mut style, &mut attrs, &named_anims, 0.5, 30);
        assert_eq!(style.font_weight, Some(FontWeight::Numeric(550)));
    }

    #[test]
    fn test_animated_content_and_parentheses_not_transform() {
        use j2v_types::style::Style;
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "content".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!("boxShadow: \"0 4px (Subtle)\"")),
                to: serde_json::json!("boxShadow: \"0 0 45px (Neon Glow)\""),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        // At t = 0.2: should still be from string
        let content_early = evaluate_property_animations(&mut style, &mut attrs, &anims, 0.2, 30);
        assert_eq!(content_early, Some("boxShadow: \"0 4px (Subtle)\"".to_string()));

        // At t = 0.8: should be to string (NOT a translate/rotate/scale string!)
        let content_late = evaluate_property_animations(&mut style, &mut attrs, &anims, 0.8, 30);
        assert_eq!(content_late, Some("boxShadow: \"0 0 45px (Neon Glow)\"".to_string()));

        // Also test lerp_css_string directly on strings with parentheses that are not transforms
        let s = lerp_css_string("status: (ok)", "status: (error)", 0.2);
        assert_eq!(s, "status: (ok)");
        let s_late = lerp_css_string("status: (ok)", "status: (error)", 0.8);
        assert_eq!(s_late, "status: (error)");
    }

    #[test]
    fn test_zindex_animation_interpolates_and_rounds() {
        let mut style = Style::default();
        style.z_index = Some(1);
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "zIndex".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(1)),
                to: serde_json::json!(10),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        // Midway between 1 and 10 is 5.5, rounded to the nearest integer.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        assert_eq!(style.z_index, Some(6));

        // Endpoints stay exact.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.0, 30);
        assert_eq!(style.z_index, Some(1));
        evaluate_property_animations(&mut style, &mut attrs, &anims, 1.0, 30);
        assert_eq!(style.z_index, Some(10));
    }

    #[test]
    fn test_zindex_animation_accepts_float_endpoints_and_style_prefix() {
        let mut style = Style::default();
        style.z_index = Some(0);
        let mut attrs = std::collections::HashMap::new();

        let mut props = std::collections::HashMap::new();
        props.insert(
            "style.z-index".to_string(),
            j2v_types::animation::KeyframeProperty {
                from: Some(serde_json::json!(1.2)),
                to: serde_json::json!(4.8),
            },
        );

        let anims = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: props,
        }];

        // 1.2 -> 4.8 at t=0.5 is 3.0.
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        assert_eq!(style.z_index, Some(3));
    }

    fn test_animation(
        entries: Vec<(&str, Option<serde_json::Value>, serde_json::Value)>,
    ) -> Vec<PropertyAnimation> {
        let mut properties = std::collections::HashMap::new();
        for (name, from, to) in entries {
            properties.insert(
                name.to_string(),
                j2v_types::animation::KeyframeProperty { from, to },
            );
        }
        vec![PropertyAnimation {
            trigger_by: None,
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties,
        }]
    }

    fn assert_points(lp: Option<LengthPercentage>, expected: f32) {
        match lp {
            Some(LengthPercentage::Points(p)) => {
                assert!((p - expected).abs() < 1e-3, "expected {}px, got {}px", expected, p)
            }
            other => panic!("expected LengthPercentage::Points({}), got {:?}", expected, other),
        }
    }

    fn assert_points_auto(lpa: Option<LengthPercentageAuto>, expected: f32) {
        match lpa {
            Some(LengthPercentageAuto::Points(p)) => {
                assert!((p - expected).abs() < 1e-3, "expected {}px, got {}px", expected, p)
            }
            other => panic!(
                "expected LengthPercentageAuto::Points({}), got {:?}",
                expected, other
            ),
        }
    }

    #[test]
    fn test_animates_gap_row_gap_and_column_gap() {
        let mut style = Style::default();
        style.gap = Some(LengthPercentage::Points(10.0));
        style.row_gap = Some(LengthPercentage::Points(20.0));
        style.column_gap = Some(LengthPercentage::Points(30.0));
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![
            ("gap", Some(serde_json::json!("10px")), serde_json::json!("50px")),
            ("rowGap", None, serde_json::json!("60px")),
            ("columnGap", Some(serde_json::json!("10%")), serde_json::json!("30%")),
        ]);

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        assert_points(style.gap, 30.0);
        assert_points(style.row_gap, 40.0);
        assert_eq!(style.column_gap, Some(LengthPercentage::Percent(0.2)));
    }

    #[test]
    fn test_animates_padding_shorthand_and_longhands() {
        // Shorthand with an implicit `from` uses the style's current padding.
        let mut style = Style::default();
        style.padding = Some(BoxEdges::default());
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![("padding", None, serde_json::json!("20px"))]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        let padding = style.padding.expect("padding should be interpolated");
        assert!(padding.is_uniform());
        assert_eq!(padding.top, LengthPercentage::Points(10.0));

        // Multi-value shorthand keeps each side independent.
        let mut style = Style::default();
        let anims = test_animation(vec![(
            "padding",
            Some(serde_json::json!("8px 16px")),
            serde_json::json!("24px 32px"),
        )]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        let padding = style.padding.expect("padding should be interpolated");
        assert_eq!(padding.top, LengthPercentage::Points(16.0));
        assert_eq!(padding.right, LengthPercentage::Points(24.0));
        assert_eq!(padding.bottom, LengthPercentage::Points(16.0));
        assert_eq!(padding.left, LengthPercentage::Points(24.0));

        // Longhands fall back to the matching side of the padding shorthand.
        let mut style = Style::default();
        style.padding = Some(BoxEdges {
            top: LengthPercentage::Points(4.0),
            right: LengthPercentage::Points(8.0),
            bottom: LengthPercentage::Points(12.0),
            left: LengthPercentage::Points(16.0),
        });
        let anims = test_animation(vec![
            ("paddingTop", None, serde_json::json!("20px")),
            ("paddingRight", None, serde_json::json!("16px")),
            ("paddingBottom", None, serde_json::json!("44px")),
            ("paddingLeft", None, serde_json::json!("48px")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        assert_points(style.padding_top, 12.0);
        assert_points(style.padding_right, 12.0);
        assert_points(style.padding_bottom, 28.0);
        assert_points(style.padding_left, 32.0);
    }

    #[test]
    fn test_animates_margin_shorthand_and_longhands() {
        let mut style = Style::default();
        style.margin = Some(LengthPercentageAuto::Points(10.0));
        style.margin_top = Some(LengthPercentageAuto::Points(4.0));
        style.margin_right = Some(LengthPercentageAuto::Points(8.0));
        style.margin_bottom = Some(LengthPercentageAuto::Points(12.0));
        style.margin_left = Some(LengthPercentageAuto::Points(16.0));
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![
            ("margin", None, serde_json::json!("30px")),
            ("marginTop", None, serde_json::json!("20px")),
            ("marginRight", None, serde_json::json!("16px")),
            ("marginBottom", None, serde_json::json!("44px")),
            ("marginLeft", None, serde_json::json!("48px")),
        ]);

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        assert_points_auto(style.margin, 20.0);
        assert_points_auto(style.margin_top, 12.0);
        assert_points_auto(style.margin_right, 12.0);
        assert_points_auto(style.margin_bottom, 28.0);
        assert_points_auto(style.margin_left, 32.0);
    }

    #[test]
    fn test_animates_flex_grow_shrink_and_basis() {
        let mut style = Style::default();
        style.flex_grow = Some(0.5);
        style.flex_shrink = Some(2.0);
        style.flex_basis = Some(LengthPercentageAuto::Points(100.0));
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![
            ("flexGrow", None, serde_json::json!(2.5)),
            ("flexShrink", None, serde_json::json!(4.0)),
            ("flexBasis", None, serde_json::json!("200px")),
        ]);

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        assert!((style.flex_grow.unwrap() - 1.5).abs() < 1e-3);
        assert!((style.flex_shrink.unwrap() - 3.0).abs() < 1e-3);
        assert_points_auto(style.flex_basis, 150.0);
    }

    #[test]
    fn test_animates_aspect_ratio_number_and_ratio_strings() {
        let mut style = Style::default();
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![(
            "aspectRatio",
            Some(serde_json::json!("16/9")),
            serde_json::json!("4/3"),
        )]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        let expected = (16.0 / 9.0 + 4.0 / 3.0) / 2.0;
        assert!((style.aspect_ratio.unwrap().ratio_value().unwrap() - expected).abs() < 1e-3);

        // Colon notation, numeric endpoints, and style fallback.
        let mut style = Style::default();
        style.aspect_ratio = Some(j2v_types::style::AspectRatio::Ratio(2.0, 1.0));
        let anims = test_animation(vec![("aspectRatio", None, serde_json::json!("1/2"))]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        assert!((style.aspect_ratio.unwrap().ratio_value().unwrap() - 1.25).abs() < 1e-3);

        let mut style = Style::default();
        let anims = test_animation(vec![(
            "aspectRatio",
            Some(serde_json::json!("16:9")),
            serde_json::json!(2.0),
        )]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.25, 30);
        let expected = (16.0 / 9.0) + (2.0 - 16.0 / 9.0) * 0.25;
        assert!((style.aspect_ratio.unwrap().ratio_value().unwrap() - expected).abs() < 1e-3);
    }

    #[test]
    fn test_animates_object_position_and_object_fit() {
        let mut style = Style::default();
        style.object_position = Some("0% 0%".to_string());
        style.object_fit = Some(ObjectFit::Cover);
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![
            ("objectPosition", None, serde_json::json!("100% 100%")),
            ("objectFit", Some(serde_json::json!("cover")), serde_json::json!("contain")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        assert_eq!(style.object_position.as_deref(), Some("50% 50%"));
        assert_eq!(style.object_fit, Some(ObjectFit::Contain));

        // Discrete fit values switch at the midpoint of the animation.
        let mut style = Style::default();
        let anims = test_animation(vec![(
            "objectFit",
            Some(serde_json::json!("cover")),
            serde_json::json!("fill"),
        )]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.25, 30);
        assert_eq!(style.object_fit, Some(ObjectFit::Cover));

        // Explicit position endpoints also interpolate numerically.
        let mut style = Style::default();
        let anims = test_animation(vec![(
            "objectPosition",
            Some(serde_json::json!("10% 20%")),
            serde_json::json!("30% 60%"),
        )]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);
        assert_eq!(style.object_position.as_deref(), Some("20% 40%"));
    }

    #[test]
    fn test_animates_line_clamp_max_lines_and_border_spacing() {
        let mut style = Style::default();
        style.line_clamp = Some(1);
        style.max_lines = Some(2);
        style.border_spacing = Some(LengthPercentage::Points(4.0));
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![
            ("lineClamp", Some(serde_json::json!(1)), serde_json::json!(4)),
            ("maxLines", None, serde_json::json!(6)),
            ("borderSpacing", None, serde_json::json!("20px")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.5, 30);

        assert_eq!(style.line_clamp, Some(3));
        assert_eq!(style.max_lines, Some(4));
        assert_points(style.border_spacing, 12.0);
    }

    #[test]
    fn test_box_shadow_continuous_interpolation() {
        let from = "0 4px 10px rgba(0,0,0,0.3)";
        let to = "0 0 45px #6366f1";

        let mid = lerp_box_shadow(from, to, 0.5);
        let parsed = parse_shadow_list(&mid);
        assert_eq!(parsed.len(), 1);
        let sh = &parsed[0];
        assert_eq!(sh.dx, 0.0);
        assert!((sh.dy - 2.0).abs() < 0.1);
        assert!((sh.blur - 27.5).abs() < 0.1);
        assert!(sh.color.a > 0.6 && sh.color.a < 0.7);
        assert!(sh.color.b > 0.08);

        // Test none to shadow (geometry preserved, alpha transitions according to CSS spec)
        let fade_in = lerp_box_shadow("none", "0 10px 20px #ff0000", 0.5);
        let parsed_fade = parse_shadow_list(&fade_in);
        assert_eq!(parsed_fade.len(), 1);
        assert_eq!(parsed_fade[0].dy, 10.0);
        assert_eq!(parsed_fade[0].blur, 20.0);
        assert!((parsed_fade[0].color.a - 0.5).abs() < 0.1);
    }

    #[test]
    fn test_background_clip_and_blend_mode_animation() {
        let mut style = Style::default();
        style.background_clip = Some("border-box".to_string());
        style.background_blend_mode = Some("normal".to_string());
        let mut attrs = std::collections::HashMap::new();

        let anims = test_animation(vec![
            ("backgroundClip", Some(serde_json::json!("border-box")), serde_json::json!("padding-box")),
            ("backgroundBlendMode", Some(serde_json::json!("normal")), serde_json::json!("multiply")),
        ]);

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.25, 30);
        assert_eq!(style.background_clip.as_deref(), Some("border-box"));
        assert_eq!(style.background_blend_mode.as_deref(), Some("normal"));

        evaluate_property_animations(&mut style, &mut attrs, &anims, 0.75, 30);
        assert_eq!(style.background_clip.as_deref(), Some("padding-box"));
        assert_eq!(style.background_blend_mode.as_deref(), Some("multiply"));
    }

    #[test]
    fn test_animates_visibility_step_transition() {
        let mut attrs = std::collections::HashMap::new();

        // 1. Transition from hidden to visible (CSS: becomes visible as soon as t > 0)
        let mut style = Style::default();
        style.visibility = Some(Visibility::Hidden);
        let anim_in = test_animation(vec![
            ("visibility", Some(serde_json::json!("hidden")), serde_json::json!("visible")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_in, 0.0, 30);
        assert_eq!(style.visibility, Some(Visibility::Hidden));

        evaluate_property_animations(&mut style, &mut attrs, &anim_in, 0.1, 30);
        assert_eq!(style.visibility, Some(Visibility::Visible));

        evaluate_property_animations(&mut style, &mut attrs, &anim_in, 1.0, 30);
        assert_eq!(style.visibility, Some(Visibility::Visible));

        // 2. Transition from visible to hidden (CSS: remains visible until t = 1.0)
        let mut style = Style::default();
        style.visibility = Some(Visibility::Visible);
        let anim_out = test_animation(vec![
            ("visibility", Some(serde_json::json!("visible")), serde_json::json!("hidden")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_out, 0.5, 30);
        assert_eq!(style.visibility, Some(Visibility::Visible));

        evaluate_property_animations(&mut style, &mut attrs, &anim_out, 0.99, 30);
        assert_eq!(style.visibility, Some(Visibility::Visible));

        evaluate_property_animations(&mut style, &mut attrs, &anim_out, 1.0, 30);
        assert_eq!(style.visibility, Some(Visibility::Hidden));
    }

    #[test]
    fn test_animates_order_and_grid_styles() {
        let mut attrs = std::collections::HashMap::new();

        // Test order interpolation and rounding
        let mut style = Style::default();
        style.order = Some(0);
        let anim_order = test_animation(vec![
            ("order", Some(serde_json::json!(0)), serde_json::json!(10)),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_order, 0.2, 30);
        assert_eq!(style.order, Some(2));
        evaluate_property_animations(&mut style, &mut attrs, &anim_order, 0.55, 30);
        assert_eq!(style.order, Some(6));

        // Test gridGap alias interpolation
        let mut style = Style::default();
        let anim_gap = test_animation(vec![
            ("gridGap", Some(serde_json::json!("10px")), serde_json::json!("50px")),
            ("gridColumnGap", Some(serde_json::json!("20px")), serde_json::json!("40px")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_gap, 0.5, 30);
        assert_points(style.grid_gap, 30.0);
        assert_points(style.grid_column_gap, 30.0);

        // Test gridAutoColumns track interpolation
        let mut style = Style::default();
        let anim_auto = test_animation(vec![
            ("gridAutoColumns", Some(serde_json::json!("100px 1fr")), serde_json::json!("200px 3fr")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_auto, 0.5, 30);
        assert_eq!(style.grid_auto_columns.as_deref(), Some("150px 2fr"));

        // Test grid placement coordinates
        let mut style = Style::default();
        let anim_place = test_animation(vec![
            ("gridColumnStart", Some(serde_json::json!(1)), serde_json::json!(5)),
            ("gridRowEnd", Some(serde_json::json!("span 1")), serde_json::json!("span 4")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_place, 0.5, 30);
        assert_eq!(style.grid_column_start, Some(GridPlacementValue::Index(3)));
        assert_eq!(style.grid_row_end, Some(GridPlacementValue::Custom("span 2.5".to_string())));

        // Test discrete style toggles (overflowX, boxSizing, justifyItems, wordBreak)
        let mut style = Style::default();
        let anim_discrete = test_animation(vec![
            ("overflowX", Some(serde_json::json!("visible")), serde_json::json!("hidden")),
            ("boxSizing", Some(serde_json::json!("content-box")), serde_json::json!("border-box")),
            ("justifyItems", Some(serde_json::json!("start")), serde_json::json!("center")),
            ("wordBreak", Some(serde_json::json!("normal")), serde_json::json!("break-all")),
            ("gridArea", Some(serde_json::json!("sidebar")), serde_json::json!("main")),
        ]);
        evaluate_property_animations(&mut style, &mut attrs, &anim_discrete, 0.25, 30);
        assert_eq!(style.overflow_x, Some(Overflow::Visible));
        assert_eq!(style.box_sizing, Some(BoxSizing::ContentBox));
        assert_eq!(style.justify_items, Some(AlignItems::FlexStart));
        assert_eq!(style.word_break, Some(WordBreak::Normal));
        assert_eq!(style.grid_area.as_deref(), Some("sidebar"));

        evaluate_property_animations(&mut style, &mut attrs, &anim_discrete, 0.75, 30);
        assert_eq!(style.overflow_x, Some(Overflow::Hidden));
        assert_eq!(style.box_sizing, Some(BoxSizing::BorderBox));
        assert_eq!(style.justify_items, Some(AlignItems::Center));
        assert_eq!(style.word_break, Some(WordBreak::BreakAll));
        assert_eq!(style.grid_area.as_deref(), Some("main"));
    }
}




#[cfg(test)]
mod runtime_animation_expr_tests {
    use super::resolve_property_animation_exprs;
    use j2v_types::animation::{KeyframeProperty, PropertyAnimation};
    use j2v_types::computed::StyleContext;
    use j2v_types::{BoundsLookup, ElementBounds, FrameClock};
    use std::collections::HashMap;

    struct MockBounds;
    impl BoundsLookup for MockBounds {
        fn get_bounds(&self, selector: &str, _visual: bool) -> Option<ElementBounds> {
            match selector.trim_start_matches('#') {
                "target" => Some(ElementBounds { x: 100.0, y: 0.0, width: 200.0, height: 80.0, local_x: 0.0, local_y: 0.0 }),
                _ => None,
            }
        }
        fn self_bounds(&self) -> Option<ElementBounds> { None }
        fn parent_bounds(&self) -> Option<ElementBounds> { None }
    }

    #[test]
    fn resolves_el_and_clock_exprs_in_property_animations() {
        let mut anim = PropertyAnimation {
            trigger_by: None,
            trigger: String::new(),
            duration: "1s".to_string(),
            easing: None,
            color_space: None,
            hue: None,
            properties: HashMap::from([
                (
                    "transform".to_string(),
                    KeyframeProperty {
                        from: Some(serde_json::json!("translateX(0px)")),
                        to: serde_json::json!("translateX(calc(el('target', 'cx') - 100px))"),
                    },
                ),
                (
                    "opacity".to_string(),
                    KeyframeProperty {
                        from: None,
                        to: serde_json::json!("var(--j2v-progress)"),
                    },
                ),
            ]),
        };
        let ctx = StyleContext::new(800.0, 600.0, 16.0);
        let clock = FrameClock { progress: 0.5, ..Default::default() };
        assert!(resolve_property_animation_exprs(
            &mut anim,
            Some(&clock),
            Some(&MockBounds),
            &ctx,
            16.0,
        ));
        assert_eq!(
            anim.properties["transform"].to,
            serde_json::json!("translateX(100px)")
        );
        assert_eq!(anim.properties["opacity"].to, serde_json::json!("0.5"));
    }
}
