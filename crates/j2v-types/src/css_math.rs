//! Load-time CSS custom property (`var(--*)`) and math function
//! (`calc()`/`min()`/`max()`/`clamp()`) resolution. Pure Rust, no panics:
//! unresolvable expressions are left intact for later passes.

use std::collections::BTreeMap;

use std::sync::Arc;

use crate::computed::StyleContext;
use crate::values::{CalcExpr, MixedLengthCalc};

const MAX_VAR_DEPTH: usize = 16;

/// Returns true when a CSS value references a custom property via `var(--...)`.
/// Ignores reactive `={{ ... }}` and template `${...}` placeholders.
pub fn contains_var_fn(value: &str) -> bool {
    if value.contains("={{") || value.contains("${") {
        return false;
    }
    value.to_ascii_lowercase().contains("var(--")
}

/// Returns true when a CSS value needs deferred resolution in `computed.rs`
/// because it uses `var(--...)` or a CSS math function (`calc`, `min`, `max`, `clamp`).
/// Ignores reactive `={{ ... }}` and template `${...}` placeholders.
pub fn contains_deferred_css_fn(value: &str) -> bool {
    if value.contains("={{") || value.contains("${") {
        return false;
    }
    let lower = value.to_ascii_lowercase();
    lower.contains("var(--")
        || crate::runtime_ctx::contains_el_fn(value)
        || crate::values::MATH_FN_PREFIXES
            .iter()
            .any(|f| lower.contains(f))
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
    resolve_vars_inner(input, vars, &mut visiting, 0, false)
}

/// Like [`resolve_css_vars`], but leaves built-in `var(--j2v-*)` clock
/// references intact for later runtime resolution while resolving ordinary
/// static custom properties nested alongside them.
pub fn resolve_css_vars_preserving_time(
    input: &str,
    vars: &BTreeMap<String, String>,
) -> Option<String> {
    if !input.to_ascii_lowercase().contains("var(") {
        return Some(input.to_string());
    }
    let mut visiting = Vec::new();
    resolve_vars_inner(input, vars, &mut visiting, 0, true)
}

/// If `s` (trimmed) is exactly one balanced `{...}` block, returns its inner
/// contents; otherwise `None`.
fn unwrap_whole_brace_block(s: &str) -> Option<&str> {
    let t = s.trim();
    let bytes = t.as_bytes();
    if bytes.len() < 2 || bytes[0] != b'{' || bytes[bytes.len() - 1] != b'}' {
        return None;
    }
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
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 && idx != bytes.len() - 1 {
                    return None;
                }
                if depth < 0 {
                    return None;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    Some(t[1..t.len() - 1].trim())
}

fn resolve_vars_inner(
    input: &str,
    vars: &BTreeMap<String, String>,
    visiting: &mut Vec<String>,
    depth: usize,
    preserve_time: bool,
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

            if preserve_time && crate::runtime_ctx::is_builtin_time_var_name(&name) {
                // Keep the original `var(--j2v-...)` reference verbatim.
                out.push_str(&input[i..=close]);
                i = close + 1;
                continue;
            }
            let try_fallback = |visiting: &mut Vec<String>| -> Option<String> {
                match &fallback {
                    Some(fb) => {
                        // A fallback that is exactly one `{...}` block
                        // unwraps to its contents (CSS Variables: the block
                        // is a single token sequence); a block followed by
                        // more tokens stays as-is and fails property parsing.
                        let inner = unwrap_whole_brace_block(fb).unwrap_or(fb.as_str());
                        resolve_vars_inner(inner, vars, visiting, depth + 1, preserve_time)
                    }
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
                    let resolved = resolve_vars_inner(raw_val, vars, visiting, depth + 1, preserve_time);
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
// Runtime CSS expressions: built-in `var(--j2v-*)` clock vars + `el()` /
// `el-visual()` element bounds helpers.
// ---------------------------------------------------------------------------

fn runtime_unitless_prop(prop: Option<&str>) -> bool {
    let Some(p) = prop else {
        return false;
    };
    let trimmed = p.trim();
    let stripped = trimmed
        .strip_prefix("style.")
        .or_else(|| trimmed.strip_prefix("attrs."))
        .or_else(|| trimmed.strip_prefix("attr."))
        .unwrap_or(trimmed);
    let norm = crate::style_string::norm_key(stripped);
    matches!(
        norm.as_str(),
        "opacity" | "zindex" | "fontweight" | "flexgrow" | "flexshrink" | "order" | "scale"
    )
}

fn is_css_math_fn(name: &str) -> bool {
    matches!(
        name,
        "calc"
            | "min"
            | "max"
            | "clamp"
            | "abs"
            | "sign"
            | "round"
            | "mod"
            | "rem"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
            | "pow"
            | "sqrt"
            | "hypot"
            | "log"
            | "exp"
    )
}

fn enclosing_is_scale_fn(func_stack: &[Option<String>]) -> bool {
    func_stack
        .iter()
        .rev()
        .filter_map(|f| f.as_deref())
        .find(|f| !is_css_math_fn(f))
        .is_some_and(|f| matches!(f, "scale" | "scalex" | "scaley" | "scalez" | "scale3d"))
}

fn runtime_format_num(v: f64) -> String {
    crate::runtime_ctx::format_clock_number(v)
}

fn push_runtime_bound(out: &mut String, v: f64, unitless: bool) {
    out.push_str(&runtime_format_num(v));
    if !unitless {
        out.push_str("px");
    }
}

fn runtime_format_fallback(fallback: &str, unitless: bool) -> String {
    let t = fallback.trim();
    if t.is_empty() {
        return "0".to_string();
    }
    if unitless {
        if let Some(px) = t.strip_suffix("px") {
            if px.trim().parse::<f64>().is_ok() {
                return px.trim().to_string();
            }
        }
        t.to_string()
    } else if let Ok(n) = t.parse::<f64>() {
        format!("{}px", runtime_format_num(n))
    } else {
        t.to_string()
    }
}

/// Pre-parsed runtime CSS expression (`var(--j2v-*)` / `el(...)` /
/// `el-visual(...)`) so frame baking avoids re-scanning syntax every frame.
#[derive(Debug, Clone)]
pub struct CompiledRuntimeExpr {
    parts: Vec<RuntimePart>,
    has_math: bool,
    pub has_el: bool,
    pub has_time: bool,
}

#[derive(Debug, Clone)]
enum ElFallback {
    Static(String),
    Expr {
        compiled: Box<CompiledRuntimeExpr>,
        unitless: bool,
    },
}

#[derive(Debug, Clone)]
enum RuntimePart {
    Lit(String),
    TimeVar {
        name: String,
        fallback: Option<CompiledRuntimeExpr>,
    },
    El {
        id: String,
        field: String,
        visual: bool,
        fallback: Option<ElFallback>,
        unitless: bool,
    },
}

fn push_lit(parts: &mut Vec<RuntimePart>, s: &str) {
    if s.is_empty() {
        return;
    }
    if let Some(RuntimePart::Lit(prev)) = parts.last_mut() {
        prev.push_str(s);
    } else {
        parts.push(RuntimePart::Lit(s.to_string()));
    }
}

/// Compiles a runtime CSS expression once for repeated per-frame evaluation.
/// Returns `None` if an `el(...)` call is syntactically invalid.
pub fn compile_runtime_css_expr(input: &str, prop: Option<&str>) -> Option<CompiledRuntimeExpr> {
    let bytes = input.as_bytes();
    let mut parts: Vec<RuntimePart> = Vec::new();
    let mut i = 0usize;
    let mut quote: Option<u8> = None;
    let mut func_stack: Vec<Option<String>> = Vec::new();
    let prop_unitless = runtime_unitless_prop(prop);
    let mut has_el = false;
    let mut has_time = false;

    while i < bytes.len() {
        let b = bytes[i];
        let ch_len = input[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        if let Some(q) = quote {
            push_lit(&mut parts, &input[i..i + ch_len]);
            if b == q {
                quote = None;
            }
            i += ch_len;
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            push_lit(&mut parts, &input[i..i + ch_len]);
            i += ch_len;
            continue;
        }
        // `var(...)`: compile built-in clock vars, preserve static refs verbatim.
        if i + 4 <= bytes.len() && bytes[i..i + 4].eq_ignore_ascii_case(b"var(") {
            let prev_ident = i > 0
                && (bytes[i - 1].is_ascii_alphanumeric()
                    || bytes[i - 1] == b'-'
                    || bytes[i - 1] == b'_');
            if !prev_ident {
                if let Some(close) = crate::runtime_ctx::find_matching_paren(input, i + 3) {
                    let interior = &input[i + 4..close];
                    let (name_raw, fb_raw) = split_first_top_level_comma(interior);
                    let name = name_raw.trim();
                    if crate::runtime_ctx::is_builtin_time_var_name(name) {
                        has_time = true;
                        let fallback = fb_raw
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .and_then(|fb| compile_runtime_css_expr(fb, prop));
                        if let Some(ref fb) = fallback {
                            has_el |= fb.has_el;
                            has_time |= fb.has_time;
                        }
                        parts.push(RuntimePart::TimeVar {
                            name: name.to_string(),
                            fallback,
                        });
                    } else {
                        push_lit(&mut parts, &input[i..=close]);
                    }
                    i = close + 1;
                    continue;
                }
            }
        }
        if b.is_ascii_alphabetic()
            || b == b'_'
            || (b == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_alphabetic())
        {
            let start = i;
            let prev_ident = start > 0
                && (bytes[start - 1].is_ascii_alphanumeric()
                    || bytes[start - 1] == b'-'
                    || bytes[start - 1] == b'_');
            while i < bytes.len()
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'-' || bytes[i] == b'_')
            {
                i += 1;
            }
            let ident = &input[start..i];
            let lower = ident.to_ascii_lowercase();
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let is_call = !prev_ident && bytes.get(j) == Some(&b'(');
            if is_call && (lower == "el" || lower == "el-visual") {
                let close = crate::runtime_ctx::find_matching_paren(input, j)?;
                let args = crate::runtime_ctx::split_top_level_args(&input[j + 1..close]);
                if args.len() < 2 {
                    return None;
                }
                let id = crate::runtime_ctx::strip_css_quotes(args[0]);
                let field = crate::runtime_ctx::strip_css_quotes(args[1]);
                if id.is_empty() || id.to_ascii_lowercase().starts_with("var(") {
                    return None;
                }
                has_el = true;
                let unitless = prop_unitless || enclosing_is_scale_fn(&func_stack);
                let fallback = match args.get(2) {
                    Some(fb) => {
                        if crate::runtime_ctx::contains_el_fn(fb)
                            || crate::runtime_ctx::contains_time_var(fb)
                        {
                            let compiled_fb = compile_runtime_css_expr(fb.trim(), prop)?;
                            has_el |= compiled_fb.has_el;
                            has_time |= compiled_fb.has_time;
                            Some(ElFallback::Expr {
                                compiled: Box::new(compiled_fb),
                                unitless,
                            })
                        } else {
                            Some(ElFallback::Static(runtime_format_fallback(fb, unitless)))
                        }
                    }
                    None => None,
                };
                parts.push(RuntimePart::El {
                    id: id.to_string(),
                    field: field.to_string(),
                    visual: lower == "el-visual",
                    fallback,
                    unitless,
                });
                i = close + 1;
                continue;
            }
            push_lit(&mut parts, ident);
            if is_call {
                push_lit(&mut parts, &input[i..=j]);
                func_stack.push(Some(lower));
                i = j + 1;
            }
            continue;
        }
        if b == b'(' {
            func_stack.push(None);
            push_lit(&mut parts, "(");
            i += 1;
            continue;
        }
        if b == b')' {
            func_stack.pop();
            push_lit(&mut parts, ")");
            i += 1;
            continue;
        }
        push_lit(&mut parts, &input[i..i + ch_len]);
        i += ch_len;
    }

    let lower = input.to_ascii_lowercase();
    let has_math = crate::values::MATH_FN_PREFIXES
        .iter()
        .any(|f| lower.contains(f));
    Some(CompiledRuntimeExpr {
        parts,
        has_math,
        has_el,
        has_time,
    })
}

impl CompiledRuntimeExpr {
    /// Evaluates the compiled expression against the supplied clock and bounds.
    pub fn evaluate(
        &self,
        clock: Option<&crate::runtime_ctx::FrameClock>,
        bounds: Option<&dyn crate::runtime_ctx::BoundsLookup>,
        ctx: &StyleContext,
        em_base: f32,
    ) -> Option<String> {
        let mut out = String::new();
        self.write_substituted(clock, bounds, ctx, em_base, &mut out)?;
        if self.has_math {
            Some(eval_css_math_in_str(&out, ctx, em_base))
        } else {
            Some(out)
        }
    }

    /// Evaluates using a caller-owned scratch buffer to avoid allocations on
    /// hot frame-baking loops when no CSS math evaluation is required.
    pub fn evaluate_into(
        &self,
        clock: Option<&crate::runtime_ctx::FrameClock>,
        bounds: Option<&dyn crate::runtime_ctx::BoundsLookup>,
        ctx: &StyleContext,
        em_base: f32,
        buf: &mut String,
    ) -> Option<String> {
        buf.clear();
        self.write_substituted(clock, bounds, ctx, em_base, buf)?;
        if self.has_math {
            Some(eval_css_math_in_str(buf, ctx, em_base))
        } else {
            Some(buf.clone())
        }
    }

    fn write_substituted(
        &self,
        clock: Option<&crate::runtime_ctx::FrameClock>,
        bounds: Option<&dyn crate::runtime_ctx::BoundsLookup>,
        ctx: &StyleContext,
        em_base: f32,
        out: &mut String,
    ) -> Option<()> {
        for part in &self.parts {
            match part {
                RuntimePart::Lit(s) => out.push_str(s),
                RuntimePart::TimeVar { name, fallback } => {
                    match clock.and_then(|c| crate::runtime_ctx::clock_var_value(name, c)) {
                        Some(v) => out.push_str(&v),
                        None => match fallback {
                            Some(fb) => {
                                let evaluated = fb.evaluate(clock, bounds, ctx, em_base)?;
                                out.push_str(&evaluated);
                            }
                            None => return None,
                        },
                    }
                }
                RuntimePart::El {
                    id,
                    field,
                    visual,
                    fallback,
                    unitless,
                } => {
                    let value = bounds
                        .and_then(|b| b.get_bounds(id, *visual))
                        .and_then(|b| b.field(field));
                    match value {
                        Some(v) => push_runtime_bound(out, v, *unitless),
                        None => match fallback {
                            Some(ElFallback::Static(fb)) => out.push_str(fb),
                            Some(ElFallback::Expr { compiled, unitless }) => {
                                let evaluated = compiled.evaluate(clock, bounds, ctx, em_base)?;
                                out.push_str(&runtime_format_fallback(&evaluated, *unitless));
                            }
                            None => return None,
                        },
                    }
                }
            }
        }
        Some(())
    }
}

/// Substitutes built-in `var(--j2v-*)` clock references and `el()` /
/// `el-visual()` element bounds calls, then folds CSS math expressions.
/// Returns `None` for guaranteed-invalid/unresolvable expressions.
pub fn resolve_runtime_css_expr(
    input: &str,
    clock: Option<&crate::runtime_ctx::FrameClock>,
    bounds: Option<&dyn crate::runtime_ctx::BoundsLookup>,
    ctx: &StyleContext,
    em_base: f32,
) -> Option<String> {
    resolve_runtime_css_expr_with_prop(input, clock, bounds, ctx, em_base, None)
}

/// Like [`resolve_runtime_css_expr`], with optional target CSS property name
/// so unitless properties (`opacity`, `zIndex`, `fontWeight`, ...) receive
/// bare numbers instead of `px`.
pub fn resolve_runtime_css_expr_with_prop(
    input: &str,
    clock: Option<&crate::runtime_ctx::FrameClock>,
    bounds: Option<&dyn crate::runtime_ctx::BoundsLookup>,
    ctx: &StyleContext,
    em_base: f32,
    prop: Option<&str>,
) -> Option<String> {
    compile_runtime_css_expr(input, prop)?.evaluate(clock, bounds, ctx, em_base)
}

// ---------------------------------------------------------------------------
// Math evaluation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum MathVal {
    Number(f32),
    Px(f32),
    Percent(f32), // raw percentage 0..100 (e.g. 50% -> 50.0)
    Deg(f32),
    /// Mixed-unit length: `pct` is raw 0..100 (like `Percent`), `px` is the
    /// pixel offset, and optional bounds come from `clamp()`/`min()`/`max()`.
    MixedPctPx {
        pct: f32,
        px: f32,
        min_px: Option<f32>,
        max_px: Option<f32>,
    },
    /// General nested mixed-unit expression that is not affine-representable
    /// (e.g. `min(50% + 10px, 100% - 40px)`); evaluated against the layout
    /// percentage basis at layout time.
    General(Arc<CalcExpr>),
}

impl MathVal {
    fn scalar(&self) -> f32 {
        match self {
            MathVal::Number(v) | MathVal::Px(v) | MathVal::Percent(v) | MathVal::Deg(v) => *v,
            // Fallback only: mixed values are handled explicitly by the
            // arithmetic below and never flow through scalar comparisons.
            MathVal::MixedPctPx { px, .. } => *px,
            MathVal::General(_) => 0.0,
        }
    }
    fn with_scalar(&self, v: f32) -> Self {
        match self.clone() {
            MathVal::Number(_) => MathVal::Number(v),
            MathVal::Px(_) => MathVal::Px(v),
            MathVal::Percent(_) => MathVal::Percent(v),
            MathVal::Deg(_) => MathVal::Deg(v),
            MathVal::MixedPctPx { pct, px, min_px, max_px } => {
                // Proportional fallback (px == 0 keeps pct/bounds): explicit
                // mixed arithmetic does not rely on this path.
                if px != 0.0 {
                    let k = v / px;
                    MathVal::MixedPctPx {
                        pct: pct * k,
                        px: v,
                        min_px: min_px.map(|m| m * k),
                        max_px: max_px.map(|m| m * k),
                    }
                } else {
                    MathVal::MixedPctPx { pct, px: v, min_px, max_px }
                }
            }
            // Fallback only; explicit general arithmetic avoids this path.
            MathVal::General(_) => MathVal::Px(v),
        }
    }
    fn negate(self) -> Self {
        match self {
            MathVal::MixedPctPx { pct, px, min_px, max_px } => MathVal::MixedPctPx {
                pct: -pct,
                px: -px,
                min_px: max_px.map(|m| -m),
                max_px: min_px.map(|m| -m),
            },
            MathVal::General(e) => {
                general_expr(CalcExpr::Mul(Box::new((*e).clone()), -1.0))
                    .unwrap_or(MathVal::Px(0.0))
            }
            other => other.with_scalar(-other.scalar()),
        }
    }
    fn format(self) -> String {
        match self {
            MathVal::General(e) => MixedLengthCalc::from_arc_expr(e).to_css_string(),
            MathVal::MixedPctPx { pct, px, min_px, max_px } => {
                MixedLengthCalc::clamped(pct / 100.0, px, min_px, max_px).to_css_string()
            }
            other => {
                let num = format_number(other.scalar());
                match other {
                    MathVal::Number(_) => num,
                    MathVal::Px(_) => format!("{num}px"),
                    MathVal::Percent(_) => format!("{num}%"),
                    MathVal::Deg(_) => format!("{num}deg"),
                    MathVal::MixedPctPx { .. } | MathVal::General(_) => String::new(),
                }
            }
        }
    }
    fn is_finite_val(&self) -> bool {
        match self.clone() {
            MathVal::General(e) => e.is_finite(),
            MathVal::MixedPctPx { pct, px, min_px, max_px } => {
                pct.is_finite()
                    && px.is_finite()
                    && min_px.map_or(true, |m| m.is_finite())
                    && max_px.map_or(true, |m| m.is_finite())
            }
            other => other.scalar().is_finite(),
        }
    }
    /// `(pct_raw_0_100, px, min_px, max_px)` for length-like values.
    fn to_mixed_parts(&self) -> Option<(f32, f32, Option<f32>, Option<f32>)> {
        match self.clone() {
            MathVal::Px(x) => Some((0.0, x, None, None)),
            MathVal::Percent(p) => Some((p, 0.0, None, None)),
            MathVal::Number(0.0) => Some((0.0, 0.0, None, None)),
            MathVal::MixedPctPx { pct, px, min_px, max_px } => Some((pct, px, min_px, max_px)),
            _ => None,
        }
    }
    fn const_px(&self) -> Option<f32> {
        match self.clone() {
            MathVal::Px(x) => Some(x),
            MathVal::Number(0.0) => Some(0.0),
            _ => None,
        }
    }
    fn scale_mixed(self, k: f32) -> Self {
        match self {
            MathVal::MixedPctPx { pct, px, min_px, max_px } => {
                let (lo, hi) = if k >= 0.0 {
                    (min_px.map(|m| m * k), max_px.map(|m| m * k))
                } else {
                    (max_px.map(|m| m * k), min_px.map(|m| m * k))
                };
                MathVal::MixedPctPx { pct: pct * k, px: px * k, min_px: lo, max_px: hi }
            }
            MathVal::General(e) => {
                general_expr(CalcExpr::Mul(Box::new((*e).clone()), k))
                    .unwrap_or(MathVal::Px(0.0))
            }
            other => other.with_scalar(other.scalar() * k),
        }
    }
}

/// Builds a mixed-aware value, normalizing away trivial `pct == 0` / `px == 0`.
fn mixed_val(pct: f32, px: f32, min_px: Option<f32>, max_px: Option<f32>) -> MathVal {
    if min_px.is_none() && max_px.is_none() {
        if pct == 0.0 {
            return MathVal::Px(px);
        }
        if px == 0.0 {
            return MathVal::Percent(pct);
        }
    }
    MathVal::MixedPctPx { pct, px, min_px, max_px }
}

fn affine_to_expr(pct: f32, px: f32, min_px: Option<f32>, max_px: Option<f32>) -> CalcExpr {
    let frac = pct / 100.0;
    let base = if pct == 0.0 {
        CalcExpr::Px(px)
    } else if px == 0.0 {
        CalcExpr::Pct(frac)
    } else {
        CalcExpr::Add(Box::new(CalcExpr::Pct(frac)), Box::new(CalcExpr::Px(px)))
    };
    match (min_px, max_px) {
        (Some(lo), Some(hi)) => CalcExpr::Clamp(
            Box::new(CalcExpr::Px(lo)),
            Box::new(base),
            Box::new(CalcExpr::Px(hi)),
        ),
        (Some(lo), None) => CalcExpr::Max(vec![CalcExpr::Px(lo), base]),
        (None, Some(hi)) => CalcExpr::Min(vec![CalcExpr::Px(hi), base]),
        (None, None) => base,
    }
}

fn expr_of(v: &MathVal) -> Option<CalcExpr> {
    match v {
        MathVal::Px(x) => Some(CalcExpr::Px(*x)),
        MathVal::Percent(p) => Some(CalcExpr::Pct(p / 100.0)),
        MathVal::Number(0.0) => Some(CalcExpr::Px(0.0)),
        MathVal::MixedPctPx { pct, px, min_px, max_px } => {
            Some(affine_to_expr(*pct, *px, *min_px, *max_px))
        }
        MathVal::General(e) => Some((**e).clone()),
        _ => None,
    }
}

/// `(pct_raw_0_100, px, min_px, max_px)` when `e` is affine-representable.
fn affine_of_expr(e: &CalcExpr) -> Option<(f32, f32, Option<f32>, Option<f32>)> {
    match e {
        CalcExpr::Px(x) if x.is_finite() => Some((0.0, *x, None, None)),
        CalcExpr::Pct(p) if p.is_finite() => Some((p * 100.0, 0.0, None, None)),
        CalcExpr::Add(a, b) => {
            let (p1, x1, l1, h1) = affine_of_expr(a)?;
            let (p2, x2, l2, h2) = affine_of_expr(b)?;
            if l1.is_some() || h1.is_some() || l2.is_some() || h2.is_some() {
                return None;
            }
            Some((p1 + p2, x1 + x2, None, None))
        }
        CalcExpr::Sub(a, b) => {
            let (p1, x1, l1, h1) = affine_of_expr(a)?;
            let (p2, x2, l2, h2) = affine_of_expr(b)?;
            if l1.is_some() || h1.is_some() || l2.is_some() || h2.is_some() {
                return None;
            }
            Some((p1 - p2, x1 - x2, None, None))
        }
        CalcExpr::Mul(a, k) if k.is_finite() => {
            let (p, x, lo, hi) = affine_of_expr(a)?;
            if *k >= 0.0 {
                Some((p * k, x * k, lo.map(|m| m * k), hi.map(|m| m * k)))
            } else {
                Some((p * k, x * k, hi.map(|m| m * k), lo.map(|m| m * k)))
            }
        }
        CalcExpr::Abs(a) => {
            let (p, x, lo, hi) = affine_of_expr(a)?;
            if p == 0.0 && lo.is_none() && hi.is_none() {
                Some((0.0, x.abs(), None, None))
            } else {
                None
            }
        }
        CalcExpr::Min(args) => affine_min_max(args, true),
        CalcExpr::Max(args) => affine_min_max(args, false),
        CalcExpr::Clamp(lo_e, mid_e, hi_e) => {
            let (lp, lx, llo, lhi) = affine_of_expr(lo_e)?;
            let (mp, mx, mlo, mhi) = affine_of_expr(mid_e)?;
            let (hp, hx, hlo, hhi) = affine_of_expr(hi_e)?;
            if lp == 0.0
                && llo.is_none()
                && lhi.is_none()
                && hp == 0.0
                && hlo.is_none()
                && hhi.is_none()
                && mlo.is_none()
                && mhi.is_none()
            {
                Some((mp, mx, Some(lx), Some(hx)))
            } else {
                None
            }
        }
        CalcExpr::Sign(_) | CalcExpr::Px(_) | CalcExpr::Pct(_) | CalcExpr::Mul(..) => None,
    }
}

fn affine_min_max(
    args: &[CalcExpr],
    is_min: bool,
) -> Option<(f32, f32, Option<f32>, Option<f32>)> {
    let parts: Vec<(f32, f32, Option<f32>, Option<f32>)> =
        args.iter().map(affine_of_expr).collect::<Option<Vec<_>>>()?;
    if parts.is_empty() {
        return None;
    }
    if parts.iter().all(|(p, _, lo, hi)| *p == 0.0 && lo.is_none() && hi.is_none()) {
        let v = parts.iter().map(|(_, x, _, _)| *x).fold(
            if is_min { f32::INFINITY } else { f32::NEG_INFINITY },
            |acc, x| if is_min { acc.min(x) } else { acc.max(x) },
        );
        return Some((0.0, v, None, None));
    }
    if parts.len() == 2 {
        for (b_idx, v_idx) in [(0usize, 1usize), (1usize, 0usize)] {
            let (bp, bx, blo, bhi) = parts[b_idx];
            let (vp, vx, vlo, vhi) = parts[v_idx];
            if bp == 0.0 && blo.is_none() && bhi.is_none() && vlo.is_none() && vhi.is_none() {
                return Some(if is_min {
                    (vp, vx, None, Some(bx))
                } else {
                    (vp, vx, Some(bx), None)
                });
            }
        }
    }
    None
}

/// Folds a general expression to a scalar/affine value when possible;
/// otherwise keeps it as a deferred [`MathVal::General`] tree.
fn general_expr(e: CalcExpr) -> Option<MathVal> {
    if !e.is_finite() {
        return None;
    }
    if !e.contains_percent() {
        let v = e.evaluate(0.0);
        return if v.is_finite() { Some(MathVal::Px(v)) } else { None };
    }
    if let Some((pct, px, lo, hi)) = affine_of_expr(&e) {
        let v = mixed_val(pct, px, lo, hi);
        return if v.is_finite_val() { Some(v) } else { None };
    }
    Some(MathVal::General(Arc::new(e)))
}

fn general_binary(a: &MathVal, b: &MathVal, subtract: bool) -> Result<MathVal, ()> {
    let ea = expr_of(a).ok_or(())?;
    let eb = expr_of(b).ok_or(())?;
    let expr = if subtract {
        CalcExpr::Sub(Box::new(ea), Box::new(eb))
    } else {
        CalcExpr::Add(Box::new(ea), Box::new(eb))
    };
    general_expr(expr).ok_or(())
}

fn scale_general(e: &CalcExpr, k: f32) -> Result<MathVal, ()> {
    if !k.is_finite() {
        return Err(());
    }
    general_expr(CalcExpr::Mul(Box::new(e.clone()), k)).ok_or(())
}

fn finite_or_err(v: f32) -> Result<f32, ()> {
    if v.is_finite() {
        Ok(v)
    } else {
        Err(())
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
    if matches!(a, MathVal::General(_)) || matches!(b, MathVal::General(_)) {
        return general_binary(&a, &b, subtract);
    }
    let sign = if subtract { -1.0f32 } else { 1.0f32 };
    // Mixed-unit combination (`Percent + Px`, `Mixed +/- length`, ...).
    let involves_mixed = matches!(a, MathVal::MixedPctPx { .. })
        || matches!(b, MathVal::MixedPctPx { .. })
        || (matches!(a, MathVal::Percent(_)) && matches!(b, MathVal::Px(_)))
        || (matches!(a, MathVal::Px(_)) && matches!(b, MathVal::Percent(_)));
    if involves_mixed {
        let a_src = a.clone();
        let b_src = b.clone();
        if let (Some((p1, x1, lo1, hi1)), Some((p2, x2, lo2, hi2))) =
            (a.to_mixed_parts(), b.to_mixed_parts())
        {
            let a_clamped = lo1.is_some() || hi1.is_some();
            let b_clamped = lo2.is_some() || hi2.is_some();
            if a_clamped && b_clamped {
                return general_binary(&a_src, &b_src, subtract);
            }
            // A clamped side shifted by a percentage term is not affine with
            // px bounds; only px shifts (and percent shifts of unclamped
            // values) are affine. The rest use the general tree.
            if (a_clamped && p2 != 0.0) || (b_clamped && p1 != 0.0) {
                return general_binary(&a_src, &b_src, subtract);
            }
            let (lo, hi) = if a_clamped {
                (lo1.map(|m| m + sign * x2), hi1.map(|m| m + sign * x2))
            } else if b_clamped && sign > 0.0 {
                (lo2.map(|m| x1 + m), hi2.map(|m| x1 + m))
            } else if b_clamped {
                // `x1 - clamp(lo2, val, hi2) == clamp(x1-hi2, x1-val, x1-lo2)`
                (hi2.map(|m| x1 - m), lo2.map(|m| x1 - m))
            } else {
                (None, None)
            };
            return Ok(mixed_val(p1 + sign * p2, x1 + sign * x2, lo, hi));
        }
        return Err(());
    }
    let bscalar = if subtract { -b.scalar() } else { b.scalar() };
    // Same variant.
    if std::mem::discriminant(&a) == std::mem::discriminant(&b) {
        return Ok(a.with_scalar(a.scalar() + bscalar));
    }
    // Px + Number(0.0) tolerance per spec.
    match (a, b) {
        (MathVal::Px(v), MathVal::Number(0.0)) => Ok(MathVal::Px(v)),
        (MathVal::Number(0.0), MathVal::Px(_)) => Ok(MathVal::Px(bscalar)),
        _ => Err(()),
    }
}

fn mul_vals(a: MathVal, b: MathVal) -> Result<MathVal, ()> {
    match (a, b) {
        (MathVal::Number(n), MathVal::General(e)) => scale_general(&e, n),
        (MathVal::General(e), MathVal::Number(n)) => scale_general(&e, n),
        (MathVal::General(_), _) | (_, MathVal::General(_)) => Err(()),
        (MathVal::Number(n), other @ MathVal::MixedPctPx { .. }) => Ok(other.scale_mixed(n)),
        (other @ MathVal::MixedPctPx { .. }, MathVal::Number(n)) => Ok(other.scale_mixed(n)),
        (MathVal::Number(n), other) => Ok(other.with_scalar(other.scalar() * n)),
        (other, MathVal::Number(n)) => Ok(other.with_scalar(other.scalar() * n)),
        _ => Err(()),
    }
}

fn div_vals(a: MathVal, b: MathVal) -> Result<MathVal, ()> {
    match b {
        MathVal::Number(d) if d.abs() > 1e-9 => match a {
            MathVal::General(e) => scale_general(&e, 1.0 / d),
            MathVal::MixedPctPx { .. } => Ok(a.scale_mixed(1.0 / d)),
            _ => Ok(a.with_scalar(a.scalar() / d)),
        },
        _ => Err(()),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RoundStrategy {
    Nearest,
    Up,
    Down,
    ToZero,
}

fn is_values4_math_fn(name: &str) -> bool {
    matches!(
        name,
        "abs"
            | "sign"
            | "round"
            | "mod"
            | "rem"
            | "pow"
            | "sqrt"
            | "hypot"
            | "log"
            | "exp"
            | "sin"
            | "cos"
            | "tan"
            | "asin"
            | "acos"
            | "atan"
            | "atan2"
    )
}

fn scalar_kind(v: &MathVal) -> Option<(f32, std::mem::Discriminant<MathVal>)> {
    match v {
        MathVal::Number(s) | MathVal::Px(s) | MathVal::Percent(s) | MathVal::Deg(s) => {
            Some((*s, std::mem::discriminant(v)))
        }
        _ => None,
    }
}

fn same_kind_scalars(args: &[MathVal]) -> Result<Vec<f32>, ()> {
    if args.is_empty() {
        return Err(());
    }
    let first = scalar_kind(&args[0]).ok_or(())?;
    let mut out = Vec::with_capacity(args.len());
    for a in args {
        let (s, d) = scalar_kind(a).ok_or(())?;
        if d != first.1 {
            return Err(());
        }
        out.push(s);
    }
    Ok(out)
}

fn round_to_step(value: f32, interval: f32, strategy: RoundStrategy) -> f32 {
    let q = value / interval;
    let rq = match strategy {
        RoundStrategy::Nearest => (q + 0.5).floor(),
        RoundStrategy::Up => q.ceil(),
        RoundStrategy::Down => q.floor(),
        RoundStrategy::ToZero => q.trunc(),
    };
    rq * interval
}

fn apply_math_function(
    name: &str,
    strategy: Option<RoundStrategy>,
    args: Vec<MathVal>,
) -> Result<MathVal, ()> {
    match name {
        "abs" => {
            if args.len() != 1 {
                return Err(());
            }
            match &args[0] {
                MathVal::General(e) => {
                    general_expr(CalcExpr::Abs(Box::new((**e).clone()))).ok_or(())
                }
                MathVal::MixedPctPx { .. } | MathVal::Percent(_) | MathVal::Px(_) => {
                    let e = expr_of(&args[0]).ok_or(())?;
                    general_expr(CalcExpr::Abs(Box::new(e))).ok_or(())
                }
                other => {
                    let s = other.scalar();
                    Ok(other.with_scalar(finite_or_err(s.abs())?))
                }
            }
        }
        "sign" => {
            if args.len() != 1 {
                return Err(());
            }
            // shortcut: basis-dependent sign (mixed %) stays unresolved
            // rather than leaking a wrong scalar; upgrade by adding a
            // Sign node to the mixed mul/div paths if ever needed.
            let s = match &args[0] {
                MathVal::MixedPctPx { pct, px, min_px, max_px }
                    if *pct == 0.0 && min_px.is_none() && max_px.is_none() =>
                {
                    *px
                }
                MathVal::General(_) | MathVal::MixedPctPx { .. } => return Err(()),
                other => other.scalar(),
            };
            let v = if s > 0.0 {
                1.0
            } else if s < 0.0 {
                -1.0
            } else {
                0.0
            };
            Ok(MathVal::Number(finite_or_err(v)?))
        }
        "round" => {
            let interval: f32 = match strategy {
                Some(_) => match args.len() {
                    1 => 1.0,
                    2 => same_kind_scalars(&args)?[1],
                    _ => return Err(()),
                },
                None => match args.len() {
                    1 => 1.0,
                    2 => same_kind_scalars(&args)?[1],
                    _ => return Err(()),
                },
            };
            let a_scalar = scalar_kind(&args[0]).ok_or(())?.0;
            if interval == 0.0 || !interval.is_finite() {
                return Err(());
            }
            let strat = strategy.unwrap_or(RoundStrategy::Nearest);
            let r = finite_or_err(round_to_step(a_scalar, interval, strat))?;
            Ok(args[0].with_scalar(r))
        }
        "mod" | "rem" => {
            if args.len() != 2 {
                return Err(());
            }
            let s = same_kind_scalars(&args)?;
            if s[1] == 0.0 {
                return Err(());
            }
            let r = if name == "mod" {
                s[0] - s[1] * (s[0] / s[1]).floor()
            } else {
                s[0] % s[1]
            };
            Ok(args[0].with_scalar(finite_or_err(r)?))
        }
        "pow" => {
            if args.len() != 2 {
                return Err(());
            }
            let (exp, exp_disc) = scalar_kind(&args[1]).ok_or(())?;
            if exp_disc != std::mem::discriminant(&MathVal::Number(0.0)) {
                return Err(());
            }
            let base = scalar_kind(&args[0]).ok_or(())?.0;
            Ok(args[0].with_scalar(finite_or_err(base.powf(exp))?))
        }
        "sqrt" => {
            if args.len() != 1 {
                return Err(());
            }
            let s = scalar_kind(&args[0]).ok_or(())?.0;
            if s < 0.0 {
                return Err(());
            }
            Ok(args[0].with_scalar(finite_or_err(s.sqrt())?))
        }
        "hypot" => {
            if args.is_empty() {
                return Err(());
            }
            let s = same_kind_scalars(&args)?;
            let r = s.iter().fold(0.0f32, |acc, x| acc.hypot(*x));
            Ok(args[0].with_scalar(finite_or_err(r)?))
        }
        "log" => {
            if args.is_empty() || args.len() > 2 {
                return Err(());
            }
            let x = scalar_kind(&args[0]).ok_or(())?.0;
            if x <= 0.0 {
                return Err(());
            }
            let base = if args.len() == 2 {
                scalar_kind(&args[1]).ok_or(())?.0
            } else {
                std::f32::consts::E
            };
            if base <= 0.0 || base == 1.0 {
                return Err(());
            }
            Ok(MathVal::Number(finite_or_err(x.ln() / base.ln())?))
        }
        "exp" => {
            if args.len() != 1 {
                return Err(());
            }
            let s = scalar_kind(&args[0]).ok_or(())?.0;
            Ok(MathVal::Number(finite_or_err(s.exp())?))
        }
        "sin" | "cos" | "tan" => {
            if args.len() != 1 {
                return Err(());
            }
            let rad = match &args[0] {
                MathVal::Deg(d) => d.to_radians(),
                MathVal::Number(n) => *n,
                _ => return Err(()),
            };
            let r = match name {
                "sin" => rad.sin(),
                "cos" => rad.cos(),
                _ => rad.tan(),
            };
            Ok(MathVal::Number(finite_or_err(r)?))
        }
        "asin" | "acos" => {
            if args.len() != 1 {
                return Err(());
            }
            let s = scalar_kind(&args[0]).ok_or(())?.0;
            if !(-1.0..=1.0).contains(&s) {
                return Err(());
            }
            let r = if name == "asin" { s.asin() } else { s.acos() };
            Ok(MathVal::Deg(finite_or_err(r.to_degrees())?))
        }
        "atan" => {
            if args.len() != 1 {
                return Err(());
            }
            let s = scalar_kind(&args[0]).ok_or(())?.0;
            Ok(MathVal::Deg(finite_or_err(s.atan().to_degrees())?))
        }
        "atan2" => {
            if args.len() != 2 {
                return Err(());
            }
            let s = same_kind_scalars(&args)?;
            Ok(MathVal::Deg(finite_or_err(s[0].atan2(s[1]).to_degrees())?))
        }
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
        while matches!(self.peek(), Some(c) if c.is_ascii_alphanumeric()) {
            self.pos += 1;
        }
        let name: String = self.chars[start..self.pos].iter().collect::<String>().to_ascii_lowercase();
        self.skip_ws();
        if self.peek() != Some('(') {
            return match name.as_str() {
                "pi" => Ok(MathVal::Number(std::f32::consts::PI)),
                "e" => Ok(MathVal::Number(std::f32::consts::E)),
                _ => Err(()),
            };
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
            // Mixed-unit clamp: `clamp(<px lo>, <pct/mixed val>, <px hi>)`
            // becomes an affine value with px bounds (resolved at layout).
            if name == "clamp" && args.len() == 3 {
                if let (Some(lo), Some(hi)) = (args[0].const_px(), args[2].const_px()) {
                    if let Some((pct, px, mid_lo, mid_hi)) = args[1].to_mixed_parts() {
                        let mid_involves_pct = matches!(args[1], MathVal::MixedPctPx { .. })
                            || matches!(args[1], MathVal::Percent(_));
                        if mid_involves_pct && mid_lo.is_none() && mid_hi.is_none() {
                            let v = mixed_val(pct, px, Some(lo), Some(hi));
                            if v.is_finite_val() {
                                return Ok(v);
                            }
                            return Err(());
                        }
                    }
                }
            }
            // Mixed-unit single-bound min/max: `max(<px>, <pct/mixed>)` is a
            // lower-clamped affine value; `min(<px>, <pct/mixed>)` upper.
            if (name == "min" || name == "max") && args.len() == 2 {
                for (const_idx, val_idx) in [(0usize, 1usize), (1usize, 0usize)] {
                    if let Some(bound) = args[const_idx].const_px() {
                        if let Some((pct, px, vlo, vhi)) = args[val_idx].to_mixed_parts() {
                            let involves_pct = matches!(args[val_idx], MathVal::MixedPctPx { .. })
                                || matches!(args[val_idx], MathVal::Percent(_));
                            if involves_pct && vlo.is_none() && vhi.is_none() {
                                let v = if name == "min" {
                                    mixed_val(pct, px, None, Some(bound))
                                } else {
                                    mixed_val(pct, px, Some(bound), None)
                                };
                                if v.is_finite_val() {
                                    return Ok(v);
                                }
                                return Err(());
                            }
                        }
                    }
                }
            }
            let first_disc = std::mem::discriminant(&args[0]);
            let needs_general =
                args.iter().any(|a| matches!(a, MathVal::General(_) | MathVal::MixedPctPx { .. }))
                    || args.iter().any(|a| std::mem::discriminant(a) != first_disc);
            if needs_general {
                if name == "clamp" && args.len() != 3 {
                    return Err(());
                }
                let mut exprs: Vec<CalcExpr> = Vec::with_capacity(args.len());
                for a in &args {
                    exprs.push(expr_of(a).ok_or(())?);
                }
                let expr = match name.as_str() {
                    "min" => CalcExpr::Min(exprs),
                    "max" => CalcExpr::Max(exprs),
                    _ => CalcExpr::Clamp(
                        Box::new(exprs[0].clone()),
                        Box::new(exprs[1].clone()),
                        Box::new(exprs[2].clone()),
                    ),
                };
                return general_expr(expr).ok_or(());
            }
            let first_variant = first_disc;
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
        if is_values4_math_fn(&name) {
            let strategy = if name == "round" {
                self.parse_round_strategy()?
            } else {
                None
            };
            let args = self.parse_arg_list()?;
            return apply_math_function(&name, strategy, args);
        }
        Err(())
    }

    fn parse_arg_list(&mut self) -> Result<Vec<MathVal>, ()> {
        let mut args: Vec<MathVal> = Vec::new();
        loop {
            self.skip_ws();
            match self.peek() {
                Some(')') => {
                    self.pos += 1;
                    break;
                }
                None => return Err(()),
                _ => {}
            }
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
        Ok(args)
    }

    fn parse_round_strategy(&mut self) -> Result<Option<RoundStrategy>, ()> {
        let saved = self.pos;
        self.skip_ws();
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic() || c == '-') {
            self.pos += 1;
        }
        let word: String = self.chars[start..self.pos]
            .iter()
            .collect::<String>()
            .to_ascii_lowercase();
        self.skip_ws();
        let strategy = match word.as_str() {
            "nearest" => Some(RoundStrategy::Nearest),
            "up" => Some(RoundStrategy::Up),
            "down" => Some(RoundStrategy::Down),
            "to-zero" => Some(RoundStrategy::ToZero),
            _ => None,
        };
        if strategy.is_some() && self.peek() == Some(',') {
            self.pos += 1;
            return Ok(strategy);
        }
        self.pos = saved;
        Ok(None)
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
        // Optional exponent (`1e2`, `2.5E-3`); `1em` is not an exponent
        // because `e` is not followed by digits (or a signed digit run).
        if matches!(self.peek(), Some('e' | 'E')) {
            let mut n = self.pos + 1;
            if matches!(self.chars.get(n), Some('+' | '-')) {
                n += 1;
            }
            if self.chars.get(n).is_some_and(|c| c.is_ascii_digit()) {
                self.pos = n;
                while matches!(self.peek(), Some(c) if c.is_ascii_digit()) {
                    self.pos += 1;
                }
            }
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
            "ch" | "ex" => MathVal::Px(value * 0.5 * self.em_base),
            "lh" => MathVal::Px(value * self.ctx.line_height_px.unwrap_or(1.2 * self.em_base)),
            "rlh" => MathVal::Px(
                value * self.ctx.root_line_height_px.unwrap_or(1.2 * self.ctx.root_font_size),
            ),
            "in" => MathVal::Px(value * 96.0),
            "cm" => MathVal::Px(value * (96.0 / 2.54)),
            "mm" => MathVal::Px(value * (96.0 / 25.4)),
            "q" => MathVal::Px(value * (96.0 / 101.6)),
            "pt" => MathVal::Px(value * (96.0 / 72.0)),
            "pc" => MathVal::Px(value * 16.0),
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

const MATH_FNS: [&str; 21] = crate::values::MATH_FN_PREFIXES;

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

/// Evaluates a whole-value math expression (`calc()`/`min()`/`max()`/
/// `clamp()`, or a bare length/percentage) into an affine
/// [`MixedLengthCalc`] when it mixes percentages with resolved px lengths.
/// Returns `None` for non-length, trailing-garbage, or unrepresentable
/// expressions (e.g. percentages inside `clamp()` bounds).
pub fn eval_mixed_length_calc(
    input: &str,
    ctx: &StyleContext,
    em_base: f32,
) -> Option<MixedLengthCalc> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut parser = MathParser::new(trimmed, ctx, em_base);
    let val = parser.parse_expr().ok()?;
    parser.skip_ws();
    if parser.pos < parser.chars.len() {
        return None;
    }
    let calc = match val {
        MathVal::Number(0.0) => MixedLengthCalc::new(0.0, 0.0),
        MathVal::Number(_) | MathVal::Deg(_) => return None,
        MathVal::Px(x) => MixedLengthCalc::new(0.0, x),
        MathVal::Percent(p) => MixedLengthCalc::new(p / 100.0, 0.0),
        MathVal::MixedPctPx { pct, px, min_px, max_px } => {
            MixedLengthCalc::clamped(pct / 100.0, px, min_px, max_px)
        }
        MathVal::General(e) => MixedLengthCalc::from_arc_expr(e),
    };
    if calc.is_finite() {
        Some(calc)
    } else {
        None
    }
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

    #[test]
    fn mixed_length_calc_evaluates_against_basis() {
        let c = ctx(1920.0, 1080.0, 16.0);
        let calc = eval_mixed_length_calc("calc(100% - 48px)", &c, 16.0).unwrap();
        assert_eq!(calc, MixedLengthCalc::new(1.0, -48.0));
        assert_eq!(calc.evaluate(1000.0), 952.0);

        let left = eval_mixed_length_calc("calc(50% - 100px)", &c, 16.0).unwrap();
        assert_eq!(left.evaluate(800.0), 300.0);

        // Division distributes over the affine pair.
        let third = eval_mixed_length_calc("calc((100% - 32px) / 2)", &c, 16.0).unwrap();
        assert_eq!(third.evaluate(1000.0), 484.0);

        // Relative units inside a mixed expression resolve to px first.
        let rel = eval_mixed_length_calc("calc(50% + 2rem)", &c, 20.0).unwrap();
        assert_eq!(rel.evaluate(1000.0), 532.0);
    }

    #[test]
    fn mixed_clamp_carries_px_bounds() {
        let c = ctx(1920.0, 1080.0, 16.0);
        let calc = eval_mixed_length_calc("clamp(200px, 50% - 20px, 400px)", &c, 16.0).unwrap();
        assert_eq!(calc.min_px, Some(200.0));
        assert_eq!(calc.max_px, Some(400.0));
        assert_eq!(calc.evaluate(300.0), 200.0);
        assert_eq!(calc.evaluate(600.0), 280.0);
        assert_eq!(calc.evaluate(1000.0), 400.0);

        let lo = eval_mixed_length_calc("max(200px, 50% - 20px)", &c, 16.0).unwrap();
        assert_eq!(lo.evaluate(300.0), 200.0);
        assert_eq!(lo.evaluate(600.0), 280.0);
    }

    #[test]
    fn mixed_length_calc_rejects_unrepresentable() {
        let c = ctx(1920.0, 1080.0, 16.0);
        assert_eq!(eval_mixed_length_calc("calc(10px / 0)", &c, 16.0), None);
        assert_eq!(eval_mixed_length_calc("calc(100% - 48px) junk", &c, 16.0), None);
        assert_eq!(eval_mixed_length_calc("calc(45deg + 10px)", &c, 16.0), None);
        assert_eq!(eval_mixed_length_calc("", &c, 16.0), None);
        // Percentage clamp bounds are representable in the general tree now.
        let pct_clamp =
            eval_mixed_length_calc("clamp(10%, 50% - 20px, 90%)", &c, 16.0).unwrap();
        assert_eq!(pct_clamp.evaluate(1000.0), 480.0);
        assert_eq!(pct_clamp.evaluate(100.0), 30.0);
    }

    #[test]
    fn nested_mixed_general_calc_evaluates() {
        let c = ctx(1920.0, 1080.0, 16.0);
        let nested =
            eval_mixed_length_calc("min(50% + 10px, calc(100% - 40px))", &c, 16.0).unwrap();
        assert!(nested.is_general(), "nested min must use CalcExpr: {nested:?}");
        assert_eq!(nested.evaluate(1000.0), 510.0);
        assert_eq!(nested.evaluate(100.0), 60.0);
        assert_eq!(nested.evaluate(2000.0), 1010.0);

        let mx = eval_mixed_length_calc("max(20%, 100px)", &c, 16.0).unwrap();
        assert_eq!(mx.evaluate(1000.0), 200.0);
        assert_eq!(mx.evaluate(300.0), 100.0);

        let abs_calc =
            eval_mixed_length_calc("calc(abs(50% - 100px) + 10px)", &c, 16.0).unwrap();
        assert_eq!(abs_calc.evaluate(1000.0), 410.0);
        assert_eq!(abs_calc.evaluate(100.0), 60.0);

        // Serialized general expressions round-trip through the parser.
        let css = nested.to_css_string();
        let reparsed = eval_mixed_length_calc(&css, &c, 16.0).unwrap();
        assert_eq!(reparsed, nested, "round-trip via {css}");
    }

    #[test]
    fn values4_math_functions_evaluate() {
        let c = ctx(1920.0, 1080.0, 16.0);
        let ev = |s: &str| eval_css_math_in_str(s, &c, 20.0);
        // abs/sign/round/mod/rem
        assert_eq!(ev("calc(abs(-10px) + 5px)"), "15px");
        assert_eq!(ev("calc(sign(-5) * 10px)"), "-10px");
        assert_eq!(ev("calc(sign(0) * 10px)"), "0px");
        assert_eq!(ev("round(10.4px, 2px)"), "10px");
        assert_eq!(ev("round(up, 10.1px, 2px)"), "12px");
        assert_eq!(ev("round(down, 10.9px, 2px)"), "10px");
        assert_eq!(ev("round(to-zero, -10.9px, 2px)"), "-10px");
        assert_eq!(ev("round(-3px, 2px)"), "-2px"); // nearest tie toward +inf
        assert_eq!(ev("round(10.6px)"), "11px");
        assert_eq!(ev("mod(-10px, 3px)"), "2px");
        assert_eq!(ev("mod(10px, -3px)"), "-2px");
        assert_eq!(ev("rem(-10px, 3px)"), "-1px");
        assert_eq!(ev("rem(10px, -3px)"), "1px");
        // exponential family
        assert_eq!(ev("pow(2, 3)"), "8");
        assert_eq!(ev("pow(4px, 0.5)"), "2px");
        assert_eq!(ev("sqrt(16px)"), "4px");
        assert_eq!(ev("hypot(3px, 4px)"), "5px");
        assert_eq!(ev("hypot(3, 4, 12)"), "13");
        assert_eq!(ev("log(100, 10)"), "2");
        assert_eq!(ev("log(exp(1))"), "1");
        assert_eq!(ev("exp(0)"), "1");
        assert_eq!(ev("exp(1)"), "2.718");
        // trigonometric (deg/rad/grad/turn or bare radians)
        assert_eq!(ev("sin(90deg)"), "1");
        assert_eq!(ev("cos(0deg)"), "1");
        assert_eq!(ev("tan(45deg)"), "1");
        assert_eq!(ev("sin(0)"), "0");
        assert_eq!(ev("sin(0.25turn)"), "1");
        assert_eq!(ev("asin(1)"), "90deg");
        assert_eq!(ev("acos(1)"), "0deg");
        assert_eq!(ev("atan(1)"), "45deg");
        assert_eq!(ev("atan2(1, 1)"), "45deg");
        assert_eq!(ev("atan2(0, -1)"), "180deg");
        // constants + units
        assert_eq!(ev("calc(pi * 10px)"), "31.416px");
        assert_eq!(ev("calc(e * 10px)"), "27.183px");
        assert_eq!(ev("calc(1in + 1cm)"), "133.795px");
        assert_eq!(ev("calc(1pt + 1pc)"), "17.333px");
        assert_eq!(ev("calc(10ch + 10ex)"), "200px");
        assert_eq!(ev("calc(1e2px + 1px)"), "101px");
        // Default lh = 1.2 * em_base (20), rlh = 1.2 * root (16).
        assert_eq!(ev("calc(1lh)"), "24px");
        assert_eq!(ev("calc(1rlh)"), "19.2px");
        // Explicit line-height context wins over the defaults.
        let c2 = ctx(800.0, 600.0, 16.0)
            .with_line_height_px(Some(30.0))
            .with_root_line_height_px(Some(50.0));
        assert_eq!(eval_css_math_in_str("calc(1lh + 1rlh)", &c2, 20.0), "80px");
    }

    #[test]
    fn values4_math_never_produces_non_finite() {
        let c = ctx(1920.0, 1080.0, 16.0);
        for bad in [
            "calc(asin(2) * 10px)",
            "calc(acos(-2) * 10px)",
            "calc(sqrt(-1px) * 10px)",
            "calc(log(0) * 10px)",
            "calc(log(10, 1) * 10px)",
            "pow(10, 1000)",
            "calc(exp(100) * 1px)",
            "mod(10px, 0px)",
            "rem(10px, 0px)",
            "round(10px, 0px)",
            "calc(10px / 0)",
        ] {
            assert_eq!(
                eval_mixed_length_calc(bad, &c, 16.0),
                None,
                "{bad} must not reach layout as a length"
            );
            let out = eval_css_math_in_str(bad, &c, 16.0);
            assert!(!out.contains("NaN") && !out.contains("inf"), "{bad} -> {out}");
            assert_eq!(out, bad, "{bad} stays unresolved verbatim");
        }
    }
}

#[cfg(test)]
mod runtime_expr_tests {
    use super::*;
    use crate::runtime_ctx::{BoundsLookup, ElementBounds, FrameClock};

    struct MockBounds;
    impl BoundsLookup for MockBounds {
        fn get_bounds(&self, selector: &str, visual: bool) -> Option<ElementBounds> {
            match selector.trim_start_matches('#') {
                "card" => Some(if visual {
                    ElementBounds { x: 80.0, y: 20.0, width: 120.0, height: 60.0, local_x: 10.0, local_y: 20.0 }
                } else {
                    ElementBounds { x: 100.0, y: 50.0, width: 200.0, height: 100.0, local_x: 10.0, local_y: 20.0 }
                }),
                _ => None,
            }
        }
        fn self_bounds(&self) -> Option<ElementBounds> { None }
        fn parent_bounds(&self) -> Option<ElementBounds> { None }
    }

    fn clock() -> FrameClock {
        FrameClock {
            time: 0.5, frame: 15, dt: 1.0 / 30.0, progress: 0.25, duration: 2.0,
            scene_time: 1.5, scene_frame: 45, scene_duration: 4.0,
            global_time: 2.5, global_frame: 75, total_duration: 10.0,
            total_frames: 300, fps: 30.0,
        }
    }

    #[test]
    fn contains_deferred_detects_el_helpers() {
        assert!(contains_deferred_css_fn("el(\"card\", \"right\")"));
        assert!(contains_deferred_css_fn("calc(el('card', 'width') * 0.5)"));
        assert!(contains_deferred_css_fn("var(--j2v-time)"));
        assert!(!contains_deferred_css_fn("12px"));
    }

    #[test]
    fn clock_vars_and_el_substitute_and_fold() {
        let ctx = StyleContext::new(1920.0, 1080.0, 16.0);
        let c = clock();
        let b = MockBounds;
        assert_eq!(
            resolve_runtime_css_expr("var(--j2v-time)", Some(&c), Some(&b), &ctx, 16.0).as_deref(),
            Some("2.5")
        );
        assert_eq!(
            resolve_runtime_css_expr("var(--j2v-node-time)", Some(&c), Some(&b), &ctx, 16.0).as_deref(),
            Some("0.5")
        );
        assert_eq!(
            resolve_runtime_css_expr("calc(var(--j2v-time) * 100px)", Some(&c), Some(&b), &ctx, 16.0).as_deref(),
            Some("250px")
        );
        assert_eq!(
            resolve_runtime_css_expr("translateX(calc(el('card', 'right') + 20px))", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("translateX(320px)")
        );
        assert_eq!(
            resolve_runtime_css_expr("el(\"card\", \"left\")", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("100px")
        );
        assert_eq!(
            resolve_runtime_css_expr("el-visual('#card', 'left')", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("80px")
        );
        // Missing target with fallback.
        assert_eq!(
            resolve_runtime_css_expr("calc(el('missing', 'width', 40) + 1px)", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("41px")
        );
        // Missing target without fallback is unresolvable.
        assert_eq!(resolve_runtime_css_expr("el('missing', 'width')", None, Some(&b), &ctx, 16.0), None);
        // Unitless property context.
        assert_eq!(
            resolve_runtime_css_expr_with_prop("el('card', 'width')", None, Some(&b), &ctx, 16.0, Some("opacity")).as_deref(),
            Some("200")
        );
        assert_eq!(
            resolve_runtime_css_expr("scale(el('card', 'width'))", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("scale(200)")
        );
        // Static custom property preservation helper keeps time vars.
        let mut vars = BTreeMap::new();
        vars.insert("--gap".to_string(), "8px".to_string());
        assert_eq!(
            resolve_css_vars_preserving_time("calc(var(--gap) + var(--j2v-time))", &vars).as_deref(),
            Some("calc(8px + var(--j2v-time))")
        );
        // `scale(calc(el(...)))` preserves unitless formatting through math wrappers.
        assert_eq!(
            resolve_runtime_css_expr("scale(calc(el('card', 'width') / 100))", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("scale(2)")
        );
        // Fallback on built-in time var when clock is unavailable.
        assert_eq!(
            resolve_runtime_css_expr("var(--j2v-time, 1.5)", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("1.5")
        );
        // Compiled expression reuses parsed parts cleanly.
        let compiled = compile_runtime_css_expr("translateX(calc(el('card', 'right') + 20px))", Some("transform"))
            .expect("compiles");
        assert!(compiled.has_el && !compiled.has_time);
        assert_eq!(
            compiled.evaluate(None, Some(&b), &ctx, 16.0).as_deref(),
            Some("translateX(320px)")
        );
        // Individual `scale` CSS property formats el() unitlessly.
        assert_eq!(
            resolve_runtime_css_expr_with_prop("calc(el('card', 'width') / 100)", None, Some(&b), &ctx, 16.0, Some("scale")).as_deref(),
            Some("2")
        );
        // Nested runtime fallback inside el(...) evaluates cleanly.
        assert_eq!(
            resolve_runtime_css_expr("el('missing', 'width', el('card', 'width'))", None, Some(&b), &ctx, 16.0).as_deref(),
            Some("200px")
        );
        let nested_time = compile_runtime_css_expr("el('missing', 'width', calc(var(--j2v-time) * 10px))", Some("left"))
            .expect("compiles");
        assert!(nested_time.has_el && nested_time.has_time);
        assert_eq!(
            nested_time.evaluate(Some(&c), Some(&b), &ctx, 16.0).as_deref(),
            Some("25px")
        );
        // Integer style fields accept baked numeric strings.
        let patched: crate::style::Style =
            serde_json::from_value(serde_json::json!({ "zIndex": "7", "order": "-2" }))
                .expect("integer string patches deserialize");
        assert_eq!(patched.z_index, Some(7));
        assert_eq!(patched.order, Some(-2));
    }
}
