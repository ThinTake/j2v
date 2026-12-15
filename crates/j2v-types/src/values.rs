use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::sync::Arc;

pub(crate) fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '\'' | '"' => quote = Some(c),
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn split_color_weight(s: &str) -> (&str, Option<f32>) {
    // Trailing `50%` weight; colors like `rgb(255, 0, 0)` contain commas but
    // no trailing weight, so only split on last space outside parens.
    let mut depth = 0i32;
    let mut last_space: Option<usize> = None;
    for (i, c) in s.char_indices() {
        if c == '(' {
            depth += 1;
        } else if c == ')' && depth > 0 {
            depth -= 1;
        } else if c.is_whitespace() && depth == 0 {
            last_space = Some(i);
        }
    }
    if let Some(idx) = last_space {
        let (head, tail) = (&s[..idx], s[idx..].trim());
        if let Some(pct) = tail.strip_suffix('%') {
            if let Ok(v) = pct.trim().parse::<f32>() {
                // Unclamped: `color-mix()` rejects out-of-range percentages.
                return (head.trim(), Some(v / 100.0));
            }
        }
    }
    (s, None)
}

/// True when `s` contains the `currentcolor` keyword as a standalone token
/// (case-insensitive, outside quoted strings).
pub fn contains_currentcolor(s: &str) -> bool {
    let bytes = s.as_bytes();
    let kw = b"currentcolor";
    if bytes.len() < kw.len() {
        return false;
    }
    let mut quote: Option<u8> = None;
    let mut i = 0usize;
    while i + kw.len() <= bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if bytes[i..i + kw.len()].eq_ignore_ascii_case(kw) {
            let before_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'-' || bytes[i - 1] == b'_');
            let after = i + kw.len();
            let after_ok = after >= bytes.len()
                || !(bytes[after].is_ascii_alphanumeric() || bytes[after] == b'-' || bytes[after] == b'_');
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Replaces every standalone `currentcolor` token (outside quotes) with the
/// `rgb()`/`rgba()` serialization of `color`.
pub fn substitute_currentcolor(s: &str, color: Color) -> String {
    let replacement = if (color.a - 1.0).abs() < 0.001 {
        format!(
            "rgb({}, {}, {})",
            (color.r.clamp(0.0, 1.0) * 255.0).round() as u32,
            (color.g.clamp(0.0, 1.0) * 255.0).round() as u32,
            (color.b.clamp(0.0, 1.0) * 255.0).round() as u32
        )
    } else {
        format!(
            "rgba({}, {}, {}, {})",
            (color.r.clamp(0.0, 1.0) * 255.0).round() as u32,
            (color.g.clamp(0.0, 1.0) * 255.0).round() as u32,
            (color.b.clamp(0.0, 1.0) * 255.0).round() as u32,
            fmt_color_component(color.a.clamp(0.0, 1.0))
        )
    };
    let bytes = s.as_bytes();
    let kw = b"currentcolor";
    let mut out = String::with_capacity(s.len());
    let mut quote: Option<u8> = None;
    let mut last = 0usize;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            i += 1;
            continue;
        }
        if i + kw.len() <= bytes.len() && bytes[i..i + kw.len()].eq_ignore_ascii_case(kw) {
            let before_ok = i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'-' || bytes[i - 1] == b'_');
            let after = i + kw.len();
            let after_ok = after >= bytes.len()
                || !(bytes[after].is_ascii_alphanumeric() || bytes[after] == b'-' || bytes[after] == b'_');
            if before_ok && after_ok {
                out.push_str(&s[last..i]);
                out.push_str(&replacement);
                last = after;
                i = after;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&s[last..]);
    out
}

/// Matching-paren span starting at the '(' at `open` in `bytes`.
fn matching_paren(bytes: &[u8], open: usize) -> Option<usize> {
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
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

const MATH_FN_NAMES: [&str; 12] = [
    "calc", "min", "max", "clamp", "sign", "abs", "floor", "ceil", "round", "mod", "rem", "hypot",
];

/// True when a math-function segment contains a bare alphabetic identifier
/// (a relative-color channel keyword such as `r`/`h` inside `calc()`), which
/// calc tokenization forbids.
fn math_segment_has_bare_ident(seg: &str) -> bool {
    let bytes = seg.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit() || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit()) {
            // Number plus optional unit/`%`.
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'%') {
                i += 1;
            }
        } else if b.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'-') {
                i += 1;
            }
            let word = &seg[start..i];
            let is_fn = i < bytes.len()
                && bytes[i] == b'('
                && MATH_FN_NAMES.iter().any(|f| word.eq_ignore_ascii_case(f));
            if !is_fn {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

/// True when a calc segment multiplies/divides two dimensioned operands
/// (e.g. `calc(0.56turn * -0.43turn)`), which CSS calc forbids.
fn math_segment_has_dim_product(seg: &str) -> bool {
    // Collect (has_unit, following_operator) operand runs at this level.
    let bytes = seg.as_bytes();
    let mut operands: Vec<(bool, Option<u8>)> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_digit()
            || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
            || ((b == b'-' || b == b'+')
                && i + 1 < bytes.len()
                && (bytes[i + 1].is_ascii_digit() || bytes[i + 1] == b'.'))
        {
            if b == b'-' || b == b'+' {
                i += 1;
            }
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let mut has_unit = false;
            while i < bytes.len() && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'%') {
                has_unit = true;
                i += 1;
            }
            // Following operator (skipping whitespace).
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let op = if j < bytes.len() && matches!(bytes[j], b'*' | b'/' | b'+' | b'-') {
                Some(bytes[j])
            } else {
                None
            };
            operands.push((has_unit, op));
        } else {
            i += 1;
        }
    }
    for pair in operands.windows(2) {
        if matches!(pair[0].1, Some(b'*') | Some(b'/')) && pair[0].0 && pair[1].0 {
            return true;
        }
    }
    false
}

/// Strict standard-color rejection beyond what the underlying parser checks:
/// percentage arguments to `sign()` (no percentage context in a color),
/// channel keywords inside relative-color math functions, and calc()
/// dimension products.
pub fn is_invalid_color_syntax(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    // `alpha()` is a CSS Color 5 draft function outside J2V's scope.
    if lower.trim_start().starts_with("alpha(") {
        return true;
    }
    // Legacy comma `rgb()`/`rgba()` channels must be uniformly numbers or
    // uniformly percentages (`rgb(10%, 20, 30%)` is invalid).
    for fname in ["rgb(", "rgba("] {
        let mut from = 0usize;
        while let Some(rel) = lower[from..].find(fname) {
            let open = from + rel + fname.len() - 1;
            if let Some(close) = matching_paren(lower.as_bytes(), open) {
                let inner = &lower[open + 1..close];
                if inner.contains(',') {
                    let parts: Vec<&str> = inner.split(',').collect();
                    let mut has_pct = false;
                    let mut has_num = false;
                    for part in parts.iter().take(3) {
                        let p = part.trim();
                        if p == "none" || p.starts_with("calc(") || p.starts_with("var(") {
                            continue;
                        }
                        if p.ends_with('%') {
                            has_pct = true;
                        } else if p.parse::<f32>().is_ok() {
                            has_num = true;
                        }
                    }
                    if has_pct && has_num {
                        return true;
                    }
                }
                from = close + 1;
            } else {
                break;
            }
        }
    }
    let bytes = lower.as_bytes();
    // Scan math-function segments anywhere in the value.
    let mut i = 0usize;
    while i < bytes.len() {
        let mut matched: Option<(&str, usize)> = None;
        for fname in MATH_FN_NAMES {
            if lower[i..].starts_with(&format!("{fname}(")) {
                matched = Some((fname, i + fname.len()));
                break;
            }
        }
        if let Some((fname, open)) = matched {
            let Some(close) = matching_paren(bytes, open) else {
                return true;
            };
            let seg = &lower[open + 1..close];
            if fname == "sign" && seg.contains('%') {
                return true;
            }
            if math_segment_has_bare_ident(seg) {
                return true;
            }
            if fname == "calc" && math_segment_has_dim_product(seg) {
                return true;
            }
            i = open + 1;
            continue;
        }
        i += 1;
    }
    false
}

/// True when a gradient/image value contains `sign()` with a percentage
/// argument (invalid without a percentage context; CSS Values 4).
pub fn contains_sign_percentage(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0usize;
    while i + 5 <= bytes.len() {
        if &lower[i..i + 5] == "sign(" {
            if let Some(close) = matching_paren(bytes, i + 4) {
                if lower[i + 5..close].contains('%') {
                    return true;
                }
            }
        }
        i += 1;
    }
    false
}

/// A CSS relative unit that must be resolved against a computed-style context
/// before layout or rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelativeUnit {
    Em,
    Rem,
    Vh,
    Vw,
    Vmin,
    Vmax,
    Ch,
    Ex,
    Lh,
    Rlh,
}

impl RelativeUnit {
    pub fn suffix(self) -> &'static str {
        match self {
            RelativeUnit::Em => "em",
            RelativeUnit::Rem => "rem",
            RelativeUnit::Vh => "vh",
            RelativeUnit::Vw => "vw",
            RelativeUnit::Vmin => "vmin",
            RelativeUnit::Vmax => "vmax",
            RelativeUnit::Ch => "ch",
            RelativeUnit::Ex => "ex",
            RelativeUnit::Lh => "lh",
            RelativeUnit::Rlh => "rlh",
        }
    }
}

/// A numeric value paired with an unresolved relative unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelativeLength {
    pub value: f32,
    pub unit: RelativeUnit,
}

impl RelativeLength {
    pub fn new(value: f32, unit: RelativeUnit) -> Self {
        Self { value, unit }
    }
}

impl fmt::Display for RelativeLength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value, self.unit.suffix())
    }
}

fn fmt_calc_num(value: f32) -> String {
    let value = if value.is_finite() { value } else { 0.0 };
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded.fract().abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let text = format!("{rounded:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// CSS px per absolute physical unit (CSS Values 4: 1in == 96px).
pub fn absolute_unit_factor(unit: &str) -> Option<f32> {
    match unit.to_ascii_lowercase().as_str() {
        "in" => Some(96.0),
        "cm" => Some(96.0 / 2.54),
        "mm" => Some(96.0 / 25.4),
        "q" => Some(96.0 / 101.6),
        "pt" => Some(96.0 / 72.0),
        "pc" => Some(16.0),
        _ => None,
    }
}

/// General nested mixed-unit `calc()` expression tree (CSS Values 4).
///
/// `Pct` stores a fraction (`0.5` for `50%`). Affine expressions are kept in
/// [`MixedLengthCalc`]'s `pct`/`px`/bounds fast path instead; this tree is
/// only built when an expression (e.g. `min(50% + 10px, 100% - 40px)`)
/// cannot be represented affinely.
#[derive(Debug, Clone, PartialEq)]
pub enum CalcExpr {
    Px(f32),
    Pct(f32),
    Add(Box<CalcExpr>, Box<CalcExpr>),
    Sub(Box<CalcExpr>, Box<CalcExpr>),
    Mul(Box<CalcExpr>, f32),
    Min(Vec<CalcExpr>),
    Max(Vec<CalcExpr>),
    Clamp(Box<CalcExpr>, Box<CalcExpr>, Box<CalcExpr>),
    Abs(Box<CalcExpr>),
    Sign(Box<CalcExpr>),
}

impl CalcExpr {
    #[inline]
    pub fn evaluate(&self, basis_px: f32) -> f32 {
        let basis = if basis_px.is_finite() { basis_px } else { 0.0 };
        let v = self.evaluate_raw(basis);
        if v.is_finite() { v } else { 0.0 }
    }

    fn evaluate_raw(&self, basis: f32) -> f32 {
        match self {
            CalcExpr::Px(v) => *v,
            CalcExpr::Pct(p) => basis * p,
            CalcExpr::Add(a, b) => a.evaluate_raw(basis) + b.evaluate_raw(basis),
            CalcExpr::Sub(a, b) => a.evaluate_raw(basis) - b.evaluate_raw(basis),
            CalcExpr::Mul(a, k) => a.evaluate_raw(basis) * k,
            CalcExpr::Min(args) => args
                .iter()
                .map(|a| a.evaluate_raw(basis))
                .fold(f32::INFINITY, f32::min),
            CalcExpr::Max(args) => args
                .iter()
                .map(|a| a.evaluate_raw(basis))
                .fold(f32::NEG_INFINITY, f32::max),
            CalcExpr::Clamp(lo, mid, hi) => {
                mid.evaluate_raw(basis)
                    .min(hi.evaluate_raw(basis))
                    .max(lo.evaluate_raw(basis))
            }
            CalcExpr::Abs(a) => a.evaluate_raw(basis).abs(),
            CalcExpr::Sign(a) => {
                let v = a.evaluate_raw(basis);
                if v > 0.0 {
                    1.0
                } else if v < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn is_finite(&self) -> bool {
        match self {
            CalcExpr::Px(v) | CalcExpr::Pct(v) => v.is_finite(),
            CalcExpr::Add(a, b) | CalcExpr::Sub(a, b) => a.is_finite() && b.is_finite(),
            CalcExpr::Mul(a, k) => a.is_finite() && k.is_finite(),
            CalcExpr::Min(args) | CalcExpr::Max(args) => args.iter().all(|a| a.is_finite()),
            CalcExpr::Clamp(lo, mid, hi) => lo.is_finite() && mid.is_finite() && hi.is_finite(),
            CalcExpr::Abs(a) | CalcExpr::Sign(a) => a.is_finite(),
        }
    }

    pub fn contains_percent(&self) -> bool {
        match self {
            CalcExpr::Pct(p) => *p != 0.0,
            CalcExpr::Px(_) => false,
            CalcExpr::Add(a, b) | CalcExpr::Sub(a, b) => {
                a.contains_percent() || b.contains_percent()
            }
            CalcExpr::Mul(a, _) => a.contains_percent(),
            CalcExpr::Min(args) | CalcExpr::Max(args) => {
                args.iter().any(|a| a.contains_percent())
            }
            CalcExpr::Clamp(lo, mid, hi) => {
                lo.contains_percent() || mid.contains_percent() || hi.contains_percent()
            }
            CalcExpr::Abs(a) | CalcExpr::Sign(a) => a.contains_percent(),
        }
    }

    fn bare(&self) -> String {
        match self {
            CalcExpr::Px(v) => format!("{}px", fmt_calc_num(*v)),
            CalcExpr::Pct(p) => format!("{}%", fmt_calc_num(p * 100.0)),
            CalcExpr::Add(a, b) => format!("{} + {}", a.operand(), b.operand()),
            CalcExpr::Sub(a, b) => format!("{} - {}", a.operand(), b.operand()),
            CalcExpr::Mul(a, k) => format!("{} * {}", a.operand(), fmt_calc_num(*k)),
            CalcExpr::Min(args) => format!(
                "min({})",
                args.iter().map(|a| a.bare()).collect::<Vec<_>>().join(", ")
            ),
            CalcExpr::Max(args) => format!(
                "max({})",
                args.iter().map(|a| a.bare()).collect::<Vec<_>>().join(", ")
            ),
            CalcExpr::Clamp(lo, mid, hi) => {
                format!("clamp({}, {}, {})", lo.bare(), mid.bare(), hi.bare())
            }
            CalcExpr::Abs(a) => format!("abs({})", a.bare()),
            CalcExpr::Sign(a) => format!("sign({})", a.bare()),
        }
    }

    fn operand(&self) -> String {
        match self {
            CalcExpr::Add(..) | CalcExpr::Sub(..) => format!("({})", self.bare()),
            _ => self.bare(),
        }
    }

    pub fn to_css_string(&self) -> String {
        match self {
            CalcExpr::Add(..) | CalcExpr::Sub(..) | CalcExpr::Mul(..) => {
                format!("calc({})", self.bare())
            }
            _ => self.bare(),
        }
    }
}

impl fmt::Display for CalcExpr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_css_string())
    }
}

/// A resolved linear combination of containing-block percentage and pixels:
/// `resolved_px = basis_px * pct + px`, with optional px clamping.
///
/// Example: `calc(100% - 48px)` => `MixedLengthCalc { pct: 1.0, px: -48.0, .. }`.
/// `clamp(200px, 50% - 20px, 400px)` carries `min_px = Some(200.0)`,
/// `max_px = Some(400.0)`. Non-affine nested expressions live in `expr`
/// (affine fields are then zero/`None`); `evaluate` dispatches on it.
#[derive(Debug, Clone, PartialEq)]
pub struct MixedLengthCalc {
    /// Fraction of the percentage basis: `100% == 1.0`.
    pub pct: f32,
    /// Pixel offset after `em`/`rem`/`vw`/`vh` resolution.
    pub px: f32,
    pub min_px: Option<f32>,
    pub max_px: Option<f32>,
    /// General nested expression tree, when not affine-representable.
    pub expr: Option<Arc<CalcExpr>>,
}

impl Default for MixedLengthCalc {
    fn default() -> Self {
        Self::new(0.0, 0.0)
    }
}

impl MixedLengthCalc {
    pub fn new(pct: f32, px: f32) -> Self {
        Self { pct, px, min_px: None, max_px: None, expr: None }
    }

    pub fn clamped(pct: f32, px: f32, min_px: Option<f32>, max_px: Option<f32>) -> Self {
        Self { pct, px, min_px, max_px, expr: None }
    }

    pub fn from_expr(expr: CalcExpr) -> Self {
        Self {
            pct: 0.0,
            px: 0.0,
            min_px: None,
            max_px: None,
            expr: Some(Arc::new(expr)),
        }
    }

    pub(crate) fn from_arc_expr(expr: Arc<CalcExpr>) -> Self {
        Self { pct: 0.0, px: 0.0, min_px: None, max_px: None, expr: Some(expr) }
    }

    #[inline]
    pub fn is_general(&self) -> bool {
        self.expr.is_some()
    }

    pub fn is_finite(&self) -> bool {
        if let Some(expr) = &self.expr {
            return expr.is_finite();
        }
        self.pct.is_finite()
            && self.px.is_finite()
            && self.min_px.map_or(true, |m| m.is_finite())
            && self.max_px.map_or(true, |m| m.is_finite())
    }

    #[inline]
    pub fn evaluate(&self, basis_px: f32) -> f32 {
        if let Some(expr) = &self.expr {
            return expr.evaluate(basis_px);
        }
        let basis = if basis_px.is_finite() { basis_px } else { 0.0 };
        let mut v = basis * self.pct + self.px;
        if let Some(lo) = self.min_px {
            if lo.is_finite() {
                v = v.max(lo);
            }
        }
        if let Some(hi) = self.max_px {
            if hi.is_finite() {
                v = v.min(hi);
            }
        }
        if v.is_finite() { v } else { 0.0 }
    }

    /// CSS text form, e.g. `calc(100% - 48px)` or
    /// `clamp(200px, calc(50% - 20px), 400px)`. Round-trips through
    /// `parse_length_token`.
    pub fn to_css_string(&self) -> String {
        if let Some(expr) = &self.expr {
            return expr.to_css_string();
        }
        let inner = if self.pct == 0.0 {
            format!("{}px", fmt_calc_num(self.px))
        } else {
            let pct_part = format!("{}%", fmt_calc_num(self.pct * 100.0));
            if self.px == 0.0 {
                format!("calc({pct_part})")
            } else if self.px > 0.0 {
                format!("calc({pct_part} + {}px)", fmt_calc_num(self.px))
            } else {
                format!("calc({pct_part} - {}px)", fmt_calc_num(-self.px))
            }
        };
        match (self.min_px, self.max_px) {
            (Some(lo), Some(hi)) => {
                format!("clamp({}px, {inner}, {}px)", fmt_calc_num(lo), fmt_calc_num(hi))
            }
            (Some(lo), None) => format!("max({}px, {inner})", fmt_calc_num(lo)),
            (None, Some(hi)) => format!("min({}px, {inner})", fmt_calc_num(hi)),
            (None, None) => inner,
        }
    }
}

impl fmt::Display for MixedLengthCalc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_css_string())
    }
}

/// Splits a CSS value list on top-level whitespace, keeping parenthesized
/// groups (`calc(100% - 48px)`) intact.
fn split_value_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q {
                quote = None;
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
            cur.push(ch);
        } else if ch == '(' {
            depth += 1;
            cur.push(ch);
        } else if ch == ')' && depth > 0 {
            depth -= 1;
            cur.push(ch);
        } else if ch.is_whitespace() && depth == 0 {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
                cur.clear();
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

pub(crate) const MATH_FN_PREFIXES: [&str; 21] = [
    "calc(",
    "min(",
    "max(",
    "clamp(",
    "abs(",
    "sign(",
    "round(",
    "mod(",
    "rem(",
    "pow(",
    "sqrt(",
    "hypot(",
    "log(",
    "exp(",
    "sin(",
    "cos(",
    "tan(",
    "asin(",
    "acos(",
    "atan2(",
    "atan(",
];

fn starts_with_math_fn(token: &str) -> bool {
    let lower = token.trim().to_ascii_lowercase();
    MATH_FN_PREFIXES.iter().any(|f| lower.starts_with(f))
}

/// Parses one CSS length token. Percentages are returned as a fraction
/// (0.5 for `"50%"`); relative units are retained until the computed-style
/// pass resolves them.
pub fn parse_length_token(token: &str) -> Result<LengthPercentage, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("empty length value".to_string());
    }
    if token.starts_with("${") || (token.starts_with('$') && token.len() > 1) {
        return Ok(LengthPercentage::Points(0.0));
    }
    if starts_with_math_fn(token) {
        // Direct-parse fallback (no computed-style context yet): pure `%`/`px`
        // expressions are exact; `em`/`rem`/viewport units inside a directly
        // deserialized calc use the neutral 16px root fallback. The project
        // load path defers these to `raw_css_decls` and resolves them with the
        // real context in `computed.rs`.
        let ctx = crate::computed::StyleContext::new(0.0, 0.0, 16.0);
        return crate::css_math::eval_mixed_length_calc(token, &ctx, 16.0)
            .map(LengthPercentage::Calc)
            .ok_or_else(|| format!("Invalid length: '{}'", token));
    }
    if let Some(number) = token.strip_suffix('%') {
        let pct = number
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Invalid percentage: '{}'", token))?
            / 100.0;
        return Ok(LengthPercentage::Percent(pct));
    }

    let lower = token.to_ascii_lowercase();
    // Check longer/more specific suffixes first: `rem` ends with `em`,
    // `rlh` ends with `lh`, `vmin` ends with `in`.
    const RELATIVE_UNITS: [(RelativeUnit, &str); 10] = [
        (RelativeUnit::Rem, "rem"),
        (RelativeUnit::Vmin, "vmin"),
        (RelativeUnit::Vmax, "vmax"),
        (RelativeUnit::Rlh, "rlh"),
        (RelativeUnit::Em, "em"),
        (RelativeUnit::Vh, "vh"),
        (RelativeUnit::Vw, "vw"),
        (RelativeUnit::Ch, "ch"),
        (RelativeUnit::Ex, "ex"),
        (RelativeUnit::Lh, "lh"),
    ];
    for (unit, suffix) in RELATIVE_UNITS {
        if let Some(number) = lower.strip_suffix(suffix) {
            let value = token[..number.len()]
                .trim()
                .parse::<f32>()
                .map_err(|_| format!("Invalid length: '{}'", token))?;
            return Ok(LengthPercentage::Relative(RelativeLength::new(value, unit)));
        }
    }

    // Absolute physical units resolve immediately to px (96px per inch).
    const ABSOLUTE_UNITS: [&str; 6] = ["in", "cm", "mm", "q", "pt", "pc"];
    for suffix in ABSOLUTE_UNITS {
        if let Some(number) = lower.strip_suffix(suffix) {
            let value: f32 = token[..number.len()]
                .trim()
                .parse()
                .map_err(|_| format!("Invalid length: '{}'", token))?;
            let factor = absolute_unit_factor(suffix).unwrap_or(0.0);
            let pts = value * factor;
            if !pts.is_finite() {
                return Err(format!("Invalid length: '{}'", token));
            }
            return Ok(LengthPercentage::Points(pts));
        }
    }

    if let Some(number) = lower.strip_suffix("px") {
        let pts = token[..number.len()]
            .trim()
            .parse::<f32>()
            .map_err(|_| format!("Invalid length: '{}'", token))?;
        return Ok(LengthPercentage::Points(pts));
    }
    if let Ok(pts) = token.parse::<f32>() {
        return Ok(LengthPercentage::Points(pts));
    }

    Err(format!(
        "Invalid length: '{}' — use px, %, em, rem, vh, vw, vmin, vmax, ch, ex, lh, rlh, in, cm, mm, q, pt, pc, or a plain number",
        token
    ))
}

/// CSS Length that can be points (px), percentage, an unresolved relative
/// unit, or auto.
#[derive(Debug, Clone, PartialEq)]
pub enum LengthPercentageAuto {
    Auto,
    Points(f32),
    Percent(f32), // 0.0 to 1.0 (e.g. 50% = 0.5)
    Relative(RelativeLength),
    Calc(MixedLengthCalc),
}

impl Serialize for LengthPercentageAuto {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            LengthPercentageAuto::Auto => serializer.serialize_str("auto"),
            LengthPercentageAuto::Points(pts) => serializer.serialize_f32(*pts),
            LengthPercentageAuto::Percent(pct) => {
                serializer.serialize_str(&format!("{}%", pct * 100.0))
            }
            LengthPercentageAuto::Relative(rel) => {
                serializer.serialize_str(&rel.to_string())
            }
            LengthPercentageAuto::Calc(calc) => {
                serializer.serialize_str(&calc.to_css_string())
            }
        }
    }
}

impl<'de> Deserialize<'de> for LengthPercentageAuto {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Number(num) => {
                Ok(LengthPercentageAuto::Points(num.as_f64().unwrap() as f32))
            }
            serde_json::Value::String(s) => {
                let trimmed = s.trim();
                let token = if starts_with_math_fn(trimmed) {
                    trimmed
                } else {
                    trimmed.split_whitespace().next().unwrap_or(trimmed)
                };
                if token.eq_ignore_ascii_case("auto") {
                    return Ok(LengthPercentageAuto::Auto);
                }
                parse_length_token(token)
                    .map(|lp| match lp {
                        LengthPercentage::Points(pts) => LengthPercentageAuto::Points(pts),
                        LengthPercentage::Percent(pct) => LengthPercentageAuto::Percent(pct),
                        LengthPercentage::Relative(rel) => LengthPercentageAuto::Relative(rel),
                        LengthPercentage::Calc(calc) => LengthPercentageAuto::Calc(calc),
                    })
                    .map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom("Expected number or string for length")),
        }
    }
}

/// CSS Length that can be points (px), percentage, or an unresolved relative
/// unit.
#[derive(Debug, Clone, PartialEq)]
pub enum LengthPercentage {
    Points(f32),
    Percent(f32), // 0.0 to 1.0
    Relative(RelativeLength),
    Calc(MixedLengthCalc),
}

impl Serialize for LengthPercentage {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            LengthPercentage::Points(pts) => serializer.serialize_f32(*pts),
            LengthPercentage::Percent(pct) => {
                serializer.serialize_str(&format!("{}%", pct * 100.0))
            }
            LengthPercentage::Relative(rel) => {
                serializer.serialize_str(&rel.to_string())
            }
            LengthPercentage::Calc(calc) => {
                serializer.serialize_str(&calc.to_css_string())
            }
        }
    }
}

impl<'de> Deserialize<'de> for LengthPercentage {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Number(num) => {
                Ok(LengthPercentage::Points(num.as_f64().unwrap() as f32))
            }
            serde_json::Value::String(s) => {
                let trimmed = s.trim();
                let token = if starts_with_math_fn(trimmed) {
                    trimmed
                } else {
                    trimmed.split_whitespace().next().unwrap_or(trimmed)
                };
                parse_length_token(token).map_err(D::Error::custom)
            }
            _ => Err(D::Error::custom("Expected number or string for length")),
        }
    }
}

impl LengthPercentage {
    /// Returns the numeric value for already-computed lengths. Relative units
    /// must be resolved by the computed-style pass first; they fall back to
    /// zero (with a debug assertion) if they leak through.
    #[inline]
    pub fn to_px(&self) -> f32 {
        match self {
            LengthPercentage::Points(pts) => *pts,
            LengthPercentage::Percent(pct) => *pct,
            LengthPercentage::Relative(rel) => {
                debug_assert!(false, "unresolved relative length: {}", rel);
                0.0
            }
            LengthPercentage::Calc(calc) => calc.evaluate(0.0),
        }
    }

    #[inline]
    pub fn to_points(&self, percent_base: f32) -> f32 {
        match self {
            LengthPercentage::Points(pts) => *pts,
            LengthPercentage::Percent(pct) => *pct * percent_base,
            LengthPercentage::Relative(rel) => {
                debug_assert!(false, "unresolved relative length: {}", rel);
                0.0
            }
            LengthPercentage::Calc(calc) => calc.evaluate(percent_base),
        }
    }
}

impl From<f32> for LengthPercentage {
    #[inline]
    fn from(pts: f32) -> Self {
        LengthPercentage::Points(pts)
    }
}

impl fmt::Display for LengthPercentage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LengthPercentage::Points(pts) => write!(f, "{}", pts),
            LengthPercentage::Percent(pct) => write!(f, "{}%", pct * 100.0),
            LengthPercentage::Relative(rel) => write!(f, "{}", rel),
            LengthPercentage::Calc(calc) => write!(f, "{}", calc.to_css_string()),
        }
    }
}

/// CSS box shorthand for `padding` / `margin`-like 1-to-4 value lists
/// (`"8px"`, `"18px 24px"`, `"4px 8px 12px"`, `"1px 2px 3px 4px"`).
///
/// The single-value [`LengthPercentage`] type cannot carry the 2/3/4 value
/// forms, and CSS tables lean on them constantly (`padding: 20px 24px` on
/// `th`/`td`). Parsing the shorthand keeps the four resolved sides so the
/// layout converter and the table renderer read the same numbers the browser
/// would compute.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxEdges {
    pub top: LengthPercentage,
    pub right: LengthPercentage,
    pub bottom: LengthPercentage,
    pub left: LengthPercentage,
}

impl Default for BoxEdges {
    fn default() -> Self {
        let zero = || LengthPercentage::Points(0.0);
        Self { top: zero(), right: zero(), bottom: zero(), left: zero() }
    }
}

impl BoxEdges {
    /// Resolves all four sides against `percent_base` (CSS resolves
    /// percentage padding against the containing block's width).
    pub fn resolve(&self, percent_base: f32) -> [f32; 4] {
        let f = |lp: LengthPercentage| match lp {
            LengthPercentage::Points(p) => p,
            LengthPercentage::Percent(p) => p * percent_base,
            LengthPercentage::Relative(rel) => {
                debug_assert!(false, "unresolved relative length: {}", rel);
                0.0
            }
            LengthPercentage::Calc(calc) => calc.evaluate(percent_base),
        };
        [f(self.top.clone()), f(self.right.clone()), f(self.bottom.clone()), f(self.left.clone())]
    }

    pub fn horizontal(&self, percent_base: f32) -> f32 {
        let [_, r, _, l] = self.resolve(percent_base);
        r + l
    }

    pub fn vertical(&self, percent_base: f32) -> f32 {
        let [t, _, b, _] = self.resolve(percent_base);
        t + b
    }

    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.right == self.bottom && self.bottom == self.left
    }
}

impl Serialize for BoxEdges {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        use serde::ser::SerializeSeq;
        if self.is_uniform() {
            return self.top.serialize(serializer);
        }
        let mut seq = serializer.serialize_seq(Some(4))?;
        for side in [self.top.clone(), self.right.clone(), self.bottom.clone(), self.left.clone()] {
            seq.serialize_element(&side)?;
        }
        seq.end()
    }
}

impl<'de> Deserialize<'de> for BoxEdges {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;

        fn one(v: &serde_json::Value) -> Result<LengthPercentage, String> {
            serde_json::from_value(v.clone()).map_err(|e: serde_json::Error| e.to_string())
        }

        let v = serde_json::Value::deserialize(deserializer)?;
        // A CSS shorthand arrives as one string ("18px 24px"), a number, or a
        // list — normalize to the 1-to-4 token list first.
        let tokens: Vec<serde_json::Value> = match &v {
            serde_json::Value::String(s) if split_value_tokens(s).len() > 1 => {
                split_value_tokens(s).iter().map(|t| serde_json::json!(t)).collect()
            }
            serde_json::Value::Array(items) => items.clone(),
            other => vec![other.clone()],
        };
        let parts: Vec<LengthPercentage> = tokens
            .iter()
            .map(one)
            .collect::<Result<Vec<_>, _>>()
            .map_err(D::Error::custom)?;
        if parts.is_empty() {
            return Ok(Self::default());
        }
        // CSS 1-to-4 value rules: 1 → all, 2 → v/h, 3 → t(h/v)b, 4 → trbl.
        let (top, right, bottom, left) = match parts.len() {
            1 => (parts[0].clone(), parts[0].clone(), parts[0].clone(), parts[0].clone()),
            2 => (parts[0].clone(), parts[1].clone(), parts[0].clone(), parts[1].clone()),
            3 => (parts[0].clone(), parts[1].clone(), parts[2].clone(), parts[1].clone()),
            _ => (parts[0].clone(), parts[1].clone(), parts[2].clone(), parts[3].clone()),
        };
        Ok(Self { top, right, bottom, left })
    }
}

/// RGBA color representation (0.0 to 1.0 components).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const TRANSPARENT: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };

    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    #[inline]
    pub fn to_array(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }

    #[inline]
    pub fn from_array(v: [f32; 4]) -> Self {
        Self::new(v[0], v[1], v[2], v[3])
    }

    pub fn to_dynamic(self) -> color::DynamicColor {
        color::DynamicColor::from_alpha_color(color::AlphaColor::<color::Srgb>::new([
            self.r, self.g, self.b, self.a,
        ]))
    }

    pub fn from_dynamic(d: color::DynamicColor) -> Self {
        let s = d.convert(color::ColorSpaceTag::Srgb);
        let c = s.components;
        Self::new(c[0], c[1], c[2], c[3])
    }

    pub fn parse_color4(s: &str) -> Option<Self> {
        let t = s.trim();
        if t.is_empty() || contains_currentcolor(t) || is_invalid_color_syntax(t) {
            return None;
        }
        if t.to_ascii_lowercase().contains("display-p3-linear") {
            if let Some((c, _)) = Self::parse_display_p3_linear(t) {
                return Some(c);
            }
            return None;
        }
        if let Ok(d) = t.parse::<color::DynamicColor>() {
            let mut c = Self::from_dynamic(d);
            c.r = c.r.clamp(0.0, 1.0);
            c.g = c.g.clamp(0.0, 1.0);
            c.b = c.b.clamp(0.0, 1.0);
            c.a = c.a.clamp(0.0, 1.0);
            return Some(c);
        }
        // CSS Color 5 `color-mix()` is not parsed by linebender 0.3; resolve
        // it here via perceptual interpolation in the requested space.
        if t.to_ascii_lowercase().starts_with("color-mix(") {
            return Self::parse_color_mix(t);
        }
        if let Some((c, _)) = Self::parse_display_p3_linear(t) {
            return Some(c);
        }
        None
    }

    /// Parses CSS Color 4 `color(display-p3-linear r g b [/ a])`, returning
    /// both the sRGB-converted `Color` (for rendering/inheritance) and the
    /// canonical CSSOM string `color(display-p3-linear <r> <g> <b> [/ <a>])`.
    pub fn parse_display_p3_linear(s: &str) -> Option<(Self, String)> {
        let t = s.trim();
        let lower = t.to_ascii_lowercase();
        let inner = lower.strip_prefix("color(")?.strip_suffix(')')?;
        let (color_part, alpha_part) = match inner.split_once('/') {
            Some((left, right)) => (left.trim(), Some(right.trim())),
            None => (inner.trim(), None),
        };
        let tokens: Vec<&str> = color_part.split_whitespace().collect();
        if tokens.len() != 4 || tokens[0] != "display-p3-linear" {
            return None;
        }
        let parse_channel = |tok: &str| -> Option<(f32, String)> {
            if tok == "none" {
                return Some((0.0, "none".to_string()));
            }
            let val = if let Some(pct) = tok.strip_suffix('%') {
                pct.trim().parse::<f32>().ok()? / 100.0
            } else {
                tok.parse::<f32>().ok()?
            };
            if !val.is_finite() {
                return None;
            }
            Some((val, fmt_color_component(val)))
        };
        let (r_lin, r_str) = parse_channel(tokens[1])?;
        let (g_lin, g_str) = parse_channel(tokens[2])?;
        let (b_lin, b_str) = parse_channel(tokens[3])?;

        let (a_val, alpha_suffix) = match alpha_part {
            None => (1.0, String::new()),
            Some("") => return None,
            Some(atok) => {
                if atok.contains(char::is_whitespace) {
                    return None;
                }
                if atok == "none" {
                    (0.0, " / none".to_string())
                } else {
                    let raw_a = if let Some(pct) = atok.strip_suffix('%') {
                        pct.trim().parse::<f32>().ok()? / 100.0
                    } else {
                        atok.parse::<f32>().ok()?
                    };
                    if !raw_a.is_finite() {
                        return None;
                    }
                    let clamped_a = raw_a.clamp(0.0, 1.0);
                    if (clamped_a - 1.0).abs() < 1e-6 {
                        (1.0, String::new())
                    } else {
                        (clamped_a, format!(" / {}", fmt_color_component(clamped_a)))
                    }
                }
            }
        };

        let lin_to_gamma = |c: f32| -> f32 {
            let sign = if c < 0.0 { -1.0 } else { 1.0 };
            let abs = c.abs();
            let encoded = if abs <= 0.0031308 {
                12.92 * abs
            } else {
                1.055 * abs.powf(1.0 / 2.4) - 0.055
            };
            sign * encoded
        };
        let d = color::DynamicColor::from_alpha_color(color::AlphaColor::<color::DisplayP3>::new([
            lin_to_gamma(r_lin),
            lin_to_gamma(g_lin),
            lin_to_gamma(b_lin),
            a_val,
        ]));
        let mut c = Self::from_dynamic(d);
        c.r = c.r.clamp(0.0, 1.0);
        c.g = c.g.clamp(0.0, 1.0);
        c.b = c.b.clamp(0.0, 1.0);
        c.a = c.a.clamp(0.0, 1.0);
        let canonical = format!("color(display-p3-linear {r_str} {g_str} {b_str}{alpha_suffix})");
        Some((c, canonical))
    }

    fn parse_color_mix(s: &str) -> Option<Self> {
        // `color-mix(in <space>, C1 [p1], C2 [p2])`
        let inner = s.trim();
        let inner = inner
            .strip_prefix("color-mix(")
            .or_else(|| inner.strip_prefix("COLOR-MIX("))
            .or_else(|| {
                let l = inner.to_ascii_lowercase();
                l.strip_prefix("color-mix(").map(|_| &inner["color-mix(".len()..])
            })?;
        let inner = inner.trim_end().strip_suffix(')')?;
        let parts = split_top_level_commas(inner);
        if parts.len() != 3 {
            return None;
        }
        let space_part = parts[0].trim().to_ascii_lowercase();
        // `in <space> [<hue-interpolation-method> hue]`: a bare method word
        // (`in hsl shorter`) or unknown words are invalid.
        {
            let mut words = space_part.split_whitespace();
            let first = words.next();
            let rest: Vec<&str> = words.collect();
            let space_ok = matches!(
                first,
                Some("in")
            ) && matches!(
                rest.first().copied(),
                Some(
                    "srgb" | "srgb-linear" | "display-p3" | "a98-rgb" | "prophoto-rgb"
                    | "rec2020" | "lab" | "lch" | "oklab" | "oklch" | "hsl" | "hwb"
                )
            );
            let method_ok = match rest.len() {
                1 => true,
                3 => matches!(rest[1], "shorter" | "longer" | "increasing" | "decreasing")
                    && rest[2] == "hue",
                _ => false,
            };
            if !space_ok || !method_ok {
                return None;
            }
        }
        let space_tag = if space_part.contains("oklch") {
            color::ColorSpaceTag::Oklch
        } else if space_part.contains("oklab") {
            color::ColorSpaceTag::Oklab
        } else if space_part.contains("display-p3") || space_part.contains("display_p3") {
            color::ColorSpaceTag::DisplayP3
        } else if space_part.contains("hsl") {
            color::ColorSpaceTag::Hsl
        } else if space_part.contains("srgb") {
            color::ColorSpaceTag::Srgb
        } else if space_part.contains("lab") {
            color::ColorSpaceTag::Lab
        } else {
            color::ColorSpaceTag::Oklch
        };
        let (c1_str, w1) = split_color_weight(parts[1].trim());
        let (c2_str, w2) = split_color_weight(parts[2].trim());
        // Percentages must lie in [0%, 100%] (CSS Color 5); a sum of 0% is
        // invalid. Compare before any normalization.
        for w in [w1, w2].into_iter().flatten() {
            if !(0.0..=1.0).contains(&w) {
                return None;
            }
        }
        // Recursive parse without color-mix to avoid infinite loops.
        let c1 = c1_str.parse::<color::DynamicColor>().ok().map(Self::from_dynamic)?;
        let c2 = c2_str.parse::<color::DynamicColor>().ok().map(Self::from_dynamic)?;
        let (w1, w2, alpha_multiplier) = match (w1, w2) {
            (Some(a), Some(b)) => {
                let sum = a + b;
                if sum <= 0.0 {
                    return None;
                }
                // `p1 + p2 < 100%` scales the result alpha by the sum.
                (a / sum, b / sum, sum.min(1.0))
            }
            (Some(a), None) => (a, 1.0 - a, 1.0),
            (None, Some(b)) => (1.0 - b, b, 1.0),
            (None, None) => (0.5, 0.5, 1.0),
        };
        let t = (w2 / (w1 + w2).max(1e-6)).clamp(0.0, 1.0);
        let d1 = c1.to_dynamic().convert(space_tag);
        let d2 = c2.to_dynamic().convert(space_tag);
        let interp = d1.interpolate(d2, space_tag, color::HueDirection::Shorter);
        let evaled = interp.eval(t);
        let mut out = Self::from_dynamic(color::DynamicColor {
            cs: space_tag,
            flags: evaled.flags,
            components: evaled.components,
        });
        out.a *= alpha_multiplier;
        out.r = out.r.clamp(0.0, 1.0);
        out.g = out.g.clamp(0.0, 1.0);
        out.b = out.b.clamp(0.0, 1.0);
        out.a = out.a.clamp(0.0, 1.0);
        Some(out)
    }

    pub fn from_hex(hex: &str) -> Option<Self> {
        let hex = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
            }
            4 => {
                let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
                let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
                let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
                let a = u8::from_str_radix(&hex[3..4].repeat(2), 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Self::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0))
            }
            _ => None,
        }
    }

    pub fn from_rgb_str(s: &str) -> Option<Self> {
        let s = s.trim();
        if s.starts_with("rgb(") && s.ends_with(')') {
            let inner = &s[4..s.len() - 1];
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() == 3 {
                let r = parts[0].parse::<f32>().ok()? / 255.0;
                let g = parts[1].parse::<f32>().ok()? / 255.0;
                let b = parts[2].parse::<f32>().ok()? / 255.0;
                return Some(Self::new(r, g, b, 1.0));
            }
        } else if s.starts_with("rgba(") && s.ends_with(')') {
            let inner = &s[5..s.len() - 1];
            let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<f32>().ok()? / 255.0;
                let g = parts[1].parse::<f32>().ok()? / 255.0;
                let b = parts[2].parse::<f32>().ok()? / 255.0;
                let a = parts[3].parse::<f32>().ok()?;
                return Some(Self::new(r, g, b, a));
            }
        }
        None
    }
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(c) = Self::parse_color4(trimmed) {
            return Some(c);
        }
        if trimmed.starts_with('#') {
            if let Some(c) = Self::from_hex(trimmed) {
                return Some(c);
            }
        }
        if let Some(c) = Self::from_rgb_str(trimmed) {
            return Some(c);
        }
        match trimmed.to_lowercase().as_str() {
            "white" => Some(Self::WHITE),
            "black" => Some(Self::BLACK),
            "transparent" => Some(Self::TRANSPARENT),
            "red" => Some(Self::new(1.0, 0.0, 0.0, 1.0)),
            "green" => Some(Self::new(0.0, 0.5, 0.0, 1.0)),
            "blue" => Some(Self::new(0.0, 0.0, 1.0, 1.0)),
            "yellow" => Some(Self::new(1.0, 1.0, 0.0, 1.0)),
            "cyan" => Some(Self::new(0.0, 1.0, 1.0, 1.0)),
            "magenta" => Some(Self::new(1.0, 0.0, 1.0, 1.0)),
            "gray" | "grey" => Some(Self::new(0.5, 0.5, 0.5, 1.0)),
            "orange" => Some(Self::new(1.0, 0.647, 0.0, 1.0)),
            "purple" => Some(Self::new(0.5, 0.0, 0.5, 1.0)),
            "gold" => Some(Self::new(1.0, 0.843, 0.0, 1.0)),
            "pink" => Some(Self::new(1.0, 0.753, 0.796, 1.0)),
            // CSS Color 4 system colors (resolved to standard light-mode defaults).
            "activetext" | "linktext" => Some(Self::new(0.0, 0.0, 0.933, 1.0)),
            "visitedtext" => Some(Self::new(0.333, 0.102, 0.545, 1.0)),
            "buttonborder" | "graytext" => Some(Self::new(0.463, 0.463, 0.463, 1.0)),
            "buttonface" => Some(Self::new(0.937, 0.937, 0.937, 1.0)),
            "buttontext" | "canvastext" | "fieldtext" | "marktext" => Some(Self::BLACK),
            "canvas" | "field" => Some(Self::WHITE),
            "highlight" | "selecteditem" | "accentcolor" => {
                Some(Self::new(0.0, 0.471, 0.843, 1.0))
            }
            "highlighttext" | "selecteditemtext" | "accentcolortext" => Some(Self::WHITE),
            "mark" => Some(Self::new(1.0, 1.0, 0.0, 1.0)),
            _ => None,
        }
    }
}

fn fmt_color_component(v: f32) -> String {
    let v = if !v.is_finite() || v.abs() < 1e-6 {
        0.0
    } else {
        (v * 10000.0).round() / 10000.0
    };
    if (v - v.round()).abs() < 1e-5 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

impl Serialize for Color {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        if (self.a - 1.0).abs() < f32::EPSILON {
            let r = (self.r * 255.0).round() as u8;
            let g = (self.g * 255.0).round() as u8;
            let b = (self.b * 255.0).round() as u8;
            serializer.serialize_str(&format!("#{:02x}{:02x}{:02x}", r, g, b))
        } else {
            serializer.serialize_str(&format!(
                "rgba({}, {}, {}, {:.2})",
                (self.r * 255.0).round() as u8,
                (self.g * 255.0).round() as u8,
                (self.b * 255.0).round() as u8,
                self.a
            ))
        }
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let s = String::deserialize(deserializer)?;
        let trimmed = s.trim();
        if trimmed.starts_with("${") || (trimmed.starts_with('$') && trimmed.len() > 1) {
            return Ok(Color::TRANSPARENT);
        }
        Color::parse(trimmed).ok_or_else(|| D::Error::custom(format!("Unrecognized color format: '{}'", s)))
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "rgba({}, {}, {}, {:.2})",
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8,
            self.a
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_supported_length_form() {
        let cases = [
            ("12", LengthPercentage::Points(12.0)),
            ("12px", LengthPercentage::Points(12.0)),
            ("-2.5px", LengthPercentage::Points(-2.5)),
            ("50%", LengthPercentage::Percent(0.5)),
            (
                "1.5em",
                LengthPercentage::Relative(RelativeLength::new(1.5, RelativeUnit::Em)),
            ),
            (
                "2rem",
                LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem)),
            ),
            (
                "10vh",
                LengthPercentage::Relative(RelativeLength::new(10.0, RelativeUnit::Vh)),
            ),
            (
                "20vw",
                LengthPercentage::Relative(RelativeLength::new(20.0, RelativeUnit::Vw)),
            ),
            (
                "30vmin",
                LengthPercentage::Relative(RelativeLength::new(30.0, RelativeUnit::Vmin)),
            ),
            (
                "40vmax",
                LengthPercentage::Relative(RelativeLength::new(40.0, RelativeUnit::Vmax)),
            ),
            (
                "1REM",
                LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Rem)),
            ),
            ("1in", LengthPercentage::Points(96.0)),
            ("1cm", LengthPercentage::Points(96.0 / 2.54)),
            ("1mm", LengthPercentage::Points(96.0 / 25.4)),
            ("1q", LengthPercentage::Points(96.0 / 101.6)),
            ("1pt", LengthPercentage::Points(96.0 / 72.0)),
            ("1pc", LengthPercentage::Points(16.0)),
            ("2.5in", LengthPercentage::Points(240.0)),
            (
                "10ch",
                LengthPercentage::Relative(RelativeLength::new(10.0, RelativeUnit::Ch)),
            ),
            (
                "10ex",
                LengthPercentage::Relative(RelativeLength::new(10.0, RelativeUnit::Ex)),
            ),
            (
                "2lh",
                LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Lh)),
            ),
            (
                "3rlh",
                LengthPercentage::Relative(RelativeLength::new(3.0, RelativeUnit::Rlh)),
            ),
        ];
        for (token, expected) in cases {
            assert_eq!(parse_length_token(token).unwrap(), expected, "{token}");
        }
    }

    #[test]
    fn serializes_relative_units_and_percentages() {
        let relative = LengthPercentage::Relative(RelativeLength::new(1.5, RelativeUnit::Em));
        let json = serde_json::to_string(&relative).unwrap();
        assert_eq!(json, "\"1.5em\"");
        assert_eq!(
            serde_json::from_str::<LengthPercentage>(&json).unwrap(),
            relative
        );

        let percent = LengthPercentage::Percent(0.5);
        let json = serde_json::to_string(&percent).unwrap();
        assert_eq!(json, "\"50%\"");
        assert_eq!(
            serde_json::from_str::<LengthPercentage>(&json).unwrap(),
            percent
        );

        let auto = LengthPercentageAuto::Auto;
        let json = serde_json::to_string(&auto).unwrap();
        assert_eq!(json, "\"auto\"");
        assert_eq!(
            serde_json::from_str::<LengthPercentageAuto>(&json).unwrap(),
            auto
        );
    }

    #[test]
    fn mixed_calc_serializes_and_round_trips() {
        let calc = LengthPercentage::Calc(MixedLengthCalc::new(1.0, -48.0));
        let json = serde_json::to_string(&calc).unwrap();
        assert_eq!(json, "\"calc(100% - 48px)\"");
        assert_eq!(serde_json::from_str::<LengthPercentage>(&json).unwrap(), calc);
        assert_eq!(parse_length_token("calc(100% - 48px)").unwrap(), calc);
        assert_eq!(calc.to_points(1000.0), 952.0);
        assert_eq!(calc.to_px(), -48.0);

        let clamped = LengthPercentageAuto::Calc(MixedLengthCalc::clamped(
            0.5,
            -20.0,
            Some(200.0),
            Some(400.0),
        ));
        let json = serde_json::to_string(&clamped).unwrap();
        assert_eq!(json, "\"clamp(200px, calc(50% - 20px), 400px)\"");
        assert_eq!(serde_json::from_str::<LengthPercentageAuto>(&json).unwrap(), clamped);

        // BoxEdges shorthand keeps the parenthesized calc as one token.
        let edges: BoxEdges = serde_json::from_str("\"calc(10% + 8px) 4px\"").unwrap();
        assert_eq!(edges.top, edges.bottom);
        assert_eq!(edges.top.to_points(1000.0), 108.0);
        assert_eq!(edges.right, LengthPercentage::Points(4.0));
    }

    #[test]
    fn rejects_bogus_units_only() {
        for token in ["12foo", "1zz", "3bogus"] {
            assert!(
                parse_length_token(token).is_err(),
                "{token} should be rejected"
            );
        }
        // Values-4 units that used to be rejected now parse.
        for token in ["1ch", "1ex", "1pt", "1pc", "1cm", "1mm", "1in", "1q", "1lh", "1rlh"] {
            assert!(parse_length_token(token).is_ok(), "{token} should parse");
        }
    }

    #[test]
    fn nested_mixed_calc_expr_evaluates_and_round_trips() {
        let nested =
            parse_length_token("min(50% + 10px, calc(100% - 40px))").unwrap();
        match &nested {
            LengthPercentage::Calc(c) => {
                assert!(c.is_general(), "nested min must use the general tree: {c:?}");
                assert_eq!(c.evaluate(1000.0), 510.0);
                assert_eq!(c.evaluate(100.0), 60.0);
                let json = serde_json::to_string(&nested).unwrap();
                assert_eq!(serde_json::from_str::<LengthPercentage>(&json).unwrap(), nested);
            }
            other => panic!("expected Calc, got {other:?}"),
        }
        let m = parse_length_token("max(20%, 100px)").unwrap();
        assert_eq!(m.to_points(1000.0), 200.0);
        assert_eq!(m.to_points(300.0), 100.0);

        // Direct tree construction/evaluation.
        let expr = CalcExpr::Min(vec![
            CalcExpr::Add(Box::new(CalcExpr::Pct(0.5)), Box::new(CalcExpr::Px(10.0))),
            CalcExpr::Sub(Box::new(CalcExpr::Pct(1.0)), Box::new(CalcExpr::Px(40.0))),
        ]);
        assert_eq!(expr.evaluate(1000.0), 510.0);
        assert!(expr.contains_percent());
        assert!(expr.is_finite());
        let clamped = CalcExpr::Clamp(
            Box::new(CalcExpr::Px(200.0)),
            Box::new(CalcExpr::Pct(0.5)),
            Box::new(CalcExpr::Px(400.0)),
        );
        assert_eq!(clamped.evaluate(1000.0), 400.0);
        assert_eq!(clamped.evaluate(300.0), 200.0);
        let abs = CalcExpr::Abs(Box::new(CalcExpr::Sub(
            Box::new(CalcExpr::Px(10.0)),
            Box::new(CalcExpr::Pct(1.0)),
        )));
        assert_eq!(abs.evaluate(100.0), 90.0);
    }

    #[test]
    fn box_edges_accept_relative_units() {
        let edges: BoxEdges = serde_json::from_str("\"1em 2rem 3vh 4vw\"").unwrap();
        assert_eq!(
            edges,
            BoxEdges {
                top: LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Em)),
                right: LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem)),
                bottom: LengthPercentage::Relative(RelativeLength::new(3.0, RelativeUnit::Vh)),
                left: LengthPercentage::Relative(RelativeLength::new(4.0, RelativeUnit::Vw)),
            }
        );
    }

    #[test]
    fn length_types_stay_send_sync_clone_partial_eq() {
        fn assert_traits<T: Clone + PartialEq + Send + Sync>() {}
        assert_traits::<LengthPercentage>();
        assert_traits::<LengthPercentageAuto>();
        assert_traits::<MixedLengthCalc>();
        assert_traits::<CalcExpr>();
        assert_traits::<crate::style::Style>();
    }

    #[test]
    fn parses_css_color_4_syntax() {
        // Space-separated modern syntax.
        let c = Color::parse("rgb(255 0 0 / 0.5)").unwrap();
        assert!((c.r - 1.0).abs() < 0.01 && (c.a - 0.5).abs() < 0.01);
        // Oklab / Oklch.
        assert!(Color::parse("oklab(0.6 0.1 0.05)").is_some());
        assert!(Color::parse("oklch(0.7 0.15 250)").is_some());
        // Display P3 (out-of-gamut channels clamped per-channel to sRGB).
        let p3 = Color::parse("color(display-p3 0.2 0.6 1)").unwrap();
        assert!(p3.g > 0.3 && p3.b > 0.5);
        // Full named palette incl. rebeccapurple.
        assert!(Color::parse("rebeccapurple").is_some());
        // color-mix resolves to a midpoint.
        let mixed = Color::parse("color-mix(in oklch, red 50%, blue)").unwrap();
        assert!(mixed.r > 0.2 && mixed.b > 0.2, "mixed={mixed:?}");
    }

    #[test]
    fn phase2_color_mix_alpha_and_strictness() {
        // p1 + p2 < 100% scales the result alpha by the sum (CSS Color 5).
        let mixed = Color::parse("color-mix(in srgb, red 20%, blue 30%)").unwrap();
        assert!((mixed.a - 0.5).abs() < 0.02, "alpha={}", mixed.a);
        let full = Color::parse("color-mix(in srgb, red 50%, blue 50%)").unwrap();
        assert!((full.a - 1.0).abs() < 0.02, "alpha={}", full.a);
        // Out-of-range percentages and malformed interpolation methods.
        assert_eq!(Color::parse("color-mix(in hsl, red -10%, blue)"), None);
        assert_eq!(Color::parse("color-mix(in hsl, red 150%, blue)"), None);
        assert_eq!(Color::parse("color-mix(in hsl hue, red, blue)"), None);
        assert_eq!(Color::parse("color-mix(in hsl shorter, red, blue)"), None);
        assert!(Color::parse("color-mix(in hsl longer hue, red, blue)").is_some());
        // Draft alpha() and bare unitless hex are not standard colors.
        assert_eq!(Color::parse("alpha(from red / 0.5)"), None);
        assert_eq!(Color::parse("123"), None);
        assert!(Color::parse("#123").is_some());
        // Mixed comma rgb() channel types are invalid.
        assert_eq!(Color::parse("rgb(10%, 20, 30%)"), None);
        assert!(Color::parse("rgb(10%, 20%, 30%)").is_some());
        // currentcolor never parses to a context-free color.
        assert_eq!(Color::parse("currentcolor"), None);
        assert_eq!(Color::parse("color-mix(in srgb, currentcolor, white)"), None);
    }
}
