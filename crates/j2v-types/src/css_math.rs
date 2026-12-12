//! Load-time CSS custom property (`var(--*)`) and math function
//! (`calc()`/`min()`/`max()`/`clamp()`) resolution. Pure Rust, no panics:
//! unresolvable expressions are left intact for later passes.

use std::collections::BTreeMap;

use crate::computed::StyleContext;

const MAX_VAR_DEPTH: usize = 16;

/// Returns true when a CSS value needs deferred resolution in `computed.rs`
/// because it uses `var(--...)` or a CSS math function (`calc`, `min`, `max`, `clamp`).
/// Ignores reactive `={{ ... }}` and template `${...}` placeholders.
pub fn contains_deferred_css_fn(value: &str) -> bool {
    if value.contains("={{") || value.contains("${") {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    lower.contains("var(--")
        || lower.contains("calc(")
        || lower.contains("min(")
        || lower.contains("max(")
        || lower.contains("clamp(")
}

/// Substitutes `var(--name[, fallback])` references against `vars`.
/// Returns `None` for a guaranteed-invalid reference (missing/cyclic name
/// without a usable fallback) or unbalanced parentheses; callers then skip
/// applying the declaration.
pub fn resolve_css_vars(input: &str, vars: &BTreeMap<String, String>) -> Option<String> {
    if !input.to_ascii_lowercase().contains("var(") {
        return Some(input.to_string());
    }
    let mut visiting = Vec::new();
    resolve_vars_inner(input, vars, &mut visiting, 0)
}

fn resolve_vars_inner(
    input: &str,
    vars: &BTreeMap<String, String>,
    visiting: &mut Vec<String>,
    depth: usize,
) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        let ch_len = input[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        if let Some(q) = quote {
            out.push_str(&input[i..i + ch_len]);
            if b == q {
                quote = None;
            }
            i += ch_len;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            out.push_str(&input[i..i + ch_len]);
            i += ch_len;
            continue;
        }
        if matches_var_at(bytes, i) {
            // Find matching ')' with balanced depth, respecting quotes.
            let open = i + 3; // index of '('
            let mut d = 0i32;
            let mut q: Option<u8> = None;
            let mut close: Option<usize> = None;
            let mut j = open;
            while j < bytes.len() {
                let c = bytes[j];
                if let Some(qc) = q {
                    if c == qc {
                        q = None;
                    }
                } else if c == b'\'' || c == b'"' {
                    q = Some(c);
                } else if c == b'(' {
                    d += 1;
                } else if c == b')' {
                    d -= 1;
                    if d == 0 {
                        close = Some(j);
                        break;
                    }
                }
                j += 1;
            }
            let close = close?;
            let interior = &input[open + 1..close];
            let (name_raw, fallback) = split_first_top_level_comma(interior);
            let name = name_raw.trim().to_string();
            let fallback = fallback.map(|s| s.trim().to_string());

            let try_fallback = |visiting: &mut Vec<String>| -> Option<String> {
                match &fallback {
                    Some(fb) => resolve_vars_inner(fb, vars, visiting, depth + 1),
                    None => None,
                }
            };

            if !name.starts_with("--") || visiting.iter().any(|v| v == &name) || depth >= MAX_VAR_DEPTH {
                out.push_str(&try_fallback(visiting)?);
                i = close + 1;
                continue;
            }
            match vars.get(&name) {
                Some(raw_val) => {
                    visiting.push(name.clone());
                    let resolved = resolve_vars_inner(raw_val, vars, visiting, depth + 1);
                    visiting.pop();
                    match resolved {
                        Some(r) => out.push_str(&r),
                        None => out.push_str(&try_fallback(visiting)?),
                    }
                }
                None => out.push_str(&try_fallback(visiting)?),
            }
            i = close + 1;
            continue;
        }
        out.push_str(&input[i..i + ch_len]);
        i += ch_len;
    }
    Some(out)
}

fn matches_var_at(bytes: &[u8], i: usize) -> bool {
    if i + 4 > bytes.len() || !bytes[i..i + 4].eq_ignore_ascii_case(b"var(") {
        return false;
    }
    // Preceding identifier char means this is some other function name.
    if i > 0 {
        let p = bytes[i - 1];
        if p.is_ascii_alphanumeric() || p == b'-' || p == b'_' {
            return false;
        }
    }
    true
}

fn split_first_top_level_comma(s: &str) -> (&str, Option<&str>) {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut quote: Option<u8> = None;
    for (idx, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
            continue;
        }
        match b {
            b'\'' | b'"' => quote = Some(b),
            b'(' => depth += 1,
            b')' => {
                if depth > 0 {
                    depth -= 1;
                }
            }
            b',' if depth == 0 => return (&s[..idx], Some(&s[idx + 1..])),
            _ => {}
        }
    }
    (s, None)
}

// ---------------------------------------------------------------------------
// Math evaluation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
enum MathVal {
    Number(f32),
    Px(f32),
    Percent(f32), // raw percentage 0..100 (e.g. 50% -> 50.0)
    Deg(f32),
}

impl MathVal {
    fn scalar(self) -> f32 {
        match self {
            MathVal::Number(v) | MathVal::Px(v) | MathVal::Percent(v) | MathVal::Deg(v) => v,
        }
    }
    fn with_scalar(self, v: f32) -> Self {
        match self {
            MathVal::Number(_) => MathVal::Number(v),
            MathVal::Px(_) => MathVal::Px(v),
            MathVal::Percent(_) => MathVal::Percent(v),
            MathVal::Deg(_) => MathVal::Deg(v),
        }
    }
    fn negate(self) -> Self {
        self.with_scalar(-self.scalar())
    }
    fn format(self) -> String {
        let num = format_number(self.scalar());
        match self {
            MathVal::Number(_) => num,
            MathVal::Px(_) => format!("{num}px"),
            MathVal::Percent(_) => format!("{num}%"),
            MathVal::Deg(_) => format!("{num}deg"),
        }
    }
}

fn format_number(value: f32) -> String {
    let value = if value.is_finite() { value } else { 0.0 };
    let rounded = (value * 1000.0).round() / 1000.0;
    if rounded.fract().abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let text = format!("{rounded:.3}");
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn add_vals(a: MathVal, b: MathVal, subtract: bool) -> Result<MathVal, ()> {
    let bscalar = if subtract { -b.scalar() } else { b.scalar() };
    // Same variant.
    if std::mem::discriminant(&a) == std::mem::discriminant(&b) {
        return Ok(a.with_scalar(a.scalar() + bscalar));
    }
    // Px + Number(0.0) tolerance per spec.
    match (a, b) {
        (MathVal::Px(_), MathVal::Number(0.0)) => Ok(MathVal::Px(a.scalar())),
        (MathVal::Number(0.0), MathVal::Px(_)) => Ok(MathVal::Px(bscalar)),
        _ => Err(()),
    }
}

fn mul_vals(a: MathVal, b: MathVal) -> Result<MathVal, ()> {
    match (a, b) {
        (MathVal::Number(n), other) => Ok(other.with_scalar(other.scalar() * n)),
        (other, MathVal::Number(n)) => Ok(other.with_scalar(other.scalar() * n)),
        _ => Err(()),
    }
}

fn div_vals(a: MathVal, b: MathVal) -> Result<MathVal, ()> {
    match b {
        MathVal::Number(d) if d.abs() > 1e-9 => Ok(a.with_scalar(a.scalar() / d)),
        _ => Err(()),
    }
}

struct MathParser<'a> {
    chars: Vec<char>,
    pos: usize,
    ctx: &'a StyleContext,
    em_base: f32,
}

impl<'a> MathParser<'a> {
    fn new(input: &str, ctx: &'a StyleContext, em_base: f32) -> Self {
        Self { chars: input.chars().collect(), pos: 0, ctx, em_base }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c.is_whitespace()) {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Result<MathVal, ()> {
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some('+') => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    lhs = add_vals(lhs, rhs, false)?;
                }
                Some('-') => {
                    self.pos += 1;
                    let rhs = self.parse_term()?;
                    lhs = add_vals(lhs, rhs, true)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<MathVal, ()> {
        let mut lhs = self.parse_factor()?;
        loop {
            self.skip_ws();
            match self.peek() {
                Some('*') => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    lhs = mul_vals(lhs, rhs)?;
                }
                Some('/') => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    lhs = div_vals(lhs, rhs)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_factor(&mut self) -> Result<MathVal, ()> {
        self.skip_ws();
        match self.peek() {
            Some('+') => {
                self.pos += 1;
                self.parse_primary()
            }
            Some('-') => {
                self.pos += 1;
                Ok(self.parse_primary()?.negate())
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<MathVal, ()> {
        self.skip_ws();
        match self.peek() {
            Some('(') => {
                self.pos += 1;
                let v = self.parse_expr()?;
                self.skip_ws();
                if self.peek() != Some(')') {
                    return Err(());
                }
                self.pos += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_alphabetic() => self.parse_function(),
            Some(c) if c.is_ascii_digit() || c == '.' => self.parse_number_or_dim(),
            _ => Err(()),
        }
    }

    fn parse_function(&mut self) -> Result<MathVal, ()> {
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.pos += 1;
        }
        let name: String = self.chars[start..self.pos].iter().collect::<String>().to_ascii_lowercase();
        self.skip_ws();
        if self.peek() != Some('(') {
            return Err(());
        }
        self.pos += 1; // consume '('
        if name == "calc" {
            let v = self.parse_expr()?;
            self.skip_ws();
            if self.peek() != Some(')') {
                return Err(());
            }
            self.pos += 1;
            return Ok(v);
        }
        if name == "min" || name == "max" || name == "clamp" {
            let mut args: Vec<MathVal> = Vec::new();
            loop {
                args.push(self.parse_expr()?);
                self.skip_ws();
                match self.peek() {
                    Some(',') => {
                        self.pos += 1;
                    }
                    Some(')') => {
                        self.pos += 1;
                        break;
                    }
                    _ => return Err(()),
                }
            }
            if args.is_empty() {
                return Err(());
            }
            let first_variant = std::mem::discriminant(&args[0]);
            if args.iter().any(|a| std::mem::discriminant(a) != first_variant) {
                return Err(());
            }
            let result = match name.as_str() {
                "min" => args.iter().map(|a| a.scalar()).fold(f32::INFINITY, f32::min),
                "max" => args.iter().map(|a| a.scalar()).fold(f32::NEG_INFINITY, f32::max),
                _ => {
                    if args.len() != 3 {
                        return Err(());
                    }
                    // clamp(MIN, VAL, MAX) = max(MIN, min(VAL, MAX))
                    args[1].scalar().min(args[2].scalar()).max(args[0].scalar())
                }
            };
            if !result.is_finite() {
                return Err(());
            }
            return Ok(args[0].with_scalar(result));
        }
        Err(())
    }

    fn parse_number_or_dim(&mut self) -> Result<MathVal, ()> {
        let start = self.pos;
        let mut seen_digit = false;
        let mut seen_dot = false;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                seen_digit = true;
                self.pos += 1;
            } else if c == '.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if !seen_digit {
            return Err(());
        }
        let num_str: String = self.chars[start..self.pos].iter().collect();
        let value: f32 = num_str.parse().map_err(|_| ())?;
        // Unit: letters or %.
        let unit_start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic() || c == '%') {
            self.pos += 1;
        }
        let unit: String = self.chars[unit_start..self.pos].iter().collect::<String>().to_ascii_lowercase();
        let out = match unit.as_str() {
            "" => MathVal::Number(value),
            "px" => MathVal::Px(value),
            "em" => MathVal::Px(value * self.em_base),
            "rem" => MathVal::Px(value * self.ctx.root_font_size),
            "vw" => MathVal::Px(self.ctx.viewport_width * value / 100.0),
            "vh" => MathVal::Px(self.ctx.viewport_height * value / 100.0),
            "vmin" => MathVal::Px(self.ctx.viewport_width.min(self.ctx.viewport_height) * value / 100.0),
            "vmax" => MathVal::Px(self.ctx.viewport_width.max(self.ctx.viewport_height) * value / 100.0),
            "%" => MathVal::Percent(value),
            "deg" => MathVal::Deg(value),
            "rad" => MathVal::Deg(value.to_degrees()),
            "turn" => MathVal::Deg(value * 360.0),
            "grad" => MathVal::Deg(value * 0.9),
            _ => return Err(()),
        };
        if !out.scalar().is_finite() {
            return Err(());
        }
        Ok(out)
    }
}

const MATH_FNS: [&str; 4] = ["calc(", "min(", "max(", "clamp("];

fn math_fn_at(bytes: &[u8], i: usize) -> Option<usize> {
    // Returns length of matched fn name incl '('.
    // Guard: preceding char must NOT be ASCII alphanumeric, '-', or '_'
    // so `vmin(`/`vmax(`/`minmax(` are never mistaken for min(/max(.
    if i > 0 {
        let p = bytes[i - 1];
        if p.is_ascii_alphanumeric() || p == b'-' || p == b'_' {
            return None;
        }
    }
    for name in MATH_FNS {
        if i + name.len() <= bytes.len() && bytes[i..i + name.len()].eq_ignore_ascii_case(name.as_bytes()) {
            return Some(name.len());
        }
    }
    None
}

/// Evaluates `calc()`/`min()`/`max()`/`clamp()` substrings in `input`.
/// Unresolvable expressions (mixed incompatible units, division by zero,
/// unknown units) are left verbatim rather than corrupted.
pub fn eval_css_math_in_str(input: &str, ctx: &StyleContext, em_base: f32) -> String {
    let lower = input.to_ascii_lowercase();
    if !MATH_FNS.iter().any(|f| lower.contains(f)) {
        return input.to_string();
    }
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    while i < bytes.len() {
        let b = bytes[i];
        let ch_len = input[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        if let Some(q) = quote {
            out.push_str(&input[i..i + ch_len]);
            if b == q {
                quote = None;
            }
            i += ch_len;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            out.push_str(&input[i..i + ch_len]);
            i += ch_len;
            continue;
        }
        if let Some(fn_len) = math_fn_at(bytes, i) {
            let open = i + fn_len - 1; // '(' index
            // Find matching close.
            let mut d = 0i32;
            let mut q: Option<u8> = None;
            let mut close: Option<usize> = None;
            let mut j = open;
            while j < bytes.len() {
                let c = bytes[j];
                if let Some(qc) = q {
                    if c == qc {
                        q = None;
                    }
                } else if c == b'\'' || c == b'"' {
                    q = Some(c);
                } else if c == b'(' {
                    d += 1;
                } else if c == b')' {
                    d -= 1;
                    if d == 0 {
                        close = Some(j);
                        break;
                    }
                }
                j += 1;
            }
            if let Some(close) = close {
                let whole = &input[i..=close];
                let mut parser = MathParser::new(whole, ctx, em_base);
                match parser.parse_expr() {
                    Ok(val) => {
                        parser.skip_ws();
                        if parser.pos >= parser.chars.len() {
                            out.push_str(&val.format());
                        } else {
                            out.push_str(whole);
                        }
                    }
                    Err(()) => out.push_str(whole),
                }
                i = close + 1;
                continue;
            }
            // Unbalanced: copy rest verbatim.
            out.push_str(&input[i..]);
            break;
        }
        out.push_str(&input[i..i + ch_len]);
        i += ch_len;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn ctx(w: f32, h: f32, root: f32) -> StyleContext {
        StyleContext::new(w, h, root)
    }

    #[test]
    fn calc_basic_arithmetic_and_precedence() {
        let c = ctx(1920.0, 1080.0, 16.0);
        assert_eq!(eval_css_math_in_str("calc(10px + 5px * 2)", &c, 16.0), "20px");
        assert_eq!(eval_css_math_in_str("calc((10px + 5px) * 2)", &c, 16.0), "30px");
    }

    #[test]
    fn calc_mixed_relative_units() {
        let c = ctx(1920.0, 1080.0, 16.0);
        // 50vw=960, 2rem=32, 1em (base20)=20 -> 948px
        assert_eq!(eval_css_math_in_str("calc(50vw - 2rem + 1em)", &c, 20.0), "948px");
    }

    #[test]
    fn min_max_clamp_evaluation() {
        assert_eq!(eval_css_math_in_str("clamp(16px, 2vw, 32px)", &ctx(1920.0, 1080.0, 16.0), 16.0), "32px");
        assert_eq!(eval_css_math_in_str("clamp(16px, 2vw, 32px)", &ctx(1000.0, 800.0, 16.0), 16.0), "20px");
        assert_eq!(eval_css_math_in_str("clamp(16px, 2vw, 32px)", &ctx(500.0, 800.0, 16.0), 16.0), "16px");
        assert_eq!(eval_css_math_in_str("min(10px, 30px, 20px)", &ctx(800.0, 600.0, 16.0), 16.0), "10px");
        assert_eq!(eval_css_math_in_str("max(10px, 30px)", &ctx(800.0, 600.0, 16.0), 16.0), "30px");
    }

    #[test]
    fn vmin_and_minmax_are_not_corrupted() {
        let c = ctx(1920.0, 1080.0, 16.0);
        assert_eq!(eval_css_math_in_str("10vmin", &c, 16.0), "10vmin");
        assert_eq!(
            eval_css_math_in_str("repeat(2, minmax(100px, 1fr))", &c, 16.0),
            "repeat(2, minmax(100px, 1fr))"
        );
        assert_eq!(eval_css_math_in_str("10vmax", &c, 16.0), "10vmax");
        // But calc containing vmin still evaluates.
        assert_eq!(eval_css_math_in_str("calc(10vmin + 0px)", &c, 16.0), "108px");
    }

    #[test]
    fn calc_division_by_zero_never_panics() {
        let c = ctx(800.0, 600.0, 16.0);
        assert_eq!(eval_css_math_in_str("calc(10px / 0)", &c, 16.0), "calc(10px / 0)");
        let _ = eval_css_math_in_str("calc(10px / (5 - 5))", &c, 16.0);
    }

    #[test]
    fn var_substitution_fallback_nested_and_cycle_safe() {
        let mut vars: BTreeMap<String, String> = BTreeMap::new();
        vars.insert("--a".to_string(), "#112233".to_string());
        vars.insert("--b".to_string(), "24px".to_string());
        assert_eq!(resolve_css_vars("var(--a)", &vars).as_deref(), Some("#112233"));
        assert_eq!(resolve_css_vars("var(--missing, #112233)", &vars).as_deref(), Some("#112233"));
        assert_eq!(resolve_css_vars("var(--a, var(--b, 24px))", &vars).as_deref(), Some("#112233"));
        // --a present so fallback unused; nested fallback when both missing:
        assert_eq!(resolve_css_vars("var(--x, var(--y, 24px))", &vars).as_deref(), Some("24px"));
        assert_eq!(resolve_css_vars("var(--y, var(--b, 1px))", &vars).as_deref(), Some("24px"));
        // Missing without fallback -> None.
        assert_eq!(resolve_css_vars("var(--nope)", &vars), None);
        // Cycle -> None (with fallback -> fallback).
        let mut cyc: BTreeMap<String, String> = BTreeMap::new();
        cyc.insert("--a".to_string(), "var(--b)".to_string());
        cyc.insert("--b".to_string(), "var(--a)".to_string());
        assert_eq!(resolve_css_vars("var(--a)", &cyc), None);
        assert_eq!(resolve_css_vars("var(--a, #ff0000)", &cyc).as_deref(), Some("#ff0000"));
        // No var -> identity.
        assert_eq!(resolve_css_vars("10px", &vars).as_deref(), Some("10px"));
    }
}
