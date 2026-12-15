//! Phase 5: interpolation for individual transform (`translate`, `scale`,
//! `rotate`) and CSS Motion Path (`offset-*`) `@keyframes` channels.

use j2v_types::values::LengthPercentage;

use crate::interpolate::{
    format_num, lerp_css_string, parse_length_percentage, tokenize_css, Token,
};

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

// ---------------------------------------------------------------------------
// Phase 5: individual transform & motion-path interpolation
// ---------------------------------------------------------------------------

/// Minimal numeric evaluator for `calc()` bodies (numbers with `%` treated
/// as /100, other units ignored after conversion, `sign`/`abs`/`min`/`max`/
/// `clamp`/`progress` supported). Returns `None` on malformed input.
fn eval_numeric_expr(s: &str) -> Option<f32> {
    struct P {
        chars: Vec<char>,
        pos: usize,
    }
    impl P {
        fn peek(&self) -> Option<char> {
            self.chars.get(self.pos).copied()
        }
        fn skip_ws(&mut self) {
            while matches!(self.peek(), Some(c) if c.is_whitespace()) {
                self.pos += 1;
            }
        }
        fn expr(&mut self) -> Option<f32> {
            self.skip_ws();
            let mut v = self.term()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some('+') => {
                        self.pos += 1;
                        v += self.term()?;
                    }
                    Some('-') => {
                        self.pos += 1;
                        v -= self.term()?;
                    }
                    _ => break,
                }
            }
            Some(v)
        }
        fn term(&mut self) -> Option<f32> {
            let mut v = self.factor()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some('*') => {
                        self.pos += 1;
                        v *= self.factor()?;
                    }
                    Some('/') => {
                        self.pos += 1;
                        let d = self.factor()?;
                        if d == 0.0 {
                            return None;
                        }
                        v /= d;
                    }
                    _ => break,
                }
            }
            Some(v)
        }
        fn factor(&mut self) -> Option<f32> {
            self.skip_ws();
            match self.peek()? {
                '-' => {
                    self.pos += 1;
                    Some(-self.factor()?)
                }
                '+' => {
                    self.pos += 1;
                    self.factor()
                }
                '(' => {
                    self.pos += 1;
                    let v = self.expr()?;
                    self.skip_ws();
                    if self.peek() != Some(')') {
                        return None;
                    }
                    self.pos += 1;
                    Some(v)
                }
                c if c.is_ascii_digit() || c == '.' => {
                    let start = self.pos;
                    while matches!(self.peek(), Some(c) if c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-') {
                        // Exponent signs only directly after e/E.
                        let ch = self.peek()?;
                        if (ch == '+' || ch == '-')
                            && !matches!(self.chars.get(self.pos - 1), Some('e' | 'E'))
                        {
                            break;
                        }
                        self.pos += 1;
                    }
                    let num: f32 = self.chars[start..self.pos].iter().collect::<String>().parse().ok()?;
                    let ustart = self.pos;
                    while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic() || c == '%') {
                        self.pos += 1;
                    }
                    let unit: String = self.chars[ustart..self.pos].iter().collect::<String>().to_ascii_lowercase();
                    Some(if unit == "%" { num / 100.0 } else { num })
                }
                c if c.is_ascii_alphabetic() => {
                    let start = self.pos;
                    while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                        self.pos += 1;
                    }
                    let name: String = self.chars[start..self.pos].iter().collect::<String>().to_ascii_lowercase();
                    self.skip_ws();
                    if self.peek() != Some('(') {
                        return None;
                    }
                    self.pos += 1;
                    let mut args: Vec<f32> = Vec::new();
                    loop {
                        args.push(self.expr()?);
                        self.skip_ws();
                        match self.peek() {
                            Some(',') => {
                                self.pos += 1;
                            }
                            Some(')') => {
                                self.pos += 1;
                                break;
                            }
                            _ => return None,
                        }
                    }
                    match name.as_str() {
                        "sign" if args.len() == 1 => {
                            Some(if args[0] > 0.0 { 1.0 } else if args[0] < 0.0 { -1.0 } else { 0.0 })
                        }
                        "abs" if args.len() == 1 => Some(args[0].abs()),
                        "min" if !args.is_empty() => args.iter().cloned().reduce(f32::min),
                        "max" if !args.is_empty() => args.iter().cloned().reduce(f32::max),
                        "clamp" if args.len() == 3 => {
                            Some(args[1].clamp(args[0].min(args[2]), args[0].max(args[2])))
                        }
                        "progress" if args.len() == 3 => {
                            let denom = args[2] - args[1];
                            if denom == 0.0 {
                                Some(0.0)
                            } else {
                                Some(((args[0] - args[1]) / denom).clamp(0.0, 1.0))
                            }
                        }
                        _ => None,
                    }
                }
                _ => None,
            }
        }
    }
    let mut p = P { chars: s.chars().collect(), pos: 0 };
    let v = p.expr()?;
    p.skip_ws();
    if p.pos == p.chars.len() && v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn strip_math_fn(tok: &str) -> Option<String> {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    for name in ["calc(", "min(", "max(", "clamp("] {
        if lower.starts_with(name) && t.ends_with(')') {
            return Some(t[name.len()..t.len() - 1].to_string());
        }
    }
    None
}

/// Angle token (plain or `calc()`) converted to degrees.
fn angle_token_deg(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if let Some(deg) = j2v_types::style::parse_css_angle_deg(t) {
        return Some(deg);
    }
    let inner = strip_math_fn(t)?;
    // Convert every dimensioned number to deg, leaving plain numbers.
    let chars: Vec<char> = inner.chars().collect();
    let mut out = String::with_capacity(inner.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_ascii_digit() || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let num: f32 = chars[start..i].iter().collect::<String>().parse().ok()?;
            let ustart = i;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '%') {
                i += 1;
            }
            let unit: String = chars[ustart..i].iter().collect::<String>().to_ascii_lowercase();
            let converted = match unit.as_str() {
                "deg" | "" => num,
                "grad" => num * 0.9,
                "rad" => num * 57.2957795,
                "turn" => num * 360.0,
                "%" => num / 100.0,
                _ => num,
            };
            out.push_str(&format_num(converted));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    eval_numeric_expr(&out)
}

/// Number-or-percentage token evaluated to a plain scale factor.
fn number_percentage_value(tok: &str) -> Option<f32> {
    let t = tok.trim();
    if let Ok(v) = t.parse::<f32>() {
        return v.is_finite().then_some(v);
    }
    if let Some(pct) = t.strip_suffix('%') {
        if let Ok(v) = pct.trim().parse::<f32>() {
            return v.is_finite().then_some(v / 100.0);
        }
    }
    let inner = strip_math_fn(t)?;
    eval_numeric_expr(&inner)
}

/// `(percent, px, pct_typed)` for one length-percentage token.
fn lp_pct_px(tok: &str) -> Option<(f32, f32, bool)> {
    let lp = parse_length_percentage(tok.trim())?;
    Some(match lp {
        LengthPercentage::Points(px) => (0.0, px, false),
        LengthPercentage::Percent(p) => (p * 100.0, 0.0, true),
        LengthPercentage::Calc(c) if !c.is_general() && c.min_px.is_none() && c.max_px.is_none() => {
            (c.pct * 100.0, c.px, c.pct != 0.0)
        }
        _ => return None,
    })
}

fn fmt_pct_px(pct: f32, px: f32, pct_typed: bool) -> String {
    if pct == 0.0 {
        if pct_typed && px != 0.0 {
            if px > 0.0 {
                format!("calc(0% + {}px)", format_num(px))
            } else {
                format!("calc(0% - {}px)", format_num(-px))
            }
        } else {
            format!("{}px", format_num(px))
        }
    } else if px == 0.0 {
        format!("{}%", format_num(pct))
    } else if px > 0.0 {
        format!("calc({}% + {}px)", format_num(pct), format_num(px))
    } else {
        format!("calc({}% - {}px)", format_num(pct), format_num(-px))
    }
}

fn is_none_keyword(s: &str) -> bool {
    matches!(
        s.trim().to_ascii_lowercase().as_str(),
        "none" | "initial" | "unset"
    )
}

/// Interpolates `translate` values component-wise (missing/`none` = zeros).
pub fn lerp_translate_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    let parse_side = |s: &str| -> Option<(Vec<(f32, f32, bool)>, usize)> {
        let t = s.trim();
        if is_none_keyword(t) {
            return Some((vec![(0.0, 0.0, false); 3], 0));
        }
        let toks = split_top_level_whitespace(t);
        if toks.is_empty() || toks.len() > 3 {
            return None;
        }
        let mut comps = Vec::with_capacity(3);
        for tok in &toks {
            comps.push(lp_pct_px(tok)?);
        }
        let count = comps.len();
        while comps.len() < 3 {
            comps.push((0.0, 0.0, false));
        }
        Some((comps, count))
    };
    let (Some((ca, na)), Some((cb, nb))) = (parse_side(a), parse_side(b)) else {
        return lerp_css_string(a, b, t);
    };
    let keep = na.max(nb).max(1).min(3);
    let mut out: Vec<String> = Vec::with_capacity(keep);
    let mut typed: Vec<bool> = Vec::with_capacity(keep);
    for i in 0..keep {
        let pct = ca[i].0 + (cb[i].0 - ca[i].0) * t;
        let px = ca[i].1 + (cb[i].1 - ca[i].1) * t;
        let pct_typed = ca[i].2 || cb[i].2;
        typed.push(pct_typed);
        out.push(fmt_pct_px(pct, px, pct_typed));
    }
    // Drop trailing zero-<length> components (never a `0%`).
    while out.len() > 1 {
        let last = out.len() - 1;
        let zero_px = out[last].ends_with("px")
            && !out[last].starts_with("calc(")
            && out[last][..out[last].len() - 2].parse::<f32>().is_ok_and(|v| v == 0.0);
        if zero_px && !typed[last] {
            out.pop();
            typed.pop();
        } else {
            break;
        }
    }
    out.join(" ")
}

/// Interpolates `scale` values (missing `y` = `x`, missing/`none` = identity).
pub fn lerp_scale_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    let parse_side = |s: &str| -> Option<([f32; 3], usize)> {
        let t = s.trim();
        if is_none_keyword(t) {
            return Some(([1.0, 1.0, 1.0], 0));
        }
        let toks = split_top_level_whitespace(t);
        if toks.is_empty() || toks.len() > 3 {
            return None;
        }
        let mut vals = [1.0f32; 3];
        for (i, tok) in toks.iter().enumerate() {
            vals[i] = number_percentage_value(tok)?;
        }
        if toks.len() == 1 {
            vals[1] = vals[0];
        }
        Some((vals, toks.len()))
    };
    let (Some((va, na)), Some((vb, nb))) = (parse_side(a), parse_side(b)) else {
        return lerp_css_string(a, b, t);
    };
    if na == 0 && nb == 0 {
        return "none".to_string();
    }
    let keep = na.max(nb).max(1);
    let mut out: Vec<String> = (0..keep)
        .map(|i| format_num(va[i] + (vb[i] - va[i]) * t))
        .collect();
    while out.len() == 3 && out[2] == "1" {
        out.pop();
    }
    while out.len() == 2 && out[1] == out[0] {
        out.pop();
    }
    out.join(" ")
}

struct RotateParts {
    axis: [f32; 3],
    angle: f32,
    keyword: bool,
}

fn parse_rotate_value(s: &str) -> Option<RotateParts> {
    let t = s.trim();
    if is_none_keyword(t) {
        return Some(RotateParts { axis: [0.0, 0.0, 1.0], angle: 0.0, keyword: true });
    }
    let toks = split_top_level_whitespace(t);
    if toks.is_empty() || toks.len() > 4 {
        return None;
    }
    let mut angle: Option<f32> = None;
    let mut axis_toks: Vec<&str> = Vec::new();
    for tok in &toks {
        if angle.is_none() {
            if let Some(deg) = angle_token_deg(tok) {
                angle = Some(deg);
                continue;
            }
        }
        axis_toks.push(tok.as_str());
    }
    let angle = angle?;
    match axis_toks.as_slice() {
        [] => Some(RotateParts { axis: [0.0, 0.0, 1.0], angle, keyword: true }),
        [only] => {
            let axis = match only.to_ascii_lowercase().as_str() {
                "x" => [1.0, 0.0, 0.0],
                "y" => [0.0, 1.0, 0.0],
                "z" => [0.0, 0.0, 1.0],
                _ => return None,
            };
            Some(RotateParts { axis, angle, keyword: true })
        }
        [x, y, z] => {
            let xv: f32 = x.trim().parse().ok()?;
            let yv: f32 = y.trim().parse().ok()?;
            let zv: f32 = z.trim().parse().ok()?;
            let len = (xv * xv + yv * yv + zv * zv).sqrt();
            if len < 1e-9 {
                return Some(RotateParts { axis: [0.0, 0.0, 1.0], angle: 0.0, keyword: false });
            }
            Some(RotateParts {
                axis: [xv / len, yv / len, zv / len],
                angle,
                keyword: false,
            })
        }
        _ => None,
    }
}

fn fmt_rotate_value(axis: [f32; 3], angle: f32, keyword_form: bool) -> String {
    let near = |v: f32, target: f32| (v - target).abs() < 1e-3;
    if keyword_form {
        if near(axis[0].abs(), 1.0) && near(axis[1], 0.0) && near(axis[2], 0.0) {
            let signed = if axis[0] < 0.0 { -angle } else { angle };
            return format!("x {}deg", format_num(signed));
        }
        if near(axis[1].abs(), 1.0) && near(axis[0], 0.0) && near(axis[2], 0.0) {
            let signed = if axis[1] < 0.0 { -angle } else { angle };
            return format!("y {}deg", format_num(signed));
        }
    }
    if near(axis[2].abs(), 1.0) && near(axis[0], 0.0) && near(axis[1], 0.0) {
        let signed = if axis[2] < 0.0 { -angle } else { angle };
        return format!("{}deg", format_num(signed));
    }
    format!(
        "{} {} {} {}deg",
        format_num(axis[0]),
        format_num(axis[1]),
        format_num(axis[2]),
        format_num(angle)
    )
}

/// Interpolates `rotate` values (none = identity `0deg`; zero-angle sides
/// adopt the other side's axis; parallel axes lerp the angle; otherwise
/// quaternion slerp, per CSS Transforms 2).
pub fn lerp_rotate_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    let (Some(pa), Some(pb)) = (parse_rotate_value(a), parse_rotate_value(b)) else {
        return lerp_css_string(a, b, t);
    };
    let keyword_form = pa.keyword && pb.keyword;
    let dot: f32 = pa.axis.iter().zip(pb.axis.iter()).map(|(x, y)| x * y).sum();
    let angle = pa.angle + (pb.angle - pa.angle) * t;
    if pa.angle == 0.0 {
        return fmt_rotate_value(pb.axis, angle, keyword_form);
    }
    if pb.angle == 0.0 {
        return fmt_rotate_value(pa.axis, angle, keyword_form);
    }
    if dot > 0.9999 {
        return fmt_rotate_value(pa.axis, angle, keyword_form);
    }
    // Quaternion slerp.
    let quat = |axis: [f32; 3], deg: f32| -> [f32; 4] {
        let half = deg.to_radians() / 2.0;
        let s = half.sin();
        [axis[0] * s, axis[1] * s, axis[2] * s, half.cos()]
    };
    let mut q1 = quat(pa.axis, pa.angle);
    let mut q2 = quat(pb.axis, pb.angle);
    let qdot: f32 = q1.iter().zip(q2.iter()).map(|(x, y)| x * y).sum();
    if qdot < 0.0 {
        for v in q2.iter_mut() {
            *v = -*v;
        }
    }
    let d_raw: f32 = q1.iter().zip(q2.iter()).map(|(x, y)| x * y).sum();
    let d: f32 = d_raw.clamp(-1.0, 1.0);
    let q: [f32; 4] = if d > 0.9995 {
        let mut v: Vec<f32> = q1.iter().zip(q2.iter()).map(|(x, y)| x + (y - x) * t).collect();
        let len = v.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
        v.iter_mut().for_each(|x| *x /= len);
        [v[0], v[1], v[2], v[3]]
    } else {
        let theta = d.acos();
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
        return fmt_rotate_value([0.0, 0.0, 1.0], 0.0, keyword_form);
    }
    let axis = [q[0] / sin_half, q[1] / sin_half, q[2] / sin_half];
    fmt_rotate_value(axis, angle_deg, keyword_form)
}

/// Interpolates `offset-distance` (single length-percentage, none = `0px`).
pub fn lerp_offset_distance_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    let parse_side = |s: &str| -> Option<(f32, f32, bool)> {
        if is_none_keyword(s) {
            Some((0.0, 0.0, false))
        } else {
            lp_pct_px(s.trim())
        }
    };
    let (Some((pa, xa, ta)), Some((pb, xb, tb))) = (parse_side(a), parse_side(b)) else {
        return lerp_css_string(a, b, t);
    };
    fmt_pct_px(pa + (pb - pa) * t, xa + (xb - xa) * t, ta || tb)
}

/// Interpolates `offset-rotate` (`auto`/`reverse` normalize to an auto
/// tangent offset; a bare angle is a fixed rotation).
pub fn lerp_offset_rotate_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    // (is_auto, offset_deg)
    let parse_side = |s: &str| -> Option<(bool, f32)> {
        let t = s.trim();
        if is_none_keyword(t) || t.eq_ignore_ascii_case("auto") {
            return Some((true, 0.0));
        }
        if t.eq_ignore_ascii_case("reverse") {
            return Some((true, 180.0));
        }
        let toks = split_top_level_whitespace(t);
        match toks.as_slice() {
            [only] => angle_token_deg(only).map(|deg| (false, deg)),
            [x, y] => {
                let kw_deg = |kw: &str, ang: &str| -> Option<(bool, f32)> {
                    let base = if kw.eq_ignore_ascii_case("reverse") { 180.0 } else { 0.0 };
                    angle_token_deg(ang).map(|deg| (true, base + deg))
                };
                if x.eq_ignore_ascii_case("auto") || x.eq_ignore_ascii_case("reverse") {
                    kw_deg(x, y)
                } else if y.eq_ignore_ascii_case("auto") || y.eq_ignore_ascii_case("reverse") {
                    kw_deg(y, x)
                } else {
                    None
                }
            }
            _ => None,
        }
    };
    let (Some((auto_a, off_a)), Some((auto_b, off_b))) = (parse_side(a), parse_side(b)) else {
        return lerp_css_string(a, b, t);
    };
    let value = off_a + (off_b - off_a) * t;
    if auto_a && auto_b {
        if value == 0.0 {
            "auto".to_string()
        } else {
            format!("auto {}deg", format_num(value))
        }
    } else if !auto_a && !auto_b {
        format!("{}deg", format_num(value))
    } else if value == 0.0 {
        "auto".to_string()
    } else {
        format!("auto {}deg", format_num(value))
    }
}

const OFFSET_PATH_BOXES: [&str; 8] = [
    "margin-box",
    "border-box",
    "padding-box",
    "content-box",
    "fill-box",
    "stroke-box",
    "view-box",
    "half-border-box",
];

fn split_offset_path_box(s: &str) -> Option<(String, String)> {
    let toks = split_top_level_whitespace(s.trim());
    if toks.is_empty() {
        return None;
    }
    let last_lower = toks.last()?.to_ascii_lowercase();
    if toks.len() > 1 && OFFSET_PATH_BOXES.contains(&last_lower.as_str()) {
        Some((toks[..toks.len() - 1].join(" "), last_lower))
    } else if toks.len() == 1 && OFFSET_PATH_BOXES.contains(&last_lower.as_str()) {
        Some((String::new(), last_lower))
    } else {
        Some((toks.join(" "), String::new()))
    }
}

fn offset_path_serialize(shape: &str, bx: &str) -> String {
    if shape.is_empty() {
        bx.to_string()
    } else if bx.is_empty() || bx == "border-box" {
        shape.to_string()
    } else {
        format!("{shape} {bx}")
    }
}

fn lerp_shape_inner_text(a: &str, b: &str, t: f32) -> Option<String> {
    let toks_a = tokenize_css(a);
    let toks_b = tokenize_css(b);
    if toks_a.len() != toks_b.len() || toks_a.is_empty() {
        return None;
    }
    let texts_ok = toks_a.iter().zip(toks_b.iter()).all(|(x, y)| match (x, y) {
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
    if !texts_ok {
        return None;
    }
    let mut out = String::new();
    for (x, y) in toks_a.iter().zip(toks_b.iter()) {
        match (x, y) {
            (Token::Text(t1), Token::Text(t2)) => {
                out.push_str(if t1.len() >= t2.len() { t1 } else { t2 });
            }
            (Token::Num(n1), Token::Num(n2)) => {
                out.push_str(&format_num(n1 + (n2 - n1) * t));
            }
            _ => return None,
        }
    }
    Some(out)
}

/// Normalizes SVG path data to absolute-command segments
/// `(command, params)` with implicit repetitions expanded.
fn normalize_svg_path_segments(d: &str) -> Option<Vec<(char, Vec<f32>)>> {
    #[derive(Clone, Copy)]
    enum Tok {
        Cmd(char),
        Num(f32),
    }
    let chars: Vec<char> = d.chars().collect();
    let mut toks: Vec<Tok> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() {
            toks.push(Tok::Cmd(c));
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
            toks.push(Tok::Num(v));
            continue;
        }
        if c == ',' || c.is_whitespace() {
            i += 1;
            continue;
        }
        return None;
    }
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
    let mut out: Vec<(char, Vec<f32>)> = Vec::new();
    let mut pos = 0usize;
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let (mut sx, mut sy) = (0.0f32, 0.0f32);
    let mut current_cmd: Option<char> = None;
    let mut first_moveto = false;
    while pos < toks.len() {
        match toks[pos] {
            Tok::Cmd(c) => {
                if arity(c) == usize::MAX {
                    return None;
                }
                current_cmd = Some(c);
                first_moveto = c == 'M' || c == 'm';
                pos += 1;
                if c == 'Z' || c == 'z' {
                    out.push(('Z', Vec::new()));
                    cx = sx;
                    cy = sy;
                    current_cmd = None;
                    continue;
                }
            }
            Tok::Num(_) => {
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
                Tok::Num(v) => params.push(v),
                Tok::Cmd(_) => return None,
            }
        }
        pos += n;
        // Absolutize coordinate params against the current point.
        match upper {
            'M' => {
                let x = if relative { cx + params[0] } else { params[0] };
                let y = if relative { cy + params[1] } else { params[1] };
                if first_moveto {
                    out.push(('M', vec![x, y]));
                    sx = x;
                    sy = y;
                    first_moveto = false;
                } else {
                    out.push(('L', vec![x, y]));
                }
                cx = x;
                cy = y;
            }
            'L' => {
                let x = if relative { cx + params[0] } else { params[0] };
                let y = if relative { cy + params[1] } else { params[1] };
                out.push(('L', vec![x, y]));
                cx = x;
                cy = y;
            }
            'H' => {
                let x = if relative { cx + params[0] } else { params[0] };
                out.push(('H', vec![x]));
                cx = x;
            }
            'V' => {
                let y = if relative { cy + params[0] } else { params[0] };
                out.push(('V', vec![y]));
                cy = y;
            }
            'C' => {
                let mut p = params.clone();
                if relative {
                    p[0] += cx;
                    p[1] += cy;
                    p[2] += cx;
                    p[3] += cy;
                    p[4] += cx;
                    p[5] += cy;
                }
                cx = p[4];
                cy = p[5];
                out.push(('C', p));
            }
            'S' | 'Q' => {
                let mut p = params.clone();
                if relative {
                    for k in 0..4 {
                        p[k] += if k % 2 == 0 { cx } else { cy };
                    }
                }
                cx = p[2];
                cy = p[3];
                out.push((upper, p));
            }
            'T' => {
                let x = if relative { cx + params[0] } else { params[0] };
                let y = if relative { cy + params[1] } else { params[1] };
                out.push(('T', vec![x, y]));
                cx = x;
                cy = y;
            }
            'A' => {
                let mut p = params.clone();
                if relative {
                    p[5] += cx;
                    p[6] += cy;
                }
                cx = p[5];
                cy = p[6];
                out.push(('A', p));
            }
            _ => return None,
        }
    }
    Some(out)
}

fn extract_path_quoted(s: &str) -> Option<(String, char)> {
    let t = s.trim();
    let (open, quote) = t
        .char_indices()
        .find(|(_, c)| *c == '\'' || *c == '"')?;
    let rest = &t[open + quote.len_utf8()..];
    let close = rest.rfind(quote)?;
    Some((rest[..close].to_string(), quote))
}

/// Interpolates `offset-path` values: matching `path()`/shape structures
/// lerp numerically; mismatched shapes or reference boxes flip discretely.
pub fn lerp_offset_path_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    let (Some((shape_a, box_a)), Some((shape_b, box_b))) =
        (split_offset_path_box(a), split_offset_path_box(b))
    else {
        return lerp_css_string(a, b, t);
    };
    let discrete = |t: f32| {
        if t < 0.5 {
            offset_path_serialize(&shape_a, &box_a)
        } else {
            offset_path_serialize(&shape_b, &box_b)
        }
    };
    if box_a != box_b {
        return discrete(t);
    }
    let fn_name = |s: &str| -> String {
        match s.trim().find('(') {
            Some(p) => s.trim()[..p].to_ascii_lowercase(),
            None => s.trim().to_ascii_lowercase(),
        }
    };
    let (name_a, name_b) = (fn_name(&shape_a), fn_name(&shape_b));
    if name_a != name_b {
        return discrete(t);
    }
    if name_a == "path" {
        let (Some((data_a, quote_a)), Some((data_b, _))) =
            (extract_path_quoted(&shape_a), extract_path_quoted(&shape_b))
        else {
            return discrete(t);
        };
        let (Some(segs_a), Some(segs_b)) = (
            normalize_svg_path_segments(&data_a),
            normalize_svg_path_segments(&data_b),
        ) else {
            return discrete(t);
        };
        if segs_a.len() != segs_b.len() {
            return discrete(t);
        }
        let mut body = String::new();
        for ((cmd_a, params_a), (cmd_b, params_b)) in segs_a.iter().zip(segs_b.iter()) {
            if cmd_a != cmd_b || params_a.len() != params_b.len() {
                return discrete(t);
            }
            if !body.is_empty() {
                body.push(' ');
            }
            body.push(*cmd_a);
            for (x, y) in params_a.iter().zip(params_b.iter()) {
                body.push(' ');
                body.push_str(&format_num(x + (y - x) * t));
            }
        }
        return offset_path_serialize(
            &format!("path({quote_a}{body}{quote_a})"),
            &box_a,
        );
    }
    if name_a.contains('(') || shape_a.contains('(') {
        let inner = |s: &str| -> Option<String> {
            let open = s.find('(')?;
            let close = s.rfind(')')?;
            if close <= open {
                return None;
            }
            Some(s[open + 1..close].to_string())
        };
        if let (Some(ia), Some(ib)) = (inner(&shape_a), inner(&shape_b)) {
            if let Some(lerped) = lerp_shape_inner_text(&ia, &ib, t) {
                return offset_path_serialize(&format!("{name_a}({lerped})"), &box_a);
            }
        }
    }
    discrete(t)
}

/// Interpolates the `offset` shorthand by longhand component.
pub fn lerp_offset_shorthand_value(a: &str, b: &str, t: f32) -> String {
    if a.trim() == b.trim() {
        return a.trim().to_string();
    }
    let parse = |s: &str| j2v_types::style_string::parse_offset_shorthand_value(s);
    let (Some(pa), Some(pb)) = (parse(a), parse(b)) else {
        return lerp_css_string(a, b, t);
    };
    let pick = |x: &Option<String>, y: &Option<String>| -> Option<String> {
        match (x, y) {
            (Some(u), Some(v)) => {
                if u == v {
                    Some(u.clone())
                } else {
                    Some(lerp_css_string(u, v, t))
                }
            }
            (Some(u), None) => Some(u.clone()),
            (None, Some(v)) => Some(v.clone()),
            (None, None) => None,
        }
    };
    let position = pick(&pa.position, &pb.position);
    let anchor = pick(&pa.anchor, &pb.anchor);
    let path = match (&pa.path, &pb.path) {
        (Some(u), Some(v)) => Some(lerp_offset_path_value(u, v, t)),
        (Some(u), None) => Some(u.clone()),
        (None, Some(v)) => Some(v.clone()),
        (None, None) => None,
    };
    let distance = lerp_offset_distance_value(
        pa.distance.as_deref().unwrap_or("0px"),
        pb.distance.as_deref().unwrap_or("0px"),
        t,
    );
    let rotate = lerp_offset_rotate_value(
        pa.rotate.as_deref().unwrap_or("auto"),
        pb.rotate.as_deref().unwrap_or("auto"),
        t,
    );
    let distance_default = distance == "0px" || distance == "0%";
    let rotate_default = rotate == "auto";
    let mut parts: Vec<String> = Vec::new();
    if let Some(pos) = &position {
        if pos != "normal" {
            parts.push(pos.clone());
        }
    }
    let path_needed = path.as_ref().is_some_and(|p| p != "none")
        || path.is_some()
            && (!distance_default || !rotate_default)
        || path.is_none() && (!distance_default || !rotate_default);
    if path_needed {
        parts.push(path.clone().unwrap_or_else(|| "none".to_string()));
    }
    if !distance_default {
        parts.push(distance);
    }
    if !rotate_default {
        parts.push(rotate);
    }
    if let Some(anch) = &anchor {
        if anch != "auto" {
            parts.push(format!("/ {anch}"));
        }
    }
    if parts.is_empty() {
        "none".to_string()
    } else {
        parts.join(" ")
    }
}
