use crate::style::{GridPlacementValue, Style};
use crate::values::{parse_length_token, BoxEdges, Color, LengthPercentage, LengthPercentageAuto};

pub fn deserialize_style_opt<'de, D>(deserializer: D) -> Result<Option<Style>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Object(map)) => {
            let mut custom_props = std::collections::BTreeMap::new();
            let mut raw_decls = std::collections::BTreeMap::new();
            let mut keyword_decls: Vec<(String, crate::style::CssWideKeyword)> = Vec::new();
            let mut logical_decls: Vec<(String, String)> = Vec::new();
            let mut shorthand_decls: Vec<(String, String)> = Vec::new();
            let mut clean_map = serde_json::Map::with_capacity(map.len());
            for (k, v) in map {
                let key = k.trim().to_string();
                if key.starts_with("--") {
                    if let Some(s) = v.as_str() {
                        custom_props.insert(key, s.trim().to_string());
                    } else if v.is_number() || v.is_boolean() {
                        custom_props.insert(key, v.to_string());
                    }
                    continue;
                }
                let nk = norm_key(&key);
                let logical = is_direction_dependent_logical_key(&nk)
                    || is_direction_independent_logical_key(&nk);
                if let Some(s) = v.as_str() {
                    if crate::css_math::contains_deferred_css_fn(s)
                        || crate::values::contains_currentcolor(s)
                        || (norm_key(&key) == "outlinecolor" && s.trim().eq_ignore_ascii_case("auto"))
                    {
                        raw_decls.insert(key, s.trim().to_string());
                        continue;
                    }
                    if logical {
                        // No typed `Style` field exists for logical names;
                        // expand (independent) or defer (dependent) below.
                        logical_decls.push((key, s.trim().to_string()));
                        continue;
                    }
                    // Shorthand names have no single typed field; expand
                    // into longhands after the typed parse (like logical).
                    let raw_norm = key.to_ascii_lowercase().replace(['-', '_'], "");
                    if matches!(
                        raw_norm.as_str(),
                        "flexflow"
                            | "placecontent"
                            | "placeitems"
                            | "placeself"
                            | "gridtemplate"
                            | "grid"
                            | "overflowinline"
                            | "overflowblock"
                            | "container"
                            | "wordwrap"
                    ) {
                        shorthand_decls.push((key, s.trim().to_string()));
                        continue;
                    }
                } else if logical && (v.is_number() || v.is_boolean()) {
                    logical_decls.push((key, v.to_string()));
                    continue;
                }
                // CSS-wide keywords (`"color": "inherit"`, `"all": "unset"`)
                // would fail typed serde parsing; capture them separately.
                // Logical keys were handled above so their keyword tokens
                // still expand/defer to physical properties later.
                if let Some(s) = v.as_str() {
                    if let Some(kw) = crate::style::parse_css_wide_keyword(s) {
                        keyword_decls.push((key.clone(), kw));
                        continue;
                    }
                }
                clean_map.insert(key, v);
            }
            let mut style: Style =
                serde_json::from_value(serde_json::Value::Object(clean_map)).map_err(D::Error::custom)?;
            style.custom_properties.extend(custom_props);
            style.raw_css_decls.extend(raw_decls);
            for (k, val) in logical_decls {
                apply_declaration(&mut style, &k, &val);
            }
            for (k, val) in shorthand_decls {
                apply_declaration(&mut style, &k, &val);
            }
            for (k, kw) in keyword_decls {
                style.css_keywords.insert(norm_key(&k), kw);
            }
            if style.is_empty() {
                Ok(None)
            } else {
                Ok(Some(style))
            }
        }
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            // Reactive / template placeholders are hoisted by j2v-template;
            // never fail typed parsing on them.
            if trimmed.contains("={{") || trimmed.contains("${") {
                // If the whole string is a single placeholder, keep it empty;
                // per-declaration placeholders are skipped inside the parser.
                if trimmed.starts_with("={{") || trimmed.starts_with("${") {
                    return Ok(None);
                }
            }
            let style = parse_inline_style_str(trimmed).map_err(D::Error::custom)?;
            if style.is_empty() {
                Ok(None)
            } else {
                Ok(Some(style))
            }
        }
        Some(other) => Err(D::Error::custom(format!(
            "style must be an object or CSS declaration string, got {}",
            other
        ))),
    }
}

/// Parse a CSS declaration string (`"display: flex; gap: 16px; color: #fff"`)
/// into a typed [`Style`]. Used for dual inline style format.
///
/// - Property names accept kebab-case (`font-size`), camelCase (`fontSize`),
///   and snake_case.
/// - Unknown properties are ignored (stylesheet/validator surfaces them).
/// - `={{ ... }}`, `${...}` values are skipped (hoisted elsewhere);
///   `var(--...)`/math values are deferred into `raw_css_decls`, `--*` into
///   `custom_properties`, both resolved in the computed-style pass.
/// - Spec-compliant shorthand decomposition for `border`/`outline`/`box-shadow`/
///   `background` is refined later by `j2v-css`; this parser covers the common
///   single-value + `width style color` forms so `j2v-types` stays lean.
pub fn parse_inline_style_str(s: &str) -> Result<Style, String> {
    let mut style = Style::default();
    for decl in split_declarations(s) {
        let decl = decl.trim();
        if decl.is_empty() {
            continue;
        }
        let (name, value) = match split_declaration(decl) {
            Some(v) => v,
            None => continue,
        };
        let name = name.trim();
        let value = value.trim();
        if name.is_empty() || value.is_empty() {
            continue;
        }
        if name.starts_with("--") {
            if !value.contains("={{") && !value.contains("${") {
                style.custom_properties.insert(name.to_string(), value.to_string());
            }
            continue;
        }
        // Skip reactive / template placeholders.
        if value.contains("={{") || value.contains("${") {
            continue;
        }
        if crate::css_math::contains_deferred_css_fn(value) {
            style.css_keywords.remove(&norm_key(name));
            style.raw_css_decls.insert(name.to_string(), value.to_string());
            continue;
        }
        apply_declaration(&mut style, name, value);
    }
    Ok(style)
}

pub(crate) fn split_declarations(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    let mut start = 0usize;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            if c == '(' {
                depth += 1;
            } else if c == ')' && depth > 0 {
                depth -= 1;
            } else if c == ';' && depth == 0 {
                out.push(&s[start..i]);
                start = i + 1;
            }
        }
        i += 1;
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

pub(crate) fn split_declaration(decl: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut in_single = false;
    let mut in_double = false;
    for (idx, c) in decl.char_indices() {
        if c == '\'' && !in_double {
            in_single = !in_single;
        } else if c == '"' && !in_single {
            in_double = !in_double;
        } else if !in_single && !in_double {
            if c == '(' {
                depth += 1;
            } else if c == ')' && depth > 0 {
                depth -= 1;
            } else if c == ':' && depth == 0 {
                return Some((&decl[..idx], &decl[idx + 1..]));
            }
        }
    }
    None
}

pub(crate) fn norm_key(name: &str) -> String {
    let raw = name.trim().to_lowercase().replace(['-', '_'], "");
    match raw.as_str() {
        "webkittextstroke" => "textstroke".to_string(),
        "webkittextstrokewidth" => "textstrokewidth".to_string(),
        "webkittextstrokecolor" => "textstrokecolor".to_string(),
        // Legacy/physical aliases fold onto their canonical longhand so
        // keywords, raw decls, and typed arbitration share one key.
        "wordwrap" => "overflowwrap".to_string(),
        "overflowinline" => "overflowx".to_string(),
        "overflowblock" => "overflowy".to_string(),
        // `font-width` is a CSS Fonts 4 alias of `font-stretch`.
        "fontwidth" => "fontstretch".to_string(),
        _ => raw,
    }
}

/// Splits a CSS value into top-level whitespace-separated tokens, keeping
/// parenthesized groups (`calc(100% - 48px)`) and quoted strings intact.
pub(crate) fn split_css_tokens(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_s = false;
    let mut in_d = false;
    for ch in s.chars() {
        if ch == '\'' && !in_d {
            in_s = !in_s;
            cur.push(ch);
        } else if ch == '"' && !in_s {
            in_d = !in_d;
            cur.push(ch);
        } else if !in_s && !in_d {
            if ch == '(' {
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
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Direction-dependent logical properties (normalized keys): their physical
/// side depends on the inherited `direction`, so they are deferred into
/// `raw_css_decls` at parse time and rewritten in `computed.rs`.
pub fn is_direction_dependent_logical_key(norm: &str) -> bool {
    matches!(
        norm,
        "insetinline"
            | "insetinlinestart"
            | "insetinlineend"
            | "margininline"
            | "margininlinestart"
            | "margininlineend"
            | "paddinginline"
            | "paddinginlinestart"
            | "paddinginlineend"
            | "borderinline"
            | "borderinlinestart"
            | "borderinlineend"
            | "borderinlinewidth"
            | "borderinlinestartwidth"
            | "borderinlineendwidth"
            | "borderinlinestyle"
            | "borderinlinestartstyle"
            | "borderinlineendstyle"
            | "borderinlinecolor"
            | "borderinlinestartcolor"
            | "borderinlineendcolor"
            | "borderstartstartradius"
            | "borderstartendradius"
            | "borderendstartradius"
            | "borderendendradius"
    )
}

/// Direction-independent logical properties (normalized keys): identical in
/// LTR and RTL, expanded to physical properties at parse time.
pub fn is_direction_independent_logical_key(norm: &str) -> bool {
    matches!(
        norm,
        "inlinesize"
            | "mininlinesize"
            | "maxinlinesize"
            | "blocksize"
            | "minblocksize"
            | "maxblocksize"
            | "inset"
            | "insetblock"
            | "insetblockstart"
            | "insetblockend"
            | "marginblock"
            | "marginblockstart"
            | "marginblockend"
            | "paddingblock"
            | "paddingblockstart"
            | "paddingblockend"
            | "borderblock"
            | "borderblockstart"
            | "borderblockend"
            | "borderblockwidth"
            | "borderblockstartwidth"
            | "borderblockendwidth"
            | "borderblockstyle"
            | "borderblockstartstyle"
            | "borderblockendstyle"
            | "borderblockcolor"
            | "borderblockstartcolor"
            | "borderblockendcolor"
    )
}

/// True for any CSS logical property name (kebab-case, camelCase, or
/// snake_case). Used by `j2v-css` to avoid warning diagnostics on them.
pub fn is_logical_property_name(name: &str) -> bool {
    let key = norm_key(name);
    is_direction_dependent_logical_key(&key) || is_direction_independent_logical_key(&key)
}

/// Expands one logical declaration into physical `(property, value)` pairs.
/// `norm` is the normalized property name; `is_rtl` selects the inline axis
/// mapping. Returns `None` for non-logical properties or empty values.
pub fn expand_logical_declaration(
    norm: &str,
    value: &str,
    is_rtl: bool,
) -> Option<Vec<(String, String)>> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let tokens = split_css_tokens(trimmed);
    if tokens.is_empty() {
        return None;
    }
    let tok = |i: usize| tokens.get(i).cloned().unwrap_or_default();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    // `start`/`end` along the inline axis for the given writing direction.
    let (istart, iend) = if is_rtl {
        ("right", "left")
    } else {
        ("left", "right")
    };
    // 1-or-2 value axis shorthand: one value sets both sides.
    let axis = |tokens: &[String], start: &str, end: &str| -> Vec<(String, String)> {
        match tokens.len() {
            0 => Vec::new(),
            1 => vec![pair(start, &tokens[0]), pair(end, &tokens[0])],
            _ => vec![pair(start, &tokens[0]), pair(end, &tokens[1])],
        }
    };
    let one = |prop: &str| vec![pair(prop, &tok(0))];
    let whole = |prop: &str| vec![pair(prop, trimmed)];
    let out: Vec<(String, String)> = match norm {
        "inlinesize" => one("width"),
        "mininlinesize" => one("min-width"),
        "maxinlinesize" => one("max-width"),
        "blocksize" => one("height"),
        "minblocksize" => one("min-height"),
        "maxblocksize" => one("max-height"),
        "inset" => {
            let (t, r, b, l) = match tokens.len() {
                1 => (tok(0), tok(0), tok(0), tok(0)),
                2 => (tok(0), tok(1), tok(0), tok(1)),
                3 => (tok(0), tok(1), tok(2), tok(1)),
                _ => (tok(0), tok(1), tok(2), tok(3)),
            };
            vec![
                pair("top", &t),
                pair("right", &r),
                pair("bottom", &b),
                pair("left", &l),
            ]
        }
        "insetblock" => axis(&tokens, "top", "bottom"),
        "insetblockstart" => one("top"),
        "insetblockend" => one("bottom"),
        "insetinline" => axis(&tokens, istart, iend),
        "insetinlinestart" => one(istart),
        "insetinlineend" => one(iend),
        "marginblock" => axis(&tokens, "margin-top", "margin-bottom"),
        "marginblockstart" => one("margin-top"),
        "marginblockend" => one("margin-bottom"),
        "margininline" => {
            let (a, b) = if is_rtl {
                ("margin-right", "margin-left")
            } else {
                ("margin-left", "margin-right")
            };
            axis(&tokens, a, b)
        }
        "margininlinestart" => one(if is_rtl { "margin-right" } else { "margin-left" }),
        "margininlineend" => one(if is_rtl { "margin-left" } else { "margin-right" }),
        "paddingblock" => axis(&tokens, "padding-top", "padding-bottom"),
        "paddingblockstart" => one("padding-top"),
        "paddingblockend" => one("padding-bottom"),
        "paddinginline" => {
            let (a, b) = if is_rtl {
                ("padding-right", "padding-left")
            } else {
                ("padding-left", "padding-right")
            };
            axis(&tokens, a, b)
        }
        "paddinginlinestart" => one(if is_rtl { "padding-right" } else { "padding-left" }),
        "paddinginlineend" => one(if is_rtl { "padding-left" } else { "padding-right" }),
        "borderblock" => {
            let mut v = whole("border-top");
            v.push(pair("border-bottom", trimmed));
            v
        }
        "borderblockstart" => whole("border-top"),
        "borderblockend" => whole("border-bottom"),
        "borderinline" => {
            let mut v = whole(&format!("border-{istart}"));
            v.push(pair(&format!("border-{iend}"), trimmed));
            v
        }
        "borderinlinestart" => whole(&format!("border-{istart}")),
        "borderinlineend" => whole(&format!("border-{iend}")),
        "borderblockwidth" => axis(&tokens, "border-top-width", "border-bottom-width"),
        "borderblockstartwidth" => one("border-top-width"),
        "borderblockendwidth" => one("border-bottom-width"),
        "borderinlinewidth" => axis(
            &tokens,
            &format!("border-{istart}-width"),
            &format!("border-{iend}-width"),
        ),
        "borderinlinestartwidth" => one(&format!("border-{istart}-width")),
        "borderinlineendwidth" => one(&format!("border-{iend}-width")),
        "borderblockstyle" => axis(&tokens, "border-top-style", "border-bottom-style"),
        "borderblockstartstyle" => one("border-top-style"),
        "borderblockendstyle" => one("border-bottom-style"),
        "borderinlinestyle" => axis(
            &tokens,
            &format!("border-{istart}-style"),
            &format!("border-{iend}-style"),
        ),
        "borderinlinestartstyle" => one(&format!("border-{istart}-style")),
        "borderinlineendstyle" => one(&format!("border-{iend}-style")),
        "borderblockcolor" => axis(&tokens, "border-top-color", "border-bottom-color"),
        "borderblockstartcolor" => one("border-top-color"),
        "borderblockendcolor" => one("border-bottom-color"),
        "borderinlinecolor" => axis(
            &tokens,
            &format!("border-{istart}-color"),
            &format!("border-{iend}-color"),
        ),
        "borderinlinestartcolor" => one(&format!("border-{istart}-color")),
        "borderinlineendcolor" => one(&format!("border-{iend}-color")),
        "borderstartstartradius" => one(&format!("border-top-{istart}-radius")),
        "borderstartendradius" => one(&format!("border-top-{iend}-radius")),
        "borderendstartradius" => one(&format!("border-bottom-{istart}-radius")),
        "borderendendradius" => one(&format!("border-bottom-{iend}-radius")),
        _ => return None,
    };
    Some(out)
}

fn parse_lp(value: &str) -> Option<LengthPercentage> {
    // Take first token for shorthands like "10px 20px" when a single length expected.
    let trimmed = value.trim();
    let lower = trimmed.to_ascii_lowercase();
    let token = if lower.starts_with("calc(")
        || lower.starts_with("min(")
        || lower.starts_with("max(")
        || lower.starts_with("clamp(")
    {
        trimmed
    } else {
        trimmed.split_whitespace().next().unwrap_or(trimmed)
    };
    parse_length_token(token).ok()
}

fn parse_lpa(value: &str) -> Option<LengthPercentageAuto> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(LengthPercentageAuto::Auto);
    }
    parse_lp(t).map(|lp| match lp {
        LengthPercentage::Points(p) => LengthPercentageAuto::Points(p),
        LengthPercentage::Percent(p) => LengthPercentageAuto::Percent(p),
        LengthPercentage::Relative(r) => LengthPercentageAuto::Relative(r),
        LengthPercentage::Calc(c) => LengthPercentageAuto::Calc(c),
    })
}

fn lp_is_negative(lp: &LengthPercentage) -> bool {
    match lp {
        LengthPercentage::Points(p) => *p < 0.0,
        LengthPercentage::Percent(p) => *p < 0.0,
        LengthPercentage::Relative(r) => r.value < 0.0,
        // `calc()` results clamp at computed-value time, not parse time.
        LengthPercentage::Calc(_) => false,
    }
}

/// Strict single-length parse for declaration strings: exactly one token,
/// no negative literal (unless `allow_negative`), and no unitless nonzero
/// number (unless `allow_unitless`) — the CSS grammar for lengths (unitless
/// `0` stays valid). JSON numeric forms never pass through here.
fn parse_lp_strict(
    value: &str,
    allow_negative: bool,
    allow_unitless: bool,
) -> Option<LengthPercentage> {
    let tokens = split_css_tokens(value.trim());
    if tokens.len() != 1 {
        return None;
    }
    let token = &tokens[0];
    // Plain-number tokens must be valid CSS numbers (`1.` / `2e3.4` are not).
    let numeric_candidate = !token.is_empty()
        && token
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        && token.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '.' || c == '+' || c == '-');
    if numeric_candidate && parse_css_number(token).is_none() {
        return None;
    }
    if !allow_unitless {
        if let Ok(n) = token.parse::<f32>() {
            if n != 0.0 {
                return None;
            }
        }
    }
    let lp = parse_length_token(token).ok()?;
    if !allow_negative && lp_is_negative(&lp) {
        return None;
    }
    Some(lp)
}

fn lp_to_lpa(lp: LengthPercentage) -> LengthPercentageAuto {
    match lp {
        LengthPercentage::Points(p) => LengthPercentageAuto::Points(p),
        LengthPercentage::Percent(p) => LengthPercentageAuto::Percent(p),
        LengthPercentage::Relative(r) => LengthPercentageAuto::Relative(r),
        LengthPercentage::Calc(c) => LengthPercentageAuto::Calc(c),
    }
}

enum SizingOutcome {
    Typed(LengthPercentageAuto),
    /// Intrinsic sizing keyword (`min-content`, `fit-content(10px)`, …) with
    /// no typed representation: recorded as a raw declaration, which the
    /// computed pass leaves in place and layout reads as `auto`/`none`.
    Keyword(String),
    Invalid,
}

/// Parses a `width`/`height`/`min-*`/`max-*`/`flex-basis` declaration-string
/// value. `stretch`/`min-content`/`max-content`/`fit-content`(+arg) are
/// valid for every sizing property; `none` only for `max-*`; `content`
/// and `stretch(arg)` only for `flex-basis`.
fn parse_sizing_value(
    value: &str,
    allow_auto: bool,
    allow_none: bool,
    allow_content: bool,
    allow_stretch_fn: bool,
) -> SizingOutcome {
    let t = value.trim();
    let lower = t.to_ascii_lowercase();
    if lower == "auto" {
        return if allow_auto {
            SizingOutcome::Typed(LengthPercentageAuto::Auto)
        } else {
            SizingOutcome::Invalid
        };
    }
    if matches!(lower.as_str(), "min-content" | "max-content" | "fit-content" | "stretch")
        || (allow_none && lower == "none")
        || (allow_content && lower == "content")
    {
        return SizingOutcome::Keyword(lower);
    }
    for fname in ["fit-content(", "stretch("] {
        if lower.starts_with(fname) && lower.ends_with(')') {
            if fname == "stretch(" && !allow_stretch_fn {
                return SizingOutcome::Invalid;
            }
            let inner = &t[fname.len()..t.len() - 1];
            return match parse_lp_strict(inner, false, false) {
                Some(_) => SizingOutcome::Keyword(t.to_string()),
                None => SizingOutcome::Invalid,
            };
        }
    }
    match parse_lp_strict(t, false, false) {
        Some(lp) => SizingOutcome::Typed(lp_to_lpa(lp)),
        None => SizingOutcome::Invalid,
    }
}

/// Applies a [`SizingOutcome`] to `slot`, keeping a same-property raw
/// declaration in sync (typed supersedes raw and vice versa).
fn apply_sizing_outcome(
    slot: &mut Option<LengthPercentageAuto>,
    raw_decls: &mut std::collections::BTreeMap<String, String>,
    name: &str,
    outcome: SizingOutcome,
) {
    let nk = norm_key(name);
    match outcome {
        SizingOutcome::Typed(v) => {
            *slot = Some(v);
            raw_decls.retain(|k, _| norm_key(k) != nk);
        }
        SizingOutcome::Keyword(kw) => {
            *slot = None;
            raw_decls.insert(name.trim().to_string(), kw);
        }
        SizingOutcome::Invalid => {
            *slot = None;
            raw_decls.retain(|k, _| norm_key(k) != nk);
        }
    }
}

/// Parses the `padding` shorthand (1–4 non-negative lengths); `None` on
/// any invalid token (negative, unitless nonzero, `auto`, >4 values).
fn parse_padding_shorthand(value: &str) -> Option<BoxEdges> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 4 {
        return None;
    }
    let mut parts = Vec::with_capacity(tokens.len());
    for tok in &tokens {
        parts.push(parse_lp_strict(tok, false, false)?);
    }
    let (top, right, bottom, left) = match parts.len() {
        1 => (parts[0].clone(), parts[0].clone(), parts[0].clone(), parts[0].clone()),
        2 => (parts[0].clone(), parts[1].clone(), parts[0].clone(), parts[1].clone()),
        3 => (parts[0].clone(), parts[1].clone(), parts[2].clone(), parts[1].clone()),
        _ => (parts[0].clone(), parts[1].clone(), parts[2].clone(), parts[3].clone()),
    };
    Some(BoxEdges { top, right, bottom, left })
}

/// Applies a `gap`/`grid-gap` shorthand or a single `row-gap`/`column-gap`
/// longhand. `normal` has no typed length representation, so any value
/// containing it is recorded verbatim in `raw_css_decls` (the computed pass
/// leaves it in place; layout falls back to a zero gap for that axis).
fn apply_gap_declaration(style: &mut Style, name: &str, value: &str) {
    let nk = norm_key(name);
    let is_shorthand = matches!(nk.as_str(), "gap" | "gridgap");
    let tokens = split_css_tokens(value.trim());
    let max_tokens = if is_shorthand { 2 } else { 1 };
    let invalid = tokens.is_empty() || tokens.len() > max_tokens;
    let mut lengths: Vec<LengthPercentage> = Vec::new();
    let mut has_normal = false;
    let mut valid = !invalid;
    if valid {
        for tok in &tokens {
            if tok.eq_ignore_ascii_case("normal") {
                has_normal = true;
            } else {
                match parse_lp_strict(tok, false, false) {
                    Some(lp) => lengths.push(lp),
                    None => {
                        valid = false;
                        break;
                    }
                }
            }
        }
    }
    let clear_shorthand = |style: &mut Style| {
        if nk == "gap" {
            style.gap = None;
            style.row_gap = None;
            style.column_gap = None;
        } else if nk == "gridgap" {
            style.grid_gap = None;
            style.grid_row_gap = None;
            style.grid_column_gap = None;
        }
    };
    if !valid {
        match nk.as_str() {
            "rowgap" => style.row_gap = None,
            "columngap" => style.column_gap = None,
            "gridrowgap" => style.grid_row_gap = None,
            "gridcolumngap" => style.grid_column_gap = None,
            _ => clear_shorthand(style),
        }
        style.raw_css_decls.retain(|k, _| norm_key(k) != nk);
        return;
    }
    if has_normal {
        clear_shorthand(style);
        if !is_shorthand {
            match nk.as_str() {
                "rowgap" => style.row_gap = None,
                "columngap" => style.column_gap = None,
                "gridrowgap" => style.grid_row_gap = None,
                _ => style.grid_column_gap = None,
            }
        }
        let normalized = if tokens.len() == 2
            && tokens[0].eq_ignore_ascii_case(&tokens[1])
        {
            tokens[0].to_ascii_lowercase()
        } else {
            tokens.join(" ")
        };
        style
            .raw_css_decls
            .insert(name.trim().to_string(), normalized);
        return;
    }
    style.raw_css_decls.retain(|k, _| norm_key(k) != nk);
    match nk.as_str() {
        "gap" => {
            if lengths.len() == 1 {
                style.gap = Some(lengths[0].clone());
                style.row_gap = None;
                style.column_gap = None;
            } else {
                style.gap = None;
                style.row_gap = Some(lengths[0].clone());
                style.column_gap = Some(lengths[1].clone());
            }
        }
        "gridgap" => {
            if lengths.len() == 1 {
                style.grid_gap = Some(lengths[0].clone());
                style.grid_row_gap = None;
                style.grid_column_gap = None;
            } else {
                // `gridGap` stays set (first value) so the shorthand field
                // is recorded; row/column longhands carry the full pair.
                style.grid_gap = Some(lengths[0].clone());
                style.grid_row_gap = Some(lengths[0].clone());
                style.grid_column_gap = Some(lengths[1].clone());
            }
        }
        "rowgap" => style.row_gap = lengths.into_iter().next(),
        "columngap" => style.column_gap = lengths.into_iter().next(),
        "gridrowgap" => style.grid_row_gap = lengths.into_iter().next(),
        _ => style.grid_column_gap = lengths.into_iter().next(),
    }
}

/// Applies a length property that also accepts the `normal` keyword
/// (`line-height`, `letter-spacing`, `word-spacing`): `normal` is recorded
/// as a raw declaration; other values use the strict single-length parse.
fn apply_lp_or_normal(
    slot: &mut Option<LengthPercentage>,
    raw_decls: &mut std::collections::BTreeMap<String, String>,
    name: &str,
    value: &str,
    allow_negative: bool,
) {
    if value.trim().eq_ignore_ascii_case("normal") {
        *slot = None;
        raw_decls.insert(name.trim().to_string(), "normal".to_string());
        return;
    }
    *slot = parse_lp_strict(value, allow_negative, false);
    raw_decls.retain(|k, _| norm_key(k) != norm_key(name));
}

/// Strict CSS `<number>` token parse (`1`, `1.5`, `.5`, `1e3` valid;
/// `1.`, `2e3.4` invalid — Rust's `f32` parser accepts both, CSS does not).
fn parse_css_number(s: &str) -> Option<f32> {
    let t = s.trim();
    let bytes = t.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut int_digits = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
        int_digits += 1;
    }
    let mut frac_digits = 0usize;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            frac_digits += 1;
        }
        if int_digits > 0 && frac_digits == 0 {
            return None;
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return None;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = 0usize;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
            exp_digits += 1;
        }
        if exp_digits == 0 {
            return None;
        }
    }
    if i != bytes.len() {
        return None;
    }
    t.parse::<f32>().ok().filter(|n| n.is_finite())
}

/// Border-line-width token (`thin`/`medium`/`thick` or a non-negative
/// length without percentages).
fn parse_line_width_token(tok: &str) -> Option<LengthPercentage> {
    match tok.to_ascii_lowercase().as_str() {
        "thin" => Some(LengthPercentage::Points(1.0)),
        "medium" => Some(LengthPercentage::Points(3.0)),
        "thick" => Some(LengthPercentage::Points(5.0)),
        _ => match parse_lp_strict(tok, false, false)? {
            LengthPercentage::Percent(_) => None,
            lp => Some(lp),
        },
    }
}

/// `border-width` shorthand (1–4 line-width tokens); first token stored.
fn parse_border_width_shorthand(value: &str) -> Option<LengthPercentage> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 4 {
        return None;
    }
    let mut first = None;
    for tok in &tokens {
        let lp = parse_line_width_token(tok)?;
        if first.is_none() {
            first = Some(lp);
        }
    }
    first
}

/// Single line-width longhand (`border-top-width`, `outline-width`).
fn parse_single_line_width(value: &str) -> Option<LengthPercentage> {
    let tokens = split_css_tokens(value.trim());
    if tokens.len() != 1 {
        return None;
    }
    parse_line_width_token(&tokens[0])
}

/// One corner radius: horizontal value plus optional vertical value
/// (`border-bottom-left-radius: 50% 60px`, or the `/` side of the
/// shorthand). `None` vertical means "same as horizontal".
type CornerRadius = (LengthPercentage, Option<LengthPercentage>);

fn expand_corner_values(values: Vec<LengthPercentage>) -> Option<[LengthPercentage; 4]> {
    Some(match values.len() {
        1 => [
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
            values[0].clone(),
        ],
        2 => [
            values[0].clone(),
            values[1].clone(),
            values[0].clone(),
            values[1].clone(),
        ],
        3 => [
            values[0].clone(),
            values[1].clone(),
            values[2].clone(),
            values[1].clone(),
        ],
        4 => [values[0].clone(), values[1].clone(), values[2].clone(), values[3].clone()],
        _ => return None,
    })
}

/// `border-radius` shorthand: 1–4 horizontal lengths, optionally `/`
/// and 1–4 vertical lengths. Returns corners in TL, TR, BR, BL order.
/// Unitless non-zero and negative radii are rejected.
pub fn parse_border_radius_corners(value: &str) -> Option<[CornerRadius; 4]> {
    let mut sides: Vec<Vec<String>> = vec![Vec::new()];
    for tok in split_css_tokens(value.trim()) {
        if tok == "/" {
            sides.push(Vec::new());
        } else if tok.contains('/') && !tok.contains('(') {
            for (idx, part) in tok.split('/').enumerate() {
                if idx > 0 {
                    sides.push(Vec::new());
                }
                if !part.is_empty() {
                    sides.last_mut()?.push(part.to_string());
                }
            }
        } else {
            sides.last_mut()?.push(tok);
        }
    }
    if sides.len() > 2 || sides.iter().any(|s| s.is_empty() || s.len() > 4) {
        return None;
    }
    let mut parsed_sides: Vec<[LengthPercentage; 4]> = Vec::new();
    for side in &sides {
        let mut values = Vec::with_capacity(side.len());
        for tok in side {
            values.push(parse_lp_strict(tok, false, false)?);
        }
        parsed_sides.push(expand_corner_values(values)?);
    }
    let horiz = parsed_sides[0].clone();
    let corners = match parsed_sides.get(1) {
        Some(vert) => [
            (horiz[0].clone(), Some(vert[0].clone())),
            (horiz[1].clone(), Some(vert[1].clone())),
            (horiz[2].clone(), Some(vert[2].clone())),
            (horiz[3].clone(), Some(vert[3].clone())),
        ],
        None => [
            (horiz[0].clone(), None),
            (horiz[1].clone(), None),
            (horiz[2].clone(), None),
            (horiz[3].clone(), None),
        ],
    };
    Some(corners)
}

pub fn is_valid_border_radius_value(value: &str) -> bool {
    parse_border_radius_corners(value).is_some()
}

/// Corner radius longhand (1–2 lengths: horizontal vertical).
fn parse_corner_radius(value: &str) -> Option<CornerRadius> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let h = parse_lp_strict(&tokens[0], false, false)?;
    let v = match tokens.get(1) {
        Some(tok) => Some(parse_lp_strict(tok, false, false)?),
        None => None,
    };
    Some((h, v))
}

/// `flex` shorthand grammar validation (CSS Flexbox 1): `none`/`auto`,
/// or 1–3 components (grow/shrink numbers and at most one basis, in
/// either order). Plain negative numbers and unitless non-zero bases
/// are invalid; `calc()` components are classified by content.
pub fn is_valid_flex_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 3 {
        return false;
    }
    if tokens.len() == 1 {
        let t = tokens[0].to_ascii_lowercase();
        if matches!(t.as_str(), "none" | "auto") {
            return true;
        }
    }
    #[derive(PartialEq, Clone, Copy)]
    enum Kind {
        Num,
        Basis,
    }
    let classify = |tok: &str| -> Option<Kind> {
        let lower = tok.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "auto" | "content" | "min-content" | "max-content" | "fit-content" | "stretch"
        ) {
            return Some(Kind::Basis);
        }
        for fname in ["fit-content(", "stretch("] {
            if lower.starts_with(fname) && tok.ends_with(')') {
                let inner = &tok[fname.len()..tok.len() - 1];
                return if parse_lp_strict(inner, false, false).is_some() {
                    Some(Kind::Basis)
                } else {
                    None
                };
            }
        }
        let is_plain_number = parse_css_number(tok).is_some();
        if is_plain_number {
            // Lenient: plain negatives classify as numbers here (the
            // scanner's strict-original check rejects them in source
            // text; `lightningcss` may also serialize `calc(-1)` to
            // `-1`, which the computed pass clamps).
            return Some(Kind::Num);
        }
        if tok.trim_start().starts_with('-') && parse_lp_strict(tok, true, false).is_some() {
            return Some(Kind::Basis); // lenient, see above
        }
        let is_fn = ["calc(", "min(", "max(", "clamp("]
            .iter()
            .any(|f| lower.starts_with(f));
        if is_fn {
            // `sign(…)` returns a number regardless of its argument:
            // strip those subexpressions before the dimension check.
            let lower = {
                let mut cleaned = String::with_capacity(lower.len());
                let chars: Vec<char> = lower.chars().collect();
                let mut idx = 0usize;
                while idx < chars.len() {
                    let is_sign = chars[idx..]
                        .iter()
                        .take(5)
                        .collect::<String>()
                        .eq_ignore_ascii_case("sign(");
                    if is_sign {
                        let mut depth = 0i32;
                        while idx < chars.len() {
                            match chars[idx] {
                                '(' => depth += 1,
                                ')' => {
                                    depth -= 1;
                                    idx += 1;
                                    if depth == 0 {
                                        break;
                                    }
                                    continue;
                                }
                                _ => {}
                            }
                            idx += 1;
                        }
                        cleaned.push('0');
                    } else {
                        cleaned.push(chars[idx]);
                        idx += 1;
                    }
                }
                cleaned
            };
            // A math function carrying a length/percentage is a basis; a
            // purely numeric one is a grow/shrink factor. A dimension is
            // a letter/`%` immediately following a digit (function names
            // are never digit-prefixed).
            let mut chars = lower.chars().peekable();
            let mut has_dim = false;
            while let Some(c) = chars.next() {
                if c.is_ascii_digit() {
                    if let Some(&n) = chars.peek() {
                        if n.is_ascii_alphabetic() || n == '%' {
                            // Exclude the function names themselves: they
                            // are not preceded by a digit, so this is safe.
                            has_dim = true;
                        }
                    }
                }
            }
            return Some(if has_dim { Kind::Basis } else { Kind::Num });
        }
        if parse_lp_strict(tok, false, false).is_some() {
            return Some(Kind::Basis);
        }
        None
    };
    let mut kinds: Vec<Kind> = Vec::with_capacity(tokens.len());
    for tok in &tokens {
        kinds.push(match classify(tok) {
            Some(k) => k,
            None => return false,
        });
    }
    let nums = kinds.iter().filter(|k| **k == Kind::Num).count();
    let bases = kinds.iter().filter(|k| **k == Kind::Basis).count();
    match tokens.len() {
        1 => nums + bases == 1,
        2 => nums + bases == 2 && !(nums == 0 && bases == 2),
        3 => {
            // `<grow> <shrink> <basis>` or `<basis> <grow> <shrink>`;
            // a plain unitless `0` also serves as the trailing basis.
            (kinds[0] == Kind::Num
                && kinds[1] == Kind::Num
                && (kinds[2] == Kind::Basis
                    || tokens[2].trim().parse::<f64>().is_ok_and(|v| v == 0.0)))
                || (kinds[0] == Kind::Basis && kinds[1] == Kind::Num && kinds[2] == Kind::Num)
        }
        _ => false,
    }
}

/// Strict original-text check used by the `j2v-css` pre-strip scanner:
/// plain negative factors/bases in source text are invalid (negative
/// `calc()` factors are fine and clamp at computed time).
pub fn is_valid_flex_declaration_value(value: &str) -> bool {
    if !is_valid_flex_value(value) {
        return false;
    }
    for tok in split_css_tokens(value.trim()) {
        let t = tok.trim();
        if t.starts_with('-')
            && (parse_css_number(t).is_some() || parse_lp_strict(t, true, false).is_some())
        {
            return false;
        }
    }
    true
}

/// Strict positioning length: `auto` or a length/percentage with a
/// unit (unitless `0` stays valid). JSON numeric forms never use this.
fn parse_lpa_strict(value: &str) -> Option<LengthPercentageAuto> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(LengthPercentageAuto::Auto);
    }
    parse_lp_strict(t, true, false).map(lp_to_lpa)
}

/// `z-index` integer-math syntax: `calc()`/`clamp()`/`min()`/`max()`/
/// `round()` etc. over plain numbers, where `none` may appear only as
/// the whole first or third `clamp()` argument.
pub fn is_valid_z_index_value(value: &str) -> bool {
    let t = value.trim().to_ascii_lowercase();
    if t == "auto" {
        return true;
    }
    if t.parse::<i32>().is_ok() {
        return true;
    }
    const FNS: [&str; 10] = [
        "calc", "clamp", "min", "max", "round", "abs", "floor", "ceil", "sign", "mod",
    ];
    if !FNS.iter().any(|f| t.starts_with(&format!("{f}("))) {
        return false;
    }
    // No length/percentage units: alphabetic runs must be fn names.
    let is_fn_name = |word: &str| FNS.contains(&word);
    let chars: Vec<char> = t.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_alphabetic() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '-') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if word == "none" {
                // `none` only as a whole clamp() bound (arg 1 or 3).
                let mut prev = start;
                while prev > 0 && chars[prev - 1].is_whitespace() {
                    prev -= 1;
                }
                let mut next = i;
                while next < chars.len() && chars[next].is_whitespace() {
                    next += 1;
                }
                let prev_ok = prev == 0 || matches!(chars[prev - 1], '(' | ',');
                let next_ok = next >= chars.len() || matches!(chars[next], ',' | ')');
                if !prev_ok || !next_ok {
                    return false;
                }
                // Find the enclosing function and its argument index.
                let mut depth = 0i32;
                let mut enclosing: Option<(String, usize)> = None;
                let mut j = start;
                while j > 0 {
                    j -= 1;
                    match chars[j] {
                        ')' => depth += 1,
                        '(' => {
                            if depth == 0 {
                                // Function name precedes this paren.
                                let mut k = j;
                                while k > 0 && (chars[k - 1].is_ascii_alphabetic()) {
                                    k -= 1;
                                }
                                let fname: String = chars[k..j].iter().collect();
                                // Argument index: commas at this depth
                                // between the paren and the `none`.
                                let mut arg_idx = 0usize;
                                let mut d = 0i32;
                                for c in &chars[j + 1..start] {
                                    match c {
                                        '(' => d += 1,
                                        ')' => d -= 1,
                                        ',' if d == 0 => arg_idx += 1,
                                        _ => {}
                                    }
                                }
                                enclosing = Some((fname, arg_idx));
                                break;
                            }
                            depth -= 1;
                        }
                        _ => {}
                    }
                }
                match enclosing {
                    Some((fname, idx)) if fname == "clamp" && (idx == 0 || idx == 2) => {}
                    _ => return false,
                }
            } else if !is_fn_name(&word) {
                return false;
            }
            continue;
        }
        if chars[i] == '%' {
            return false;
        }
        i += 1;
    }
    true
}

/// Alignment value validation per CSS Box Alignment 3, following the
/// WPT `css-align` parsing suites: `safe`/`unsafe` only pair with
/// self/content position keywords (and `normal` for items/self);
/// `first`/`last baseline` are invalid for `justify-content`;
/// `legacy` forms exist only for `justify-items`.
pub fn is_valid_align_value(norm: &str, value: &str) -> bool {
    let tokens: Vec<String> = value
        .trim()
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let is_content = matches!(norm, "aligncontent" | "justifycontent");
    let is_justify_items = norm == "justifyitems";
    let single_ok = |t: &str| -> bool {
        match norm {
            "alignitems" | "alignself" => matches!(
                t,
                "normal"
                    | "stretch"
                    | "center"
                    | "baseline"
                    | "flex-start"
                    | "flex-end"
                    | "start"
                    | "end"
                    | "self-start"
                    | "self-end"
                    | "flow-start"
                    | "flow-end"
            ) || (norm == "alignself" && t == "auto"),
            "aligncontent" => matches!(
                t,
                "normal"
                    | "stretch"
                    | "center"
                    | "baseline"
                    | "flex-start"
                    | "flex-end"
                    | "start"
                    | "end"
                    | "flow-start"
                    | "flow-end"
                    | "space-between"
                    | "space-around"
                    | "space-evenly"
            ),
            "justifycontent" => matches!(
                t,
                "normal"
                    | "stretch"
                    | "center"
                    | "flex-start"
                    | "flex-end"
                    | "start"
                    | "end"
                    | "flow-start"
                    | "flow-end"
                    | "left"
                    | "right"
                    | "space-between"
                    | "space-around"
                    | "space-evenly"
            ),
            "justifyitems" => matches!(
                t,
                "normal"
                    | "stretch"
                    | "center"
                    | "baseline"
                    | "flex-start"
                    | "flex-end"
                    | "start"
                    | "end"
                    | "self-start"
                    | "self-end"
                    | "flow-start"
                    | "flow-end"
                    | "left"
                    | "right"
                    | "legacy"
            ),
            "justifyself" => matches!(
                t,
                "auto"
                    | "normal"
                    | "stretch"
                    | "center"
                    | "baseline"
                    | "flex-start"
                    | "flex-end"
                    | "start"
                    | "end"
                    | "self-start"
                    | "self-end"
                    | "flow-start"
                    | "flow-end"
                    | "left"
                    | "right"
            ),
            _ => false,
        }
    };
    match tokens.len() {
        1 => single_ok(&tokens[0]),
        2 => {
            let (a, b) = (tokens[0].as_str(), tokens[1].as_str());
            if is_justify_items
                && ((a == "legacy" && matches!(b, "left" | "right" | "center"))
                    || (matches!(a, "left" | "right" | "center") && b == "legacy"))
            {
                return true;
            }
            if (a == "first" || a == "last") && b == "baseline" {
                return norm != "justifycontent";
            }
            if a == "safe" || a == "unsafe" {
                if is_content {
                    let mut ok = matches!(
                        b,
                        "center"
                            | "start"
                            | "end"
                            | "flex-start"
                            | "flex-end"
                            | "flow-start"
                            | "flow-end"
                    );
                    if norm == "justifycontent" {
                        ok = ok || matches!(b, "left" | "right");
                    }
                    return ok;
                }
                let mut ok = matches!(
                    b,
                    "normal"
                        | "center"
                        | "start"
                        | "end"
                        | "flex-start"
                        | "flex-end"
                        | "self-start"
                        | "self-end"
                        | "flow-start"
                        | "flow-end"
                );
                if norm == "justifyitems" || norm == "justifyself" {
                    ok = ok || matches!(b, "left" | "right");
                }
                return ok;
            }
            false
        }
        _ => false,
    }
}

/// `display` two/three-keyword parsing (CSS Display 3): returns the
/// typed variant plus a canonical multi-keyword serialization when the
/// computed form needs more than the single legacy keyword
/// (`inline list-item`, `flow-root list-item`, …). Draft values
/// (`run-in`, `ruby-*` combos, `grid-lanes`, `math`) are rejected.
fn parse_display_value(value: &str) -> Option<(crate::style::Display, Option<String>)> {
    use crate::style::Display;
    let tokens: Vec<String> = value
        .trim()
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() || tokens.len() > 3 {
        return None;
    }
    if tokens.len() == 1 {
        let d: Display = serde_json::from_value(serde_json::json!(tokens[0])).ok()?;
        return Some((d, None));
    }
    // Draft/non-video multi-keyword forms stay unsupported.
    if tokens.iter().any(|t| {
        matches!(
            t.as_str(),
            "run-in"
                | "ruby"
                | "ruby-base"
                | "ruby-text"
                | "ruby-base-container"
                | "ruby-text-container"
                | "grid-lanes"
                | "inline-grid-lanes"
                | "math"
        )
    }) {
        return None;
    }
    let mut outside: Option<&str> = None;
    let mut inside: Option<&str> = None;
    let mut list_item = false;
    for tok in &tokens {
        match tok.as_str() {
            "block" | "inline" => {
                if outside.replace(tok.as_str()).is_some() {
                    return None;
                }
            }
            "flow" | "flex" | "grid" | "table" | "flow-root" => {
                if inside.replace(tok.as_str()).is_some() {
                    return None;
                }
            }
            "list-item" => {
                if list_item {
                    return None;
                }
                list_item = true;
            }
            _ => return None,
        }
    }
    let is_inline = outside == Some("inline");
    let (base, single): (Display, Option<&str>) = match (outside, inside) {
        (_, Some("flow")) => {
            if is_inline {
                (Display::Inline, Some("inline"))
            } else {
                (Display::Block, Some("block"))
            }
        }
        (Some("inline"), Some("flex")) => (Display::InlineFlex, Some("inline-flex")),
        (_, Some("flex")) => (Display::Flex, Some("flex")),
        (Some("inline"), Some("grid")) => (Display::InlineGrid, Some("inline-grid")),
        (_, Some("grid")) => (Display::Grid, Some("grid")),
        (Some("inline"), Some("table")) => (Display::InlineTable, Some("inline-table")),
        (_, Some("table")) => (Display::Table, Some("table")),
        (Some("inline"), Some("flow-root")) => (Display::InlineBlock, Some("inline-block")),
        (_, Some("flow-root")) => (Display::FlowRoot, Some("flow-root")),
        (Some("inline"), None) => (Display::Inline, Some("inline")),
        (_, None) => (Display::Block, Some("block")),
        _ => (Display::Block, Some("block")),
    };
    if !list_item {
        return Some((base, None));
    }
    let canonical = match (is_inline, inside) {
        (true, Some("flow-root")) => "inline flow-root list-item".to_string(),
        (true, _) => "inline list-item".to_string(),
        (false, Some("flow-root")) => "flow-root list-item".to_string(),
        (false, Some("flex")) => "flex list-item".to_string(),
        (false, Some("grid")) => "grid list-item".to_string(),
        (false, Some("table")) => "table list-item".to_string(),
        _ => return Some((Display::ListItem, None)),
    };
    let _ = single;
    Some((base, Some(canonical)))
}

/// Applies an alignment keyword value: single keywords go through `parse`;
/// two-keyword forms (`safe center`, `unsafe end`, `last baseline`) have
/// no single-enum representation and are recorded as raw declarations
/// (layout falls back to the default alignment for those axes).
/// `first baseline` canonicalizes to the plain `baseline` keyword.
fn apply_align_value<T>(
    slot: &mut Option<T>,
    raw_decls: &mut std::collections::BTreeMap<String, String>,
    name: &str,
    value: &str,
    raw_keywords: &[&str],
    parse: impl Fn(&str) -> Option<T>,
) {
    let nk = norm_key(name);
    if !is_valid_align_value(&nk, value) {
        *slot = None;
        raw_decls.retain(|k, _| norm_key(k) != nk);
        return;
    }
    let tokens: Vec<String> = value
        .trim()
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    // Single keywords with no typed variant for this property (e.g.
    // `align-items: self-start`) are recorded verbatim; layout falls
    // back to the default alignment, as it did when they were dropped.
    if tokens.len() == 1
        && (raw_keywords.contains(&tokens[0].as_str()) || tokens[0] == "legacy")
    {
        *slot = None;
        raw_decls.insert(name.trim().to_string(), tokens[0].clone());
        return;
    }
    if tokens.len() == 2 && tokens[0] == "first" && tokens[1] == "baseline" {
        if let Some(v) = parse("baseline") {
            *slot = Some(v);
            raw_decls.retain(|k, _| norm_key(k) != nk);
            return;
        }
    }
    if tokens.len() == 2
        && (tokens[0] == "safe"
            || tokens[0] == "unsafe"
            || (tokens[0] == "last" && tokens[1] == "baseline")
            || (tokens[0] == "first" && tokens[1] == "baseline")
            || tokens.iter().any(|t| t == "legacy"))
    {
        *slot = None;
        // Canonicalize reversed `legacy` forms (`left legacy`).
        let canonical = if tokens[1] == "legacy" && tokens[0] != "legacy" {
            format!("legacy {}", tokens[0])
        } else {
            tokens.join(" ")
        };
        raw_decls.insert(name.trim().to_string(), canonical);
        return;
    }
    if tokens.len() == 1 {
        if let Some(v) = parse(&tokens[0]) {
            *slot = Some(v);
            raw_decls.retain(|k, _| norm_key(k) != nk);
            return;
        }
    }
    *slot = None;
    raw_decls.retain(|k, _| norm_key(k) != nk);
}

/// Parses `flex-flow`: `<flex-direction> || <flex-wrap>` in any order;
/// an omitted component resets to its initial (`row` / `nowrap`).
/// `balance` is a draft wrap value and is rejected.
pub fn parse_flex_flow_value(
    value: &str,
) -> Option<(crate::style::FlexDirection, crate::style::FlexWrap)> {
    use crate::style::{FlexDirection, FlexWrap};
    let mut direction: Option<FlexDirection> = None;
    let mut wrap: Option<FlexWrap> = None;
    let mut seen = false;
    for tok in value.split_whitespace() {
        seen = true;
        match tok.to_ascii_lowercase().as_str() {
            "row" if direction.is_none() => direction = Some(FlexDirection::Row),
            "column" if direction.is_none() => direction = Some(FlexDirection::Column),
            "row-reverse" if direction.is_none() => direction = Some(FlexDirection::RowReverse),
            "column-reverse" if direction.is_none() => {
                direction = Some(FlexDirection::ColumnReverse)
            }
            "nowrap" if wrap.is_none() => wrap = Some(FlexWrap::Nowrap),
            "wrap" if wrap.is_none() => wrap = Some(FlexWrap::Wrap),
            "wrap-reverse" if wrap.is_none() => wrap = Some(FlexWrap::WrapReverse),
            _ => return None,
        }
    }
    if !seen {
        return None;
    }
    Some((
        direction.unwrap_or(FlexDirection::Row),
        wrap.unwrap_or(FlexWrap::Nowrap),
    ))
}

pub fn is_valid_flex_flow_value(value: &str) -> bool {
    parse_flex_flow_value(value).is_some()
}

/// Splits a `place-*` value into `(align, justify)` parts. Each part is
/// one or two keywords (e.g. `safe center`); a lone align part copies to
/// justify per the shorthand rules. Backtracks over split points and
/// keeps the first split both longhands accept.
fn split_place_value(
    value: &str,
    align_norm: &str,
    justify_norm: &str,
) -> Option<(String, String)> {
    let tokens: Vec<String> = value
        .trim()
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    if tokens.is_empty() || tokens.len() > 4 {
        return None;
    }
    for (alen, jlen) in [(1usize, 1usize), (2, 2), (1, 2), (2, 1), (1, 0), (2, 0)] {
        if alen + jlen != tokens.len() {
            continue;
        }
        let align = tokens[..alen].join(" ");
        if !is_valid_align_value(align_norm, &align) {
            continue;
        }
        if jlen == 0 {
            return Some((align.clone(), align));
        }
        let justify = tokens[alen..alen + jlen].join(" ");
        if is_valid_align_value(justify_norm, &justify) {
            return Some((align, justify));
        }
    }
    None
}

pub fn is_valid_place_value(align_norm: &str, justify_norm: &str, value: &str) -> bool {
    split_place_value(value, align_norm, justify_norm).is_some()
}

/// Applies a `place-content`/`place-items`/`place-self` shorthand by
/// delegating each part to the longhand alignment parser (which records
/// untyped keyword forms as raw declarations).
fn apply_place_shorthand(
    style: &mut Style,
    align_norm: &str,
    justify_norm: &str,
    align_name: &str,
    justify_name: &str,
    value: &str,
) {
    let Some((align, justify)) = split_place_value(value, align_norm, justify_norm) else {
        // Invalid shorthand: drop both longhands (matches align parsers).
        apply_align_value_invalid(style, align_norm, align_name);
        apply_align_value_invalid(style, justify_norm, justify_name);
        return;
    };
    match (align_norm, justify_norm) {
        ("aligncontent", "justifycontent") => {
            apply_align_value(
                &mut style.align_content,
                &mut style.raw_css_decls,
                align_name,
                &align,
                &["normal", "baseline", "flow-start", "flow-end"],
                |t| serde_json::from_value(serde_json::json!(t)).ok(),
            );
            apply_align_value(
                &mut style.justify_content,
                &mut style.raw_css_decls,
                justify_name,
                &justify,
                &["normal", "stretch", "left", "right", "flow-start", "flow-end"],
                |t| serde_json::from_value(serde_json::json!(t)).ok(),
            );
        }
        ("alignitems", "justifyitems") => {
            apply_align_value(
                &mut style.align_items,
                &mut style.raw_css_decls,
                align_name,
                &align,
                &["normal", "self-start", "self-end", "flow-start", "flow-end"],
                |t| serde_json::from_value(serde_json::json!(t)).ok(),
            );
            apply_align_value(
                &mut style.justify_items,
                &mut style.raw_css_decls,
                justify_name,
                &justify,
                &["normal", "self-start", "self-end", "flow-start", "flow-end", "left", "right"],
                |t| serde_json::from_value(serde_json::json!(t)).ok(),
            );
        }
        _ => {
            apply_align_value(
                &mut style.align_self,
                &mut style.raw_css_decls,
                align_name,
                &align,
                &["normal", "self-start", "self-end", "flow-start", "flow-end"],
                |t| serde_json::from_value(serde_json::json!(t)).ok(),
            );
            apply_align_value(
                &mut style.justify_self,
                &mut style.raw_css_decls,
                justify_name,
                &justify,
                &["normal", "self-start", "self-end", "flow-start", "flow-end", "left", "right"],
                |t| serde_json::from_value(serde_json::json!(t)).ok(),
            );
        }
    }
}

fn apply_align_value_invalid(style: &mut Style, norm: &str, name: &str) {
    let nk = norm_key(name);
    style.raw_css_decls.retain(|k, _| norm_key(k) != nk);
    match norm {
        "aligncontent" => style.align_content = None,
        "justifycontent" => style.justify_content = None,
        "alignitems" => style.align_items = None,
        "justifyitems" => style.justify_items = None,
        "alignself" => style.align_self = None,
        _ => style.justify_self = None,
    }
}

fn is_valid_container_name_token(tok: &str) -> bool {
    if tok.is_empty() {
        return false;
    }
    let low = tok.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "none" | "default" | "initial" | "inherit" | "unset" | "revert" | "revert-layer"
    ) {
        return false;
    }
    let mut chars = tok.chars();
    let first = chars.next().unwrap_or('\0');
    if !(first.is_ascii_alphabetic() || first == '_' || first == '-') {
        return false;
    }
    if first == '-' {
        return chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    }
    tok.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Parses the `container` shorthand: `<container-name> [ / <container-type> ]`.
/// A lone type keyword (`inline-size`/`size`/`normal`) sets only the type.
/// Returns `(name, type)`; `type` defaults to `normal`.
pub fn parse_container_shorthand_value(value: &str) -> Option<(Option<String>, String)> {
    let v = value.trim();
    if v.is_empty() || v.contains(',') {
        return None;
    }
    let (left, right) = match v.split_once('/') {
        Some((l, r)) => {
            if r.contains('/') {
                return None;
            }
            (l.trim(), Some(r.trim()))
        }
        None => (v, None),
    };
    let type_kw = |t: &str| -> Option<String> {
        let low = t.to_ascii_lowercase();
        match low.as_str() {
            "normal" | "inline-size" | "size" => Some(low),
            _ => None,
        }
    };
    if let Some(r) = right {
        let ty = type_kw(r)?;
        if left.is_empty() {
            return None;
        }
        if left.eq_ignore_ascii_case("none") {
            return Some((None, ty));
        }
        let names: Vec<&str> = left.split_whitespace().collect();
        if names.is_empty() || !names.iter().all(|n| is_valid_container_name_token(n)) {
            return None;
        }
        return Some((Some(names.join(" ")), ty));
    }
    let tokens: Vec<&str> = left.split_whitespace().collect();
    if tokens.len() == 1 {
        let t = tokens[0];
        if t.eq_ignore_ascii_case("none") {
            return Some((None, "normal".to_string()));
        }
        if let Some(ty) = type_kw(t) {
            return Some((None, ty));
        }
        if is_valid_container_name_token(t) {
            return Some((Some(t.to_string()), "normal".to_string()));
        }
        return None;
    }
    if tokens.is_empty() || !tokens.iter().all(|n| is_valid_container_name_token(n)) {
        return None;
    }
    Some((Some(tokens.join(" ")), "normal".to_string()))
}

pub fn is_valid_container_value(value: &str) -> bool {
    parse_container_shorthand_value(value).is_some()
}

fn is_valid_shape_lp_token(tok: &str, allow_negative: bool) -> Option<String> {
    let t = tok.trim();
    if t.is_empty() {
        return None;
    }
    if crate::css_math::contains_deferred_css_fn(t) {
        return Some(t.to_string());
    }
    if t == "0" || t == "+0" || t == "-0" {
        return Some("0px".to_string());
    }
    let lp = parse_lp_strict(t, allow_negative, false)?;
    Some(match lp {
        LengthPercentage::Points(px) => {
            if px == 0.0 {
                "0px".to_string()
            } else {
                t.to_string()
            }
        }
        LengthPercentage::Percent(p) => {
            if p == 0.0 {
                "0%".to_string()
            } else {
                t.to_string()
            }
        }
        LengthPercentage::Relative(_) => t.to_string(),
        LengthPercentage::Calc(c) => c.to_css_string(),
    })
}

fn collapse_round_radii(items: &[String]) -> Vec<String> {
    match items.len() {
        1 => vec![items[0].clone()],
        2 => {
            if items[0] == items[1] {
                vec![items[0].clone()]
            } else {
                items.to_vec()
            }
        }
        3 => {
            if items[0] == items[2] {
                collapse_round_radii(&items[..2])
            } else {
                items.to_vec()
            }
        }
        4 => {
            if items[1] == items[3] {
                collapse_round_radii(&items[..3])
            } else {
                items.to_vec()
            }
        }
        _ => items.to_vec(),
    }
}

fn parse_shape_round_clause(tokens: &[String], allow_percent: bool) -> Option<Option<String>> {
    if tokens.is_empty() {
        return Some(None);
    }
    if !tokens[0].eq_ignore_ascii_case("round") || tokens.len() == 1 {
        return None;
    }
    let rest = &tokens[1..];
    let slash_positions: Vec<usize> = rest
        .iter()
        .enumerate()
        .filter_map(|(i, t)| (t == "/").then_some(i))
        .collect();
    if slash_positions.len() > 1 {
        return None;
    }
    let (h_raw, v_raw) = if let Some(&idx) = slash_positions.first() {
        (&rest[..idx], Some(&rest[idx + 1..]))
    } else {
        (rest, None)
    };
    if h_raw.is_empty() || h_raw.len() > 4 {
        return None;
    }
    // Polygon corner radii are lengths only: percentages are invalid there.
    let radius_ok = |t: &str| -> Option<String> {
        if !allow_percent && t.contains('%') {
            return None;
        }
        is_valid_shape_lp_token(t, false)
    };
    let mut h = Vec::with_capacity(h_raw.len());
    for t in h_raw {
        h.push(radius_ok(t)?);
    }
    let h = collapse_round_radii(&h);
    if let Some(vr) = v_raw {
        if vr.is_empty() || vr.len() > 4 {
            return None;
        }
        let mut v = Vec::with_capacity(vr.len());
        for t in vr {
            v.push(radius_ok(t)?);
        }
        let v = collapse_round_radii(&v);
        if h.iter().all(|x| x == "0px") && v.iter().all(|x| x == "0px") {
            return Some(None);
        }
        Some(Some(format!("round {} / {}", h.join(" "), v.join(" "))))
    } else {
        if h.iter().all(|x| x == "0px") {
            return Some(None);
        }
        Some(Some(format!("round {}", h.join(" "))))
    }
}

fn parse_xywh_or_rect(raw: &str) -> Option<String> {
    let t = raw.trim();
    let lower = t.to_ascii_lowercase();
    let (fn_name, inner) = if lower.starts_with("xywh(") && t.ends_with(')') {
        ("xywh", &t[5..t.len() - 1])
    } else if lower.starts_with("rect(") && t.ends_with(')') {
        ("rect", &t[5..t.len() - 1])
    } else {
        return None;
    };
    // Commas are invalid in xywh() and rect().
    if inner.contains(',') {
        return None;
    }
    // Split tokens keeping '/' separate if attached, while preserving parens.
    let mut expanded = String::with_capacity(inner.len() + 4);
    let mut depth = 0i32;
    for ch in inner.chars() {
        match ch {
            '(' => {
                depth += 1;
                expanded.push(ch);
            }
            ')' => {
                if depth > 0 {
                    depth -= 1;
                }
                expanded.push(ch);
            }
            '/' if depth == 0 => expanded.push_str(" / "),
            _ => expanded.push(ch),
        }
    }
    let tokens = split_css_tokens(&expanded);
    if tokens.len() < 4 {
        return None;
    }
    let mut args = Vec::with_capacity(4);
    for (idx, tok) in tokens[..4].iter().enumerate() {
        if fn_name == "rect" && tok.eq_ignore_ascii_case("auto") {
            args.push("auto".to_string());
        } else {
            let allow_neg = fn_name == "rect" || idx < 2;
            args.push(is_valid_shape_lp_token(tok, allow_neg)?);
        }
    }
    let round_suffix = parse_shape_round_clause(&tokens[4..], true)?;
    Some(match round_suffix {
        Some(r) => format!("{fn_name}({} {r})", args.join(" ")),
        None => format!("{fn_name}({})", args.join(" ")),
    })
}

fn parse_single_css_string(raw: &str) -> Option<String> {
    let t = raw.trim();
    let mut chars = t.chars();
    let quote = chars.next().filter(|&c| c == '"' || c == '\'')?;
    let mut out = String::with_capacity(t.len().saturating_sub(2));
    let mut escaped = false;
    let mut closed = false;
    for ch in chars {
        if closed {
            // Trailing content after the closing quote (e.g. two strings).
            return None;
        }
        if escaped {
            out.push(ch);
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == quote {
            closed = true;
        } else {
            out.push(ch);
        }
    }
    if closed && !escaped {
        Some(out)
    } else {
        None
    }
}

fn parse_svg_path_number(bytes: &[u8], i: &mut usize) -> bool {
    let start = *i;
    if *i < bytes.len() && matches!(bytes[*i], b'+' | b'-') {
        *i += 1;
    }
    let mut digits = 0usize;
    while *i < bytes.len() && bytes[*i].is_ascii_digit() {
        *i += 1;
        digits += 1;
    }
    if *i < bytes.len() && bytes[*i] == b'.' {
        *i += 1;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() {
            *i += 1;
            digits += 1;
        }
    }
    if digits == 0 {
        *i = start;
        return false;
    }
    if *i < bytes.len() && matches!(bytes[*i], b'e' | b'E') {
        let exp_start = *i;
        *i += 1;
        if *i < bytes.len() && matches!(bytes[*i], b'+' | b'-') {
            *i += 1;
        }
        let mut exp_digits = 0usize;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() {
            *i += 1;
            exp_digits += 1;
        }
        if exp_digits == 0 {
            *i = exp_start;
        }
    }
    true
}

fn parse_svg_path_flag(bytes: &[u8], i: &mut usize) -> bool {
    if *i < bytes.len() && matches!(bytes[*i], b'0' | b'1') {
        *i += 1;
        true
    } else {
        false
    }
}

/// Validates SVG 2 path data grammar (command letters, parameter counts, and
/// comma placement — commas are only legal between arguments of a command,
/// never before/after a command letter or trailing).
fn is_valid_svg_path_data(d: &str) -> bool {
    let bytes = d.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let skip_ws = |idx: &mut usize| {
        while *idx < len && bytes[*idx].is_ascii_whitespace() {
            *idx += 1;
        }
    };
    let skip_comma_wsp = |idx: &mut usize| -> bool {
        let mut saw_comma = false;
        while *idx < len && bytes[*idx].is_ascii_whitespace() {
            *idx += 1;
        }
        if *idx < len && bytes[*idx] == b',' {
            saw_comma = true;
            *idx += 1;
            while *idx < len && bytes[*idx].is_ascii_whitespace() {
                *idx += 1;
            }
        }
        saw_comma
    };

    skip_ws(&mut i);
    if i >= len {
        return false;
    }
    // SVG path data must start with moveto (`M` or `m`).
    if !matches!(bytes[i], b'M' | b'm') {
        return false;
    }

    while i < len {
        let cmd = bytes[i];
        let arity: usize = match cmd {
            b'Z' | b'z' => 0,
            b'H' | b'h' | b'V' | b'v' => 1,
            b'M' | b'm' | b'L' | b'l' | b'T' | b't' => 2,
            b'S' | b's' | b'Q' | b'q' => 4,
            b'C' | b'c' => 6,
            b'A' | b'a' => 7,
            _ => return false,
        };
        i += 1;
        skip_ws(&mut i);
        if arity == 0 {
            continue;
        }
        let is_arc = matches!(cmd, b'A' | b'a');
        let mut groups = 0usize;
        loop {
            if groups > 0 {
                let had_comma = skip_comma_wsp(&mut i);
                if i >= len || bytes[i].is_ascii_alphabetic() {
                    if had_comma {
                        return false;
                    }
                    break;
                }
            }
            for arg_idx in 0..arity {
                if arg_idx > 0 {
                    let _ = skip_comma_wsp(&mut i);
                }
                let ok = if is_arc && (arg_idx == 3 || arg_idx == 4) {
                    parse_svg_path_flag(bytes, &mut i)
                } else {
                    parse_svg_path_number(bytes, &mut i)
                };
                if !ok {
                    return false;
                }
            }
            groups += 1;
            skip_ws(&mut i);
            if i >= len || bytes[i].is_ascii_alphabetic() {
                break;
            }
        }
        if groups == 0 {
            return false;
        }
    }
    true
}

// ---------------------------------------------------------------------------
// `mask` shorthand decomposition
// ---------------------------------------------------------------------------

#[derive(Default)]
struct MaskLayerParts {
    image: Option<String>,
    position: Vec<String>,
    size: Vec<String>,
    repeat_tokens: Vec<String>,
    boxes: Vec<String>,
    composite: Option<String>,
    mode: Option<String>,
}

fn is_mask_image_token(tok: &str) -> bool {
    let lower = tok.to_ascii_lowercase();
    lower == "none"
        || [
            "url(",
            "linear-gradient(",
            "repeating-linear-gradient(",
            "radial-gradient(",
            "repeating-radial-gradient(",
            "conic-gradient(",
            "repeating-conic-gradient(",
            "image(",
            "cross-fade(",
            "element(",
            "light-dark(",
        ]
        .iter()
        .any(|p| lower.starts_with(p))
}

fn parse_mask_layer(layer: &str) -> Option<MaskLayerParts> {
    // Expand top-level `/` (position/size separator) into its own token.
    let mut expanded = String::with_capacity(layer.len() + 4);
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in layer.chars() {
        match quote {
            Some(q) => {
                expanded.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    expanded.push(ch);
                }
                '(' => {
                    depth += 1;
                    expanded.push(ch);
                }
                ')' => {
                    depth -= 1;
                    expanded.push(ch);
                }
                '/' if depth == 0 => expanded.push_str(" / "),
                _ => expanded.push(ch),
            },
        }
    }
    let tokens = split_css_tokens(&expanded);
    if tokens.is_empty() {
        return None;
    }
    const BOXES: [&str; 7] = [
        "border-box",
        "padding-box",
        "content-box",
        "view-box",
        "fill-box",
        "stroke-box",
        "no-clip",
    ];
    let mut parts = MaskLayerParts::default();
    let mut in_size = false;
    let mut position_closed = false;
    let mut repeat_closed = false;
    let lower_of = |t: &str| t.to_ascii_lowercase();
    for tok in &tokens {
        let lower = lower_of(tok);
        if lower == "/" {
            if in_size || parts.position.is_empty() {
                return None;
            }
            in_size = true;
            position_closed = true;
            continue;
        }
        if in_size {
            let is_size_tok = lower == "cover"
                || lower == "contain"
                || lower == "auto"
                || parse_lp_strict(tok, false, false).is_some();
            if is_size_tok && parts.size.len() < 2 {
                parts.size.push(tok.clone());
                continue;
            }
            in_size = false;
        }
        if is_mask_image_token(tok) {
            if parts.image.is_some() {
                return None;
            }
            parts.image = Some(tok.clone());
            if !parts.position.is_empty() {
                position_closed = true;
            }
            if !parts.repeat_tokens.is_empty() {
                repeat_closed = true;
            }
            continue;
        }
        if REPEAT_SINGLE.contains(&lower.as_str()) {
            if repeat_closed {
                return None;
            }
            parts.repeat_tokens.push(lower);
            if !parts.position.is_empty() {
                position_closed = true;
            }
            continue;
        }
        if BOXES.contains(&lower.as_str()) {
            parts.boxes.push(lower);
            if parts.boxes.len() > 2 {
                return None;
            }
            if !parts.position.is_empty() {
                position_closed = true;
            }
            if !parts.repeat_tokens.is_empty() {
                repeat_closed = true;
            }
            continue;
        }
        if matches!(lower.as_str(), "add" | "subtract" | "intersect" | "exclude") {
            if parts.composite.is_some() {
                return None;
            }
            parts.composite = Some(lower);
            continue;
        }
        if matches!(lower.as_str(), "alpha" | "luminance" | "match-source") {
            if parts.mode.is_some() {
                return None;
            }
            parts.mode = Some(lower);
            continue;
        }
        // Anything else must be a contiguous `<position>` run.
        if position_closed || pos_tok_class(tok).is_none() {
            return None;
        }
        if !parts.repeat_tokens.is_empty() {
            repeat_closed = true;
        }
        parts.position.push(tok.clone());
    }
    // Repeat pair validation.
    match parts.repeat_tokens.len() {
        0 | 1 => {}
        2 => {
            if !parts
                .repeat_tokens
                .iter()
                .all(|t| REPEAT_PAIR.contains(&t.as_str()))
            {
                return None;
            }
        }
        _ => return None,
    }
    // Position grammar (no three-value form in mask shorthand).
    if !parts.position.is_empty() && !is_strict_position_tokens(&parts.position, false) {
        return None;
    }
    // Size grammar: cover/contain must stand alone.
    if parts.size.len() > 1
        && parts
            .size
            .iter()
            .any(|t| t.eq_ignore_ascii_case("cover") || t.eq_ignore_ascii_case("contain"))
    {
        return None;
    }
    Some(parts)
}

fn mask_repeat_canonical(tokens: &[String]) -> String {
    match tokens {
        [] => String::new(),
        [only] => only.clone(),
        [a, b] => {
            if a == b {
                a.clone()
            } else if a == "repeat" && b == "no-repeat" {
                "repeat-x".to_string()
            } else if a == "no-repeat" && b == "repeat" {
                "repeat-y".to_string()
            } else {
                format!("{a} {b}")
            }
        }
        _ => String::new(),
    }
}

fn mask_layer_serialize(parts: &MaskLayerParts) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(image) = &parts.image {
        if image != "none" {
            out.push(image.clone());
        }
    }
    if !parts.position.is_empty() {
        let mut segment = parts.position.join(" ");
        let size_is_auto = parts.size.is_empty()
            || parts.size.iter().all(|t| t.eq_ignore_ascii_case("auto"));
        if !size_is_auto {
            segment.push_str(&format!(" / {}", parts.size.join(" ")));
        }
        out.push(segment);
    }
    let repeat = mask_repeat_canonical(&parts.repeat_tokens);
    if !repeat.is_empty() && repeat != "repeat" {
        out.push(repeat);
    }
    match parts.boxes.as_slice() {
        [] => {}
        [only] => {
            if only != "border-box" {
                out.push(only.clone());
            }
        }
        [origin, clip] => {
            if clip == "no-clip" && origin == "border-box" {
                out.push("no-clip".to_string());
            } else if origin == clip {
                if origin != "border-box" {
                    out.push(origin.clone());
                }
            } else {
                out.push(format!("{origin} {clip}"));
            }
        }
        _ => {}
    }
    if let Some(composite) = &parts.composite {
        if composite != "add" {
            out.push(composite.clone());
        }
    }
    if let Some(mode) = &parts.mode {
        if mode != "match-source" {
            out.push(mode.clone());
        }
    }
    if out.is_empty() {
        "none".to_string()
    } else {
        out.join(" ")
    }
}

/// Parses and canonicalizes a `mask` shorthand, returning the canonical
/// string plus the first layer's parts (for longhand decomposition).
fn parse_mask_shorthand(value: &str) -> Option<(String, MaskLayerParts)> {
    let layers = crate::values::split_top_level_commas(value.trim());
    let mut canonical_layers = Vec::with_capacity(layers.len());
    let mut first: Option<MaskLayerParts> = None;
    for layer in layers {
        let parts = parse_mask_layer(layer)?;
        canonical_layers.push(mask_layer_serialize(&parts));
        if first.is_none() {
            first = Some(parts);
        }
    }
    Some((canonical_layers.join(", "), first?))
}

// ---------------------------------------------------------------------------
// `clip-path` basic shapes
// ---------------------------------------------------------------------------

const GEOMETRY_BOXES: [&str; 8] = [
    "margin-box",
    "border-box",
    "padding-box",
    "content-box",
    "fill-box",
    "stroke-box",
    "view-box",
    "half-border-box",
];

fn shape_fn_inner<'a>(tok: &'a str, name: &str) -> Option<&'a str> {
    let lower = tok.to_ascii_lowercase();
    let prefix = format!("{name}(");
    if lower.starts_with(&prefix) && tok.ends_with(')') {
        Some(&tok[prefix.len()..tok.len() - 1])
    } else {
        None
    }
}

/// Splits shape arguments at a standalone `at` token.
fn split_at_position(tokens: &[String]) -> (Vec<String>, Vec<String>) {
    match tokens.iter().position(|t| t.eq_ignore_ascii_case("at")) {
        Some(idx) => (tokens[..idx].to_vec(), tokens[idx + 1..].to_vec()),
        None => (tokens.to_vec(), Vec::new()),
    }
}

fn canonicalize_position_tokens(tokens: &[String]) -> Option<String> {
    if tokens.is_empty() || !is_strict_position_tokens(tokens, false) {
        return None;
    }
    tokens
        .iter()
        .map(|t| {
            if let Some(kw) = match t.to_ascii_lowercase().as_str() {
                "left" => Some("left"),
                "right" => Some("right"),
                "top" => Some("top"),
                "bottom" => Some("bottom"),
                "center" => Some("center"),
                _ => None,
            } {
                if matches!(kw, "left" | "right" | "top" | "bottom" | "center") {
                    return Some(kw.to_string());
                }
            }
            is_valid_shape_lp_token(t, true)
        })
        .collect::<Option<Vec<String>>>()
        .map(|v| v.join(" "))
}

fn parse_circle_shape(inner: &str) -> Option<String> {
    let tokens = split_css_tokens(inner.trim());
    let (radii, pos) = split_at_position(&tokens);
    if radii.len() > 1 {
        return None;
    }
    let radius_str = match radii.as_slice() {
        [] => String::new(),
        [only] => {
            let lower = only.to_ascii_lowercase();
            if lower == "closest-side" || lower == "farthest-side" {
                lower
            } else {
                is_valid_shape_lp_token(only, false)?
            }
        }
        _ => return None,
    };
    let pos_str = if pos.is_empty() && !tokens.iter().any(|t| t.eq_ignore_ascii_case("at")) {
        String::new()
    } else {
        format!(" at {}", canonicalize_position_tokens(&pos)?)
    };
    let body = if radius_str.is_empty() {
        pos_str.trim_start().to_string()
    } else {
        format!("{radius_str}{pos_str}")
    };
    Some(format!("circle({body})"))
}

fn parse_ellipse_shape(inner: &str) -> Option<String> {
    let tokens = split_css_tokens(inner.trim());
    let (radii, pos) = split_at_position(&tokens);
    if radii.len() > 2 {
        return None;
    }
    let mut radius_tokens: Vec<String> = Vec::with_capacity(radii.len());
    for tok in &radii {
        let lower = tok.to_ascii_lowercase();
        if lower == "closest-side" || lower == "farthest-side" {
            radius_tokens.push(lower);
        } else {
            radius_tokens.push(is_valid_shape_lp_token(tok, false)?);
        }
    }
    // All-`closest-side` radii serialize away entirely.
    if !radius_tokens.is_empty() && radius_tokens.iter().all(|t| t == "closest-side") {
        radius_tokens.clear();
    }
    let pos_str = if pos.is_empty() && !tokens.iter().any(|t| t.eq_ignore_ascii_case("at")) {
        String::new()
    } else {
        format!(" at {}", canonicalize_position_tokens(&pos)?)
    };
    let radii_str = radius_tokens.join(" ");
    let body = match (radii_str.is_empty(), pos_str.is_empty()) {
        (true, true) => String::new(),
        (true, false) => pos_str.trim_start().to_string(),
        (false, true) => radii_str,
        (false, false) => format!("{radii_str}{pos_str}"),
    };
    Some(format!("ellipse({body})"))
}

fn parse_inset_shape(inner: &str) -> Option<String> {
    let tokens = split_css_tokens(inner.trim());
    let round_idx = tokens.iter().position(|t| t.eq_ignore_ascii_case("round"));
    let (value_tokens, round_tokens) = match round_idx {
        Some(idx) => (&tokens[..idx], Some(&tokens[idx..])),
        None => (&tokens[..], None),
    };
    if value_tokens.is_empty() || value_tokens.len() > 4 {
        return None;
    }
    let mut values = Vec::with_capacity(value_tokens.len());
    for tok in value_tokens {
        values.push(is_valid_shape_lp_token(tok, true)?);
    }
    let body = values.join(" ");
    match round_tokens {
        Some(rt) => match parse_shape_round_clause(rt, true)? {
            Some(clause) => Some(format!("inset({body} {clause})")),
            None => Some(format!("inset({body})")),
        },
        None => Some(format!("inset({body})")),
    }
}

fn parse_polygon_shape(inner: &str) -> Option<String> {
    let segments = crate::values::split_top_level_commas(inner);
    if segments.is_empty() {
        return None;
    }
    let first_tokens = split_css_tokens(segments[0].trim());
    let mut idx = 0usize;
    let mut fill_rule: Option<String> = None;
    if idx < first_tokens.len() {
        let lower = first_tokens[idx].to_ascii_lowercase();
        if lower == "nonzero" || lower == "evenodd" {
            fill_rule = Some(lower);
            idx += 1;
        }
    }
    let mut round_clause: Option<String> = None;
    let mut header_consumed = false;
    if idx < first_tokens.len() && first_tokens[idx].eq_ignore_ascii_case("round") {
        round_clause = parse_shape_round_clause(&first_tokens[idx..], false)?;
        header_consumed = true;
        idx = first_tokens.len();
    }
    if fill_rule.is_some() {
        header_consumed = true;
    }
    let point_segments: &[&str] = if header_consumed {
        if idx < first_tokens.len() {
            return None;
        }
        &segments[1..]
    } else {
        &segments[..]
    };
    if point_segments.is_empty() {
        return None;
    }
    let mut points = Vec::with_capacity(point_segments.len());
    for seg in point_segments {
        let toks = split_css_tokens(seg.trim());
        if toks.len() != 2 {
            return None;
        }
        let x = is_valid_shape_lp_token(&toks[0], true)?;
        let y = is_valid_shape_lp_token(&toks[1], true)?;
        points.push(format!("{x} {y}"));
    }
    let mut header_parts: Vec<String> = Vec::new();
    if fill_rule.as_deref() == Some("evenodd") {
        header_parts.push("evenodd".to_string());
    }
    if let Some(clause) = round_clause {
        header_parts.push(clause);
    }
    let header = header_parts.join(" ");
    let body = if header.is_empty() {
        points.join(", ")
    } else {
        format!("{header}, {}", points.join(", "))
    };
    Some(format!("polygon({body})"))
}

fn parse_path_shape(tok: &str) -> Option<String> {
    let inner = shape_fn_inner(tok, "path")?.trim();
    let parts = crate::values::split_top_level_commas(inner);
    let (fill_rule, path_raw) = match parts.as_slice() {
        [only] => (None, *only),
        [rule, path] => (Some(rule.trim()), *path),
        _ => return None,
    };
    if let Some(rule) = fill_rule {
        if !rule.eq_ignore_ascii_case("nonzero") && !rule.eq_ignore_ascii_case("evenodd") {
            return None;
        }
    }
    let unquoted = parse_single_css_string(path_raw)?;
    if !is_valid_svg_path_data(&unquoted) {
        return None;
    }
    Some(tok.to_string())
}

/// Validates and canonicalizes one basic-shape token.
fn parse_basic_shape_token(tok: &str) -> Option<String> {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("xywh(") || lower.starts_with("rect(") {
        return parse_xywh_or_rect(t);
    }
    if lower.starts_with("path(") {
        return parse_path_shape(t);
    }
    if lower.starts_with("url(") || lower.starts_with("shape(") {
        // References and the Shapes 2 draft pass through verbatim (rendered
        // as no clip); they are never rescued from dropped declarations.
        return t.ends_with(')').then(|| t.to_string());
    }
    if let Some(inner) = shape_fn_inner(t, "circle") {
        return parse_circle_shape(inner);
    }
    if let Some(inner) = shape_fn_inner(t, "ellipse") {
        return parse_ellipse_shape(inner);
    }
    if let Some(inner) = shape_fn_inner(t, "inset") {
        return parse_inset_shape(inner);
    }
    if let Some(inner) = shape_fn_inner(t, "polygon") {
        return parse_polygon_shape(inner);
    }
    None
}

fn parse_clip_path_value(value: &str) -> Option<String> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("none") {
        return Some("none".to_string());
    }
    let tokens = split_css_tokens(t);
    match tokens.as_slice() {
        [only] => {
            let lower = only.to_ascii_lowercase();
            if GEOMETRY_BOXES.contains(&lower.as_str()) {
                Some(lower)
            } else {
                parse_basic_shape_token(only)
            }
        }
        [first, second] => {
            let f_lower = first.to_ascii_lowercase();
            let s_lower = second.to_ascii_lowercase();
            if GEOMETRY_BOXES.contains(&s_lower.as_str()) {
                let shape = parse_basic_shape_token(first)?;
                Some(format!("{shape} {s_lower}"))
            } else if GEOMETRY_BOXES.contains(&f_lower.as_str()) {
                let shape = parse_basic_shape_token(second)?;
                Some(format!("{shape} {f_lower}"))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// True when `value` is a valid standard `clip-path` (basic shape with
/// optional `<geometry-box>`, a lone geometry box, or `none`).
pub fn is_valid_clip_path_value(value: &str) -> bool {
    parse_clip_path_value(value).is_some()
}

fn parse_overflow_keyword(tok: &str) -> Option<crate::style::Overflow> {
    use crate::style::Overflow;
    match tok.trim().to_ascii_lowercase().as_str() {
        "visible" => Some(Overflow::Visible),
        "hidden" => Some(Overflow::Hidden),
        "clip" => Some(Overflow::Clip),
        "scroll" => Some(Overflow::Scroll),
        "auto" => Some(Overflow::Auto),
        _ => None,
    }
}

fn apply_overflow_shorthand(style: &mut Style, value: &str) {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    match tokens.len() {
        1 => {
            if let Some(v) = parse_overflow_keyword(tokens[0]) {
                style.overflow = Some(v);
                style.overflow_x = None;
                style.overflow_y = None;
            }
        }
        2 => {
            if let (Some(x), Some(y)) = (
                parse_overflow_keyword(tokens[0]),
                parse_overflow_keyword(tokens[1]),
            ) {
                if x == y {
                    style.overflow = Some(x);
                    style.overflow_x = None;
                    style.overflow_y = None;
                } else {
                    style.overflow = None;
                    style.overflow_x = Some(x);
                    style.overflow_y = Some(y);
                }
            }
        }
        _ => {}
    }
}

fn has_percent_outside_quotes(s: &str) -> bool {
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if ch == '\'' || ch == '"' {
            quote = Some(ch);
        } else if ch == '%' {
            return true;
        }
    }
    false
}

fn is_valid_angle_token(tok: &str) -> bool {
    let t = tok.trim();
    if t == "0" || t == "+0" || t == "-0" {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    let num_part = lower
        .strip_suffix("grad")
        .or_else(|| lower.strip_suffix("turn"))
        .or_else(|| lower.strip_suffix("deg"))
        .or_else(|| lower.strip_suffix("rad"));
    match num_part {
        Some(n) => parse_css_number(n.trim()).is_some(),
        None => false,
    }
}

fn is_valid_filter_length(tok: &str, allow_negative: bool) -> bool {
    let t = tok.trim();
    if t.is_empty() || has_percent_outside_quotes(t) {
        return false;
    }
    if t == "0" || t == "+0" || t == "-0" {
        return true;
    }
    if crate::css_math::contains_deferred_css_fn(t) {
        return true;
    }
    parse_lp_strict(t, allow_negative, false).is_some()
}

fn is_valid_filter_fn(tok: &str, allow_negative_amount: bool) -> bool {
    let t = tok.trim();
    let Some(open) = t.find('(') else {
        return false;
    };
    if !t.ends_with(')') {
        return false;
    }
    let lname = t[..open].trim().to_ascii_lowercase();
    let inner = t[open + 1..t.len() - 1].trim();
    match lname.as_str() {
        "blur" => inner.is_empty() || is_valid_filter_length(inner, false),
        "brightness" | "contrast" | "grayscale" | "invert" | "opacity" | "saturate" | "sepia" => {
            if inner.is_empty() {
                return true;
            }
            if crate::css_math::contains_deferred_css_fn(inner) {
                return true;
            }
            let min_val = if allow_negative_amount { f32::NEG_INFINITY } else { 0.0 };
            if let Some(pct) = inner.strip_suffix('%') {
                parse_css_number(pct.trim()).is_some_and(|n| n >= min_val)
            } else {
                parse_css_number(inner).is_some_and(|n| n >= min_val)
            }
        }
        "hue-rotate" => {
            if inner.is_empty() {
                return true;
            }
            if has_percent_outside_quotes(inner) {
                return false;
            }
            if crate::css_math::contains_deferred_css_fn(inner) {
                return true;
            }
            is_valid_angle_token(inner)
        }
        "drop-shadow" => {
            if inner.is_empty() || has_percent_outside_quotes(inner) {
                return false;
            }
            let parts = split_css_tokens(inner);
            if parts.len() < 2 || parts.len() > 4 {
                return false;
            }
            let mut has_color = false;
            let mut color_at_end = false;
            let mut lengths: Vec<&str> = Vec::new();
            for (idx, p) in parts.iter().enumerate() {
                let is_color_candidate = !is_valid_filter_length(p, true)
                    && (Color::parse(p).is_some() || p.eq_ignore_ascii_case("currentcolor"));
                if is_color_candidate {
                    if has_color || (idx != 0 && idx + 1 != parts.len()) {
                        return false;
                    }
                    has_color = true;
                    color_at_end = idx + 1 == parts.len();
                } else {
                    if color_at_end {
                        return false;
                    }
                    lengths.push(p);
                }
            }
            if lengths.len() < 2 || lengths.len() > 3 {
                return false;
            }
            if !is_valid_filter_length(lengths[0], true) || !is_valid_filter_length(lengths[1], true)
            {
                return false;
            }
            if let Some(blur) = lengths.get(2) {
                if !is_valid_filter_length(blur, false) {
                    return false;
                }
            }
            true
        }
        "url" => !inner.is_empty(),
        _ => false,
    }
}

fn is_valid_filter_list(value: &str, allow_negative_amount: bool) -> bool {
    let t = value.trim();
    if t.is_empty() {
        return false;
    }
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    let tokens = split_css_tokens(t);
    !tokens.is_empty()
        && tokens
            .iter()
            .all(|tok| is_valid_filter_fn(tok, allow_negative_amount))
}

pub fn is_valid_filter_list_strict(value: &str) -> bool {
    is_valid_filter_list(value, false)
}

fn tokenize_grid_track_list(s: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut paren_depth = 0i32;
    let mut in_bracket = false;
    for ch in s.chars() {
        if in_bracket {
            if ch == '[' || ch == '(' || ch == ')' {
                return None;
            }
            cur.push(ch);
            if ch == ']' {
                in_bracket = false;
                out.push(std::mem::take(&mut cur));
            }
        } else if ch == '(' {
            paren_depth += 1;
            cur.push(ch);
        } else if ch == ')' {
            if paren_depth <= 0 {
                return None;
            }
            paren_depth -= 1;
            cur.push(ch);
        } else if ch == '[' && paren_depth == 0 {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            in_bracket = true;
            cur.push(ch);
        } else if ch == ']' && paren_depth == 0 {
            return None;
        } else if ch.is_whitespace() && paren_depth == 0 {
            if !cur.trim().is_empty() {
                out.push(cur.trim().to_string());
                cur.clear();
            }
        } else {
            cur.push(ch);
        }
    }
    if in_bracket || paren_depth != 0 {
        return None;
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    Some(out)
}

fn is_valid_line_names_group(tok: &str) -> bool {
    let Some(inner) = tok.strip_prefix('[').and_then(|s| s.strip_suffix(']')) else {
        return false;
    };
    for ident in inner.split_whitespace() {
        let low = ident.to_ascii_lowercase();
        if matches!(
            low.as_str(),
            "auto" | "span" | "inherit" | "initial" | "unset" | "revert" | "revert-layer" | "default"
        ) {
            return false;
        }
        if ident.starts_with("--") || ident.starts_with(|c: char| c.is_ascii_digit()) {
            return false;
        }
        if let Some(rest) = ident.strip_prefix('-') {
            if rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_digit()) {
                return false;
            }
        }
    }
    true
}

fn is_fixed_grid_breadth(tok: &str) -> bool {
    let t = tok.trim();
    if t.is_empty() {
        return false;
    }
    if t == "0" || t == "+0" || t == "-0" {
        return true;
    }
    if crate::css_math::contains_deferred_css_fn(t) {
        return true;
    }
    parse_lp_strict(t, false, false).is_some()
}

fn is_inflexible_grid_breadth(tok: &str) -> bool {
    let t = tok.trim();
    is_fixed_grid_breadth(t)
        || matches!(
            t.to_ascii_lowercase().as_str(),
            "auto" | "min-content" | "max-content"
        )
}

fn is_track_grid_breadth(tok: &str) -> bool {
    let t = tok.trim();
    if is_inflexible_grid_breadth(t) {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    if let Some(num) = lower.strip_suffix("fr") {
        return parse_css_number(num.trim()).is_some_and(|n| n >= 0.0);
    }
    false
}

fn split_two_top_level_args(inner: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut comma_idx: Option<usize> = None;
    for (i, ch) in inner.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                if depth <= 0 {
                    return None;
                }
                depth -= 1;
            }
            ',' if depth == 0 => {
                if comma_idx.is_some() {
                    return None;
                }
                comma_idx = Some(i);
            }
            _ => {}
        }
    }
    if depth != 0 || quote.is_some() || escaped {
        return None;
    }
    let idx = comma_idx?;
    Some((inner[..idx].trim(), inner[idx + 1..].trim()))
}

fn is_valid_grid_track_size(tok: &str) -> bool {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("minmax(") && t.ends_with(')') {
        let inner = &t[7..t.len() - 1];
        let Some((min_arg, max_arg)) = split_two_top_level_args(inner) else {
            return false;
        };
        return is_inflexible_grid_breadth(min_arg) && is_track_grid_breadth(max_arg);
    }
    if lower.starts_with("fit-content(") && t.ends_with(')') {
        let inner = t[12..t.len() - 1].trim();
        return !inner.contains(',') && is_fixed_grid_breadth(inner);
    }
    is_track_grid_breadth(t)
}

fn is_valid_auto_repeat_subtrack(tok: &str) -> bool {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("minmax(") && t.ends_with(')') {
        let inner = &t[7..t.len() - 1];
        let Some((min_arg, max_arg)) = split_two_top_level_args(inner) else {
            return false;
        };
        return is_inflexible_grid_breadth(min_arg) && is_track_grid_breadth(max_arg);
    }
    if lower.starts_with("fit-content(") && t.ends_with(')') {
        let inner = t[12..t.len() - 1].trim();
        return !inner.contains(',') && is_fixed_grid_breadth(inner);
    }
    is_inflexible_grid_breadth(t)
}

fn is_fixed_grid_track_size(tok: &str) -> bool {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("minmax(") && t.ends_with(')') {
        let inner = &t[7..t.len() - 1];
        let Some((min_arg, max_arg)) = split_two_top_level_args(inner) else {
            return false;
        };
        return (is_fixed_grid_breadth(min_arg) && is_track_grid_breadth(max_arg))
            || (is_inflexible_grid_breadth(min_arg) && is_fixed_grid_breadth(max_arg));
    }
    if lower.starts_with("repeat(") && t.ends_with(')') {
        let inner = &t[7..t.len() - 1];
        let Some((count_tok, sub_raw)) = split_two_top_level_args(inner) else {
            return false;
        };
        if !count_tok.parse::<u32>().is_ok_and(|n| n >= 1) {
            return false;
        }
        let Some(sub_tokens) = tokenize_grid_track_list(sub_raw) else {
            return false;
        };
        let mut tracks = 0usize;
        let mut prev_bracket = false;
        for st in &sub_tokens {
            if st.starts_with('[') {
                if prev_bracket || !is_valid_line_names_group(st) {
                    return false;
                }
                prev_bracket = true;
            } else {
                prev_bracket = false;
                tracks += 1;
                if !is_fixed_grid_track_size(st) {
                    return false;
                }
            }
        }
        return tracks >= 1;
    }
    is_fixed_grid_breadth(t)
}

fn is_valid_radial_size_arg(tok: &str) -> bool {
    let t = tok.trim();
    if t.is_empty() {
        return false;
    }
    let low = t.to_ascii_lowercase();
    if matches!(
        low.as_str(),
        "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner"
    ) {
        return true;
    }
    if t == "0" || t == "+0" || t == "-0" {
        return true;
    }
    if crate::css_math::contains_deferred_css_fn(t) {
        return true;
    }
    if let Some(pct) = t.strip_suffix('%') {
        return parse_css_number(pct.trim()).is_some_and(|n| n >= 0.0);
    }
    parse_lp_strict(t, false, false).is_some()
}

fn is_valid_image_fn_arg(arg: &str) -> bool {
    let t = arg.trim();
    if t.is_empty() {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if lower == "none" {
        return false;
    }
    if lower == "currentcolor" {
        return true;
    }
    if (lower.starts_with("url(") || lower.starts_with("light-dark(")) && t.ends_with(')') {
        return true;
    }
    if (lower.starts_with("rgb(")
        || lower.starts_with("rgba(")
        || lower.starts_with("hsl(")
        || lower.starts_with("hsla(")
        || lower.starts_with("oklch(")
        || lower.starts_with("oklab(")
        || lower.starts_with("lab(")
        || lower.starts_with("lch(")
        || lower.starts_with("color("))
        && lower.contains(" from ")
        && t.ends_with(')')
    {
        return true;
    }
    Color::parse(t).is_some()
}

fn is_valid_light_dark_image_arg(arg: &str) -> bool {
    let t = arg.trim();
    if t.is_empty() || t.starts_with('"') || t.starts_with('\'') {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    if lower == "none" {
        return true;
    }
    if lower.starts_with("image(") {
        return is_valid_background_image_layer(t);
    }
    (lower.starts_with("url(")
        || lower.starts_with("linear-gradient(")
        || lower.starts_with("repeating-linear-gradient(")
        || lower.starts_with("radial-gradient(")
        || lower.starts_with("repeating-radial-gradient(")
        || lower.starts_with("conic-gradient(")
        || lower.starts_with("repeating-conic-gradient(")
        || lower.starts_with("image-set(")
        || lower.starts_with("cross-fade("))
        && t.ends_with(')')
}

fn is_valid_background_image_layer(layer: &str) -> bool {
    let t = layer.trim();
    if t.is_empty() {
        return false;
    }
    let lower = t.to_ascii_lowercase();
    for prefix in ["radial-gradient(", "repeating-radial-gradient("] {
        if lower.starts_with(prefix) && t.ends_with(')') {
            let inner = &t[prefix.len()..t.len() - 1];
            let args = crate::values::split_top_level_commas(inner);
            if args.len() < 2 {
                return true;
            }
            let f_trim = args[0].trim();
            let f_low = f_trim.to_ascii_lowercase();
            let cut = [f_low.find(" at "), f_low.find(" in ")]
                .into_iter()
                .flatten()
                .min();
            let prelude = match cut {
                Some(pos) => f_trim[..pos].trim(),
                None => f_trim,
            };
            let p_tokens = split_css_tokens(prelude);
            if p_tokens.is_empty() {
                return true;
            }
            let p0 = p_tokens[0].to_ascii_lowercase();
            if p0 == "circle" {
                if p_tokens.len() > 2
                    || (p_tokens.len() == 2 && !is_valid_radial_size_arg(&p_tokens[1]))
                {
                    return false;
                }
            } else if p0 == "ellipse" {
                if p_tokens.len() > 3
                    || (p_tokens.len() == 2 && !is_valid_radial_size_arg(&p_tokens[1]))
                    || (p_tokens.len() == 3
                        && (!is_valid_radial_size_arg(&p_tokens[1])
                            || !is_valid_radial_size_arg(&p_tokens[2])))
                {
                    return false;
                }
            } else if p_tokens.len() == 1 && is_valid_radial_size_arg(&p_tokens[0]) {
                // single radius
            } else if p_tokens.len() == 2
                && is_valid_radial_size_arg(&p_tokens[0])
                && is_valid_radial_size_arg(&p_tokens[1])
            {
                // two radii
            } else if p_tokens
                .iter()
                .any(|tk| tk.starts_with('-') && parse_lp_strict(tk, true, false).is_some())
            {
                return false;
            }
            return true;
        }
    }
    if lower.starts_with("image(") && t.ends_with(')') {
        let inner = t[6..t.len() - 1].trim();
        let parts = crate::values::split_top_level_commas(inner);
        return parts.len() == 1 && is_valid_image_fn_arg(parts[0]);
    }
    if lower.starts_with("light-dark(") && t.ends_with(')') {
        let inner = t[11..t.len() - 1].trim();
        let parts = crate::values::split_top_level_commas(inner);
        return parts.len() == 2
            && is_valid_light_dark_image_arg(parts[0])
            && is_valid_light_dark_image_arg(parts[1]);
    }
    true
}

pub fn is_valid_background_image_value(value: &str) -> bool {
    let t = value.trim();
    if t.is_empty() {
        return false;
    }
    if crate::values::contains_sign_percentage(t) || !is_valid_gradient_value(t) {
        return false;
    }
    let layers = crate::values::split_top_level_commas(t);
    layers.iter().all(|l| is_valid_background_image_layer(l))
}

/// Operand kinds inside a `calc()` segment for mixed-unit rejection.
#[derive(Clone, Copy, PartialEq)]
enum CalcOperand {
    Percent,
    Angle,
    Length,
    PlainNumber,
}

#[derive(Clone, Copy, PartialEq)]
enum CalcContext {
    /// Linear/radial color stops (`<length-percentage>` positions).
    StopLengthPercentage,
    /// Conic color stops (`<angle-percentage>` positions).
    StopAnglePercentage,
    /// Radial prelude sizes (`<length-percentage>`).
    PreludeSize,
    /// Linear-gradient angles and conic `from` angles (`<angle>` only).
    AngleOnly,
}

/// Scans one `calc()` body for `+`/`-` operand mixing that CSS calc
/// forbids in the given context (e.g. `calc(50% + 30deg)` in a linear
/// stop, `calc(50% + 0)` anywhere). `*`/`/` scaling (`calc(100% / 2)`)
/// stays valid.
fn calc_has_mixed_percent(seg: &str, context: CalcContext) -> bool {
    let bytes = seg.as_bytes();
    let mut operands: Vec<(CalcOperand, Option<u8>)> = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        let starts_number = b.is_ascii_digit()
            || (b == b'.' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit())
            || ((b == b'-' || b == b'+')
                && i + 1 < bytes.len()
                && (bytes[i + 1].is_ascii_digit() || bytes[i + 1] == b'.'));
        if starts_number {
            if b == b'-' || b == b'+' {
                i += 1;
            }
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let mut kind = CalcOperand::PlainNumber;
            if i < bytes.len() && bytes[i] == b'%' {
                kind = CalcOperand::Percent;
                i += 1;
            } else if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let unit = &seg[start..i];
                kind = if matches!(
                    unit.to_ascii_lowercase().as_str(),
                    "deg" | "grad" | "rad" | "turn"
                ) {
                    CalcOperand::Angle
                } else {
                    CalcOperand::Length
                };
            }
            let mut j = i;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let op = if j < bytes.len() && matches!(bytes[j], b'*' | b'/' | b'+' | b'-') {
                Some(bytes[j])
            } else {
                None
            };
            operands.push((kind, op));
        } else {
            i += 1;
        }
    }
    if context == CalcContext::AngleOnly
        && operands.iter().any(|(k, _)| *k == CalcOperand::Percent)
    {
        return true;
    }
    for pair in operands.windows(2) {
        if matches!(pair[0].1, Some(b'+') | Some(b'-')) {
            let (a, b) = (pair[0].0, pair[1].0);
            if a == b {
                continue;
            }
            let pair_ok = match context {
                CalcContext::StopLengthPercentage | CalcContext::PreludeSize => {
                    matches!(
                        (a, b),
                        (CalcOperand::Percent, CalcOperand::Length)
                            | (CalcOperand::Length, CalcOperand::Percent)
                    )
                }
                CalcContext::StopAnglePercentage => {
                    matches!(
                        (a, b),
                        (CalcOperand::Percent, CalcOperand::Angle)
                            | (CalcOperand::Angle, CalcOperand::Percent)
                    )
                }
                CalcContext::AngleOnly => false,
            };
            if !pair_ok {
                return true;
            }
        }
    }
    false
}

/// Matching `)` for the `(` at `open` in `s` (quote-aware).
fn matching_paren_str(s: &str, open: usize) -> Option<usize> {
    let bytes = s.as_bytes();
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

/// Validates every gradient function in `value`: `at <position>` preludes
/// must be strict two/four-value CSS `<position>`s (no three-value form),
/// and `calc()` color-stop/from positions must not mix percentages with
/// angles, lengths, or plain numbers under `+`/`-`.
pub fn is_valid_gradient_value(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    const GRADIENTS: [&str; 6] = [
        "linear-gradient(",
        "repeating-linear-gradient(",
        "radial-gradient(",
        "repeating-radial-gradient(",
        "conic-gradient(",
        "repeating-conic-gradient(",
    ];
    let mut search_from = 0usize;
    while let Some(rel) = GRADIENTS
        .iter()
        .filter_map(|name| lower[search_from..].find(name).map(|p| (p + search_from, *name)))
        .min_by_key(|(p, _)| *p)
    {
        let (fn_start, name) = rel;
        let open = fn_start + name.len() - 1;
        let Some(close) = matching_paren_str(value, open) else {
            return false;
        };
        let inner = &value[open + 1..close];
        let is_conic = name.contains("conic");
        let is_radial = name.contains("radial");
        let args = crate::values::split_top_level_commas(inner);
        // Per-argument calc() unit-mixing checks by argument role.
        for (arg_idx, arg) in args.iter().enumerate() {
            let tokens = split_css_tokens(arg.trim());
            if tokens.is_empty() {
                continue;
            }
            let at_idx = tokens.iter().position(|t| t.eq_ignore_ascii_case("at"));
            let from_idx = tokens.iter().position(|t| t.eq_ignore_ascii_case("from"));
            let first_lower = tokens[0].to_ascii_lowercase();
            let is_angle_token = first_lower.starts_with("calc(")
                || first_lower.ends_with("deg")
                || first_lower.ends_with("rad")
                || first_lower.ends_with("grad")
                || first_lower.ends_with("turn");
            let is_prelude = arg_idx == 0
                && (at_idx.is_some()
                    || from_idx.is_some()
                    || is_radial
                    || first_lower == "to"
                    || is_angle_token);
            let from_before_at = match (from_idx, at_idx) {
                (Some(_), None) => true,
                (Some(f), Some(a)) => f < a,
                (None, _) => false,
            };
            let context = if is_prelude {
                if is_conic && from_before_at {
                    CalcContext::AngleOnly
                } else if is_radial {
                    CalcContext::PreludeSize
                } else if is_conic {
                    // Conic prelude without `from` (bare `at ...`): positions
                    // are length-percentages.
                    CalcContext::PreludeSize
                } else {
                    CalcContext::AngleOnly
                }
            } else if is_conic {
                CalcContext::StopAnglePercentage
            } else {
                CalcContext::StopLengthPercentage
            };
            let arg_lower = arg.to_ascii_lowercase();
            let mut ci = 0usize;
            while let Some(cp) = arg_lower[ci..].find("calc(") {
                let copen = ci + cp + 4;
                let Some(cclose) = matching_paren_str(arg, copen) else {
                    return false;
                };
                if calc_has_mixed_percent(&arg[copen + 1..cclose], context) {
                    return false;
                }
                ci = cclose + 1;
            }
        }
        if name.contains("radial") || name.contains("conic") {
            if let Some(first) = args.first() {
                let tokens = split_css_tokens(first.trim());
                if let Some(at_idx) = tokens.iter().position(|t| t.eq_ignore_ascii_case("at")) {
                    let pos_tokens = &tokens[at_idx + 1..];
                    if pos_tokens.is_empty()
                        || !is_strict_position_tokens(pos_tokens, false)
                    {
                        return false;
                    }
                }
            }
        }
        search_from = close + 1;
    }
    true
}

/// `background` shorthand: a color may appear only in the final layer, and
/// embedded gradients must satisfy the gradient-position rules.
pub fn is_valid_background_shorthand_value(value: &str) -> bool {
    let t = value.trim();
    if t.is_empty() {
        return false;
    }
    if crate::values::contains_sign_percentage(t) || !is_valid_gradient_value(t) {
        return false;
    }
    let layers = crate::values::split_top_level_commas(t);
    let last = layers.len().saturating_sub(1);
    for (idx, layer) in layers.iter().enumerate() {
        if idx == last {
            break;
        }
        for tok in split_css_tokens(layer) {
            if is_bare_color_token(&tok) {
                return false;
            }
        }
    }
    true
}

fn is_bare_color_token(tok: &str) -> bool {
    let lower = tok.to_ascii_lowercase();
    if lower.starts_with("rgb(")
        || lower.starts_with("rgba(")
        || lower.starts_with("hsl(")
        || lower.starts_with("hsla(")
        || lower.starts_with("hwb(")
        || lower.starts_with("lab(")
        || lower.starts_with("lch(")
        || lower.starts_with("oklch(")
        || lower.starts_with("oklab(")
        || lower.starts_with("color(")
        || lower.starts_with("color-mix(")
    {
        return true;
    }
    if tok.starts_with('#') {
        return tok.len() > 1 && tok[1..].chars().all(|c| c.is_ascii_hexdigit());
    }
    crate::values::contains_currentcolor(tok) || Color::parse(tok).is_some()
}

// ---------------------------------------------------------------------------
// Strict CSS `<position>` grammar (shared parser)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum PosTok {
    XKw,
    YKw,
    Center,
    Lp,
}

fn pos_tok_class(tok: &str) -> Option<PosTok> {
    match tok.trim().to_ascii_lowercase().as_str() {
        "left" | "right" => Some(PosTok::XKw),
        "top" | "bottom" => Some(PosTok::YKw),
        "center" => Some(PosTok::Center),
        _ => {
            if parse_lp_strict(tok.trim(), true, false).is_some() {
                Some(PosTok::Lp)
            } else {
                None
            }
        }
    }
}

fn pos_axis(c: PosTok) -> Option<bool> {
    match c {
        PosTok::XKw => Some(true),
        PosTok::YKw => Some(false),
        _ => None,
    }
}

/// One `<position>` layer: 1 or 2 values always allowed; 3 values only when
/// `allow_three` (the `background-position` grammar); 4 values are
/// keyword+offset pairs on distinct axes.
fn is_strict_position_tokens(tokens: &[String], allow_three: bool) -> bool {
    let classes: Vec<PosTok> = tokens.iter().filter_map(|t| pos_tok_class(t)).collect();
    if classes.len() != tokens.len() {
        return false;
    }
    match tokens.len() {
        1 => true,
        2 => {
            let (a, b) = (classes[0], classes[1]);
            match (a, b) {
                (PosTok::Lp, PosTok::Lp) => true,
                (PosTok::Lp, PosTok::YKw | PosTok::Center) => true,
                (PosTok::XKw | PosTok::Center, PosTok::Lp) => true,
                (PosTok::Lp, _) => false,
                (_, PosTok::Lp) => false,
                (x, y) => x == PosTok::Center || y == PosTok::Center || pos_axis(x) != pos_axis(y),
            }
        }
        3 => {
            if !allow_three {
                return false;
            }
            let (a, b, c) = (classes[0], classes[1], classes[2]);
            match (a, b, c) {
                // `<edge> <offset> <edge|center>`
                (PosTok::XKw | PosTok::YKw, PosTok::Lp, PosTok::XKw | PosTok::YKw | PosTok::Center) => {
                    c == PosTok::Center || pos_axis(a) != pos_axis(c)
                }
                // `<edge|center> <edge> <offset>`
                (PosTok::XKw | PosTok::YKw | PosTok::Center, PosTok::XKw | PosTok::YKw, PosTok::Lp) => {
                    a == PosTok::Center || pos_axis(a) != pos_axis(b)
                }
                _ => false,
            }
        }
        4 => {
            let (a, b, c, d) = (classes[0], classes[1], classes[2], classes[3]);
            matches!((a, b, c, d), (PosTok::XKw | PosTok::YKw, PosTok::Lp, PosTok::XKw | PosTok::YKw, PosTok::Lp))
                && pos_axis(a) != pos_axis(c)
        }
        _ => false,
    }
}

fn is_strict_position_str(value: &str, allow_three: bool, allow_list: bool) -> bool {
    let layers = crate::values::split_top_level_commas(value.trim());
    if !allow_list && layers.len() > 1 {
        return false;
    }
    layers.iter().all(|layer| {
        let tokens = split_css_tokens(layer.trim());
        !tokens.is_empty() && is_strict_position_tokens(&tokens, allow_three)
    })
}

/// `background-position` (full 1–4 value grammar, comma lists allowed).
pub fn is_valid_background_position_value(value: &str) -> bool {
    is_strict_position_str(value, true, true)
}

/// `object-position` / `perspective-origin` (no three-value form, single).
pub fn is_valid_object_position_value(value: &str) -> bool {
    is_strict_position_str(value, false, false)
}

/// Alias used by gradient/clip-path `at <position>` validation.
pub fn is_valid_perspective_origin_value(value: &str) -> bool {
    is_strict_position_str(value, false, false)
}

/// `mask-position` (no three-value form, comma lists allowed).
pub fn is_valid_mask_position_value(value: &str) -> bool {
    is_strict_position_str(value, false, true)
}

/// `transform-origin`: a 1–2 value position plus an optional Z `<length>`
/// (percentages and keywords are not valid Z offsets).
pub fn is_valid_transform_origin_value(value: &str) -> bool {
    let t = value.trim();
    if t.is_empty() || crate::values::split_top_level_commas(t).len() > 1 {
        return false;
    }
    let tokens = split_css_tokens(t);
    match tokens.len() {
        1 | 2 => is_strict_position_tokens(&tokens, false),
        3 => {
            is_strict_position_tokens(&tokens[..2], false) && is_valid_z_length_token(&tokens[2])
        }
        _ => false,
    }
}

fn is_valid_z_length_token(tok: &str) -> bool {
    let t = tok.trim();
    if t.contains('%') {
        return false;
    }
    parse_lp_strict(t, true, false).is_some()
}

// ---------------------------------------------------------------------------
// Phase 5: individual transforms & CSS Motion Path
// ---------------------------------------------------------------------------

/// Removes balanced `name(...)` subexpressions (e.g. `sign(...)`) from a
/// `calc()` body so unit checks only see the outer arithmetic.
fn strip_named_calc_subexprs(inner: &str, name: &str) -> String {
    let lower = inner.to_ascii_lowercase();
    let mut out = String::with_capacity(inner.len());
    let mut i = 0;
    let needle = format!("{name}(");
    while i < inner.len() {
        if lower[i..].starts_with(&needle) {
            let bytes = inner.as_bytes();
            let mut depth = 0i32;
            let mut j = i + needle.len() - 1;
            let mut quote: Option<u8> = None;
            while j < bytes.len() {
                let b = bytes[j];
                match quote {
                    Some(q) => {
                        if b == q {
                            quote = None;
                        }
                    }
                    None => match b {
                        b'\'' | b'"' => quote = Some(b),
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    },
                }
                j += 1;
            }
            i = (j + 1).min(inner.len());
            out.push_str(" 0 ");
            continue;
        }
        let ch_len = inner[i..].chars().next().map_or(1, |c| c.len_utf8());
        out.push_str(&inner[i..i + ch_len]);
        i += ch_len;
    }
    out
}

/// Checks every dimension token in a `calc()` body uses an allowed unit
/// (function names and `sign()`/`progress()` subexpressions are skipped).
fn calc_units_allowed(inner: &str, allowed: &[&str]) -> bool {
    // `sign(<percentage>)` is a type error in number/angle contexts
    // (sign of a percentage is not a <number>), unlike sign(lengths).
    {
        let lower = inner.to_ascii_lowercase();
        let mut search_from = 0usize;
        while let Some(rel) = lower[search_from..].find("sign(") {
            let open = search_from + rel + 5 - 1;
            let bytes = inner.as_bytes();
            let mut depth = 0i32;
            let mut j = open;
            let mut quote: Option<u8> = None;
            while j < bytes.len() {
                let b = bytes[j];
                match quote {
                    Some(q) => {
                        if b == q {
                            quote = None;
                        }
                    }
                    None => match b {
                        b'\'' | b'"' => quote = Some(b),
                        b'(' => depth += 1,
                        b')' => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    },
                }
                j += 1;
            }
            if inner[open..j.min(inner.len())].contains('%') {
                return false;
            }
            search_from = (j + 1).min(inner.len());
        }
    }
    let stripped = strip_named_calc_subexprs(
        &strip_named_calc_subexprs(inner, "sign"),
        "progress",
    );
    let chars: Vec<char> = stripped.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_alphabetic() || c == '_' {
            // Function name or stray identifier: skip the name (+ parens
            // are handled by continuing the scan for numbers inside).
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '-' || chars[i] == '_')
            {
                i += 1;
            }
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            // Number then unit.
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '%') {
                i += 1;
            }
            let unit: String = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
            if !unit.is_empty() && !allowed.contains(&unit.as_str()) {
                return false;
            }
            continue;
        }
        i += 1;
    }
    true
}

fn math_fn_inner(tok: &str) -> Option<String> {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    for name in ["calc(", "min(", "max(", "clamp("] {
        if lower.starts_with(name) && t.ends_with(')') {
            return Some(t[name.len()..t.len() - 1].to_string());
        }
    }
    None
}

fn is_angle_token_css(tok: &str) -> bool {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("random(") {
        return true;
    }
    if let Some(inner) = math_fn_inner(t) {
        return calc_units_allowed(&inner, &["deg", "grad", "rad", "turn"]);
    }
    // Plain angles need an explicit unit (unitless `0` is a <number>,
    // which matters for axis detection in `rotate`).
    for suffix in ["deg", "grad", "rad", "turn"] {
        if let Some(num) = lower.strip_suffix(suffix) {
            return parse_css_number(num.trim()).is_some();
        }
    }
    false
}

fn is_number_percentage_token_css(tok: &str) -> bool {
    let t = tok.trim();
    if parse_css_number(t).is_some() {
        return true;
    }
    if let Some(pct) = t.strip_suffix('%') {
        if parse_css_number(pct.trim()).is_some() {
            return true;
        }
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("random(") {
        return true;
    }
    match math_fn_inner(t) {
        Some(inner) => calc_units_allowed(&inner, &["%"]),
        None => false,
    }
}

fn is_lp_token_motion(tok: &str, allow_negative: bool) -> bool {
    if parse_lp_strict(tok, allow_negative, false).is_some() {
        return true;
    }
    crate::css_math::contains_deferred_css_fn(tok.trim())
}

/// `translate`: `none | <lp> [<lp> [<length>]]` (Z accepts lengths only).
pub fn is_valid_translate_value(value: &str) -> bool {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    let tokens = split_css_tokens(t);
    if tokens.is_empty() || tokens.len() > 3 {
        return false;
    }
    tokens.iter().enumerate().all(|(idx, tok)| {
        if idx == 2 {
            // Z component: `<length>` only (no percentages).
            if tok.contains('%') {
                return false;
            }
            match parse_lp_strict(tok, true, false) {
                Some(LengthPercentage::Percent(_)) => false,
                Some(_) => true,
                None => crate::css_math::contains_deferred_css_fn(tok),
            }
        } else {
            is_lp_token_motion(tok, true)
        }
    })
}

/// `scale`: `none | <number-percentage>{1,3}`.
pub fn is_valid_scale_value(value: &str) -> bool {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    let tokens = split_css_tokens(t);
    !tokens.is_empty()
        && tokens.len() <= 3
        && tokens.iter().all(|tok| is_number_percentage_token_css(tok))
}

/// `rotate`: `none | <angle> | [x|y|z | <number>{3}] <angle>`.
pub fn is_valid_rotate_value(value: &str) -> bool {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    let tokens = split_css_tokens(t);
    if tokens.is_empty() || tokens.len() > 4 {
        return false;
    }
    let angle_idx: Vec<usize> = tokens
        .iter()
        .enumerate()
        .filter(|(_, tok)| is_angle_token_css(tok))
        .map(|(idx, _)| idx)
        .collect();
    if angle_idx.len() != 1 {
        return false;
    }
    let ai = angle_idx[0];
    let axis: Vec<&String> = tokens
        .iter()
        .enumerate()
        .filter(|(idx, _)| *idx != ai)
        .map(|(_, tok)| tok)
        .collect();
    // The angle must lead or trail the axis part.
    if ai != 0 && ai != tokens.len() - 1 {
        return false;
    }
    match axis.len() {
        0 => true,
        1 => matches!(
            axis[0].to_ascii_lowercase().as_str(),
            "x" | "y" | "z"
        ),
        3 => axis
            .iter()
            .all(|tok| parse_css_number(tok).is_some()),
        _ => false,
    }
}

/// `transform-box`: a single reference-box keyword.
pub fn is_valid_transform_box_value(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "content-box" | "border-box" | "fill-box" | "stroke-box" | "view-box"
    )
}

/// `offset-distance`: a single `<length-percentage>`.
pub fn is_valid_offset_distance_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    tokens.len() == 1 && is_lp_token_motion(&tokens[0], true)
}

/// `offset-rotate`: `auto [<angle>] | reverse [<angle>] | [<angle>] [auto|reverse]`.
pub fn is_valid_offset_rotate_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    let is_kw = |t: &str| {
        t.eq_ignore_ascii_case("auto") || t.eq_ignore_ascii_case("reverse")
    };
    match tokens.as_slice() {
        [only] => is_kw(only) || is_angle_token_css(only),
        [a, b] => {
            (is_kw(a) && is_angle_token_css(b)) || (is_angle_token_css(a) && is_kw(b))
        }
        _ => false,
    }
}

/// `offset-anchor`: `auto | <position>`.
pub fn is_valid_offset_anchor_value(value: &str) -> bool {
    let t = value.trim();
    t.eq_ignore_ascii_case("auto") || is_strict_position_str(t, false, false)
}

/// `offset-position`: `normal | auto | <position>`.
pub fn is_valid_offset_position_value(value: &str) -> bool {
    let t = value.trim();
    t.eq_ignore_ascii_case("normal")
        || t.eq_ignore_ascii_case("auto")
        || is_strict_position_str(t, false, false)
}

/// Validates (lightly) a `shape()` function for `offset-path`: a leading
/// `from <lp> <lp>` segment followed by known drawing commands.
/// shortcut: full Shapes 2 grammar checks are deferred; the checks here
/// cover the malformed forms WPT rejects (missing `from`, empty segments,
/// unknown commands, stray tokens after `close`/`with`).
fn is_valid_shape_function_value(tok: &str) -> bool {
    let Some(inner) = shape_fn_inner(tok.trim(), "shape") else {
        return false;
    };
    if inner.trim().is_empty() {
        return false;
    }
    let segments = crate::values::split_top_level_commas(inner);
    if segments.len() < 2 {
        return false;
    }
    if segments.iter().any(|s| s.trim().is_empty()) {
        return false;
    }
    for (idx, seg) in segments.iter().enumerate() {
        let tokens = split_css_tokens(seg.trim());
        if tokens.is_empty() {
            return false;
        }
        let head = tokens[0].to_ascii_lowercase();
        if idx == 0 {
            // Optional fill-rule keyword may precede `from`.
            let from_at = if head == "evenodd" || head == "nonzero" {
                if tokens.get(1).is_some_and(|t| t.eq_ignore_ascii_case("from")) {
                    1
                } else {
                    return false;
                }
            } else if head == "from" {
                0
            } else {
                return false;
            };
            if tokens.len() < from_at + 3 {
                return false;
            }
            if !is_lp_token_motion(&tokens[from_at + 1], true)
                || !is_lp_token_motion(&tokens[from_at + 2], true)
            {
                return false;
            }
            continue;
        }
        if !matches!(
            head.as_str(),
            "move" | "line" | "curve" | "smooth" | "arc" | "hline" | "vline" | "close"
        ) {
            return false;
        }
        if head == "close" && tokens.len() != 1 {
            return false;
        }
        if (head == "hline" || head == "vline") && tokens.len() >= 2 {
            let rel = tokens[1].to_ascii_lowercase();
            if rel != "to" && rel != "by" {
                return false;
            }
        }
        // `with` takes one or two control-point tokens before an optional `/`.
        if let Some(wpos) = tokens.iter().position(|t| t.eq_ignore_ascii_case("with")) {
            let mut count = 0usize;
            for t in &tokens[wpos + 1..] {
                if *t == "/" {
                    break;
                }
                count += 1;
            }
            if count == 0 || count > 2 {
                return false;
            }
        }
        if tokens.iter().any(|t| t.eq_ignore_ascii_case("via")) {
            return false;
        }
    }
    true
}

/// Parses a `ray()` body into its canonical serialization.
fn parse_ray_shape(inner: &str) -> Option<String> {
    let tokens = split_css_tokens(inner.trim());
    if tokens.is_empty() {
        return None;
    }
    let at_idx = tokens.iter().position(|t| t.eq_ignore_ascii_case("at"));
    let (pre, post): (&[String], &[String]) = match at_idx {
        Some(idx) => (&tokens[..idx], &tokens[idx + 1..]),
        None => (&tokens[..], &[]),
    };
    // Post-`at` tokens start with the position; trailing angle/size/contain
    // keywords may follow it (`ray(0deg at center center sides)`).
    let mut angle: Option<String> = None;
    let mut size: Option<String> = None;
    let mut contain = false;
    let classify = |tok: &str, angle: &mut Option<String>, size: &mut Option<String>, contain: &mut bool| -> bool {
        let lower = tok.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "closest-side" | "farthest-side" | "closest-corner" | "farthest-corner" | "sides"
        ) {
            if size.is_some() {
                return false;
            }
            *size = Some(lower);
            true
        } else if lower == "contain" {
            if *contain {
                return false;
            }
            *contain = true;
            true
        } else if is_angle_token_css(tok) {
            if angle.is_some() {
                return false;
            }
            *angle = Some(tok.trim().to_string());
            true
        } else {
            false
        }
    };
    for tok in pre {
        if !classify(tok, &mut angle, &mut size, &mut contain) {
            return None;
        }
    }
    let mut pos_tokens: Vec<String> = Vec::new();
    let mut rest = post;
    if at_idx.is_some() {
        // Consume a maximal leading run of position tokens.
        let pos_kw = |t: &str| {
            matches!(
                t.to_ascii_lowercase().as_str(),
                "left" | "right" | "top" | "bottom" | "center"
            )
        };
        let mut consumed = 0usize;
        while consumed < rest.len()
            && consumed < 4
            && (pos_kw(&rest[consumed]) || is_lp_token_motion(&rest[consumed], true))
            && !is_angle_token_css(&rest[consumed])
        {
            pos_tokens.push(rest[consumed].clone());
            consumed += 1;
        }
        rest = &post[consumed..];
    }
    for tok in rest {
        if !classify(tok, &mut angle, &mut size, &mut contain) {
            return None;
        }
    }
    let angle = angle?;
    if at_idx.is_some() && !is_strict_position_tokens(&pos_tokens, false) {
        return None;
    }
    let mut parts: Vec<String> = vec![angle];
    if let Some(sz) = &size {
        if sz != "closest-side" {
            parts.push(sz.clone());
        }
    }
    if contain {
        parts.push("contain".to_string());
    }
    let mut body = parts.join(" ");
    if at_idx.is_some() {
        let pos = canonicalize_position_tokens(&pos_tokens)?;
        body.push_str(&format!(" at {pos}"));
    }
    Some(format!("ray({body})"))
}

fn parse_offset_path_shape_token(tok: &str) -> Option<String> {
    let t = tok.trim();
    let lower = t.to_ascii_lowercase();
    if lower == "none" {
        return Some("none".to_string());
    }
    if lower.starts_with("shape(") {
        return is_valid_shape_function_value(t).then(|| t.to_string());
    }
    if lower.starts_with("ray(") {
        let inner = shape_fn_inner(t, "ray")?;
        return parse_ray_shape(inner);
    }
    if lower.starts_with("path(") {
        // `offset-path` forbids a fill-rule argument.
        let inner = shape_fn_inner(t, "path")?;
        if crate::values::split_top_level_commas(inner).len() != 1 {
            return None;
        }
        return parse_path_shape(t);
    }
    parse_basic_shape_token(t)
}

/// Canonicalizes an `offset-path` value (box keyword normalized last,
/// `none`, `url()`, `path()` without fill-rule, shapes, `ray()`).
pub fn parse_offset_path_value(value: &str) -> Option<String> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("none") {
        return Some("none".to_string());
    }
    let tokens = split_css_tokens(t);
    match tokens.as_slice() {
        [only] => {
            let lower = only.to_ascii_lowercase();
            if GEOMETRY_BOXES.contains(&lower.as_str()) {
                Some(lower)
            } else {
                parse_offset_path_shape_token(only)
            }
        }
        [first, second] => {
            let f_lower = first.to_ascii_lowercase();
            let s_lower = second.to_ascii_lowercase();
            if GEOMETRY_BOXES.contains(&s_lower.as_str()) {
                let shape = parse_offset_path_shape_token(first)?;
                Some(format!("{shape} {s_lower}"))
            } else if GEOMETRY_BOXES.contains(&f_lower.as_str()) {
                let shape = parse_offset_path_shape_token(second)?;
                Some(format!("{shape} {f_lower}"))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// `offset-path` validity (see [`parse_offset_path_value`]).
pub fn is_valid_offset_path_value(value: &str) -> bool {
    parse_offset_path_value(value).is_some()
}

/// Decoded `offset` shorthand components.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OffsetShorthandParts {
    pub position: Option<String>,
    pub path: Option<String>,
    pub distance: Option<String>,
    pub rotate: Option<String>,
    pub anchor: Option<String>,
}

fn offset_path_token_kind(tok: &str) -> bool {
    let lower = tok.trim().to_ascii_lowercase();
    if lower == "none" || GEOMETRY_BOXES.contains(&lower.as_str()) {
        return true;
    }
    ["path(", "ray(", "circle(", "ellipse(", "inset(", "polygon(", "xywh(", "rect(", "shape(", "url("]
        .iter()
        .any(|p| lower.starts_with(p))
}

/// Parses the `offset` shorthand:
/// `[ <offset-position>? [ <offset-path> [<offset-distance> || <offset-rotate>]? ]? ] [ / <offset-anchor> ]?`.
pub fn parse_offset_shorthand_value(value: &str) -> Option<OffsetShorthandParts> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    // Split the anchor suffix at a standalone `/` token.
    let tokens = split_css_tokens(t);
    let slash_idx = tokens.iter().position(|tok| tok == "/");
    let (main_tokens, anchor_tokens): (&[String], &[String]) = match slash_idx {
        Some(idx) => (&tokens[..idx], &tokens[idx + 1..]),
        None => (&tokens[..], &[]),
    };
    if main_tokens.is_empty() {
        return None;
    }
    let mut parts = OffsetShorthandParts::default();
    if slash_idx.is_some() {
        if anchor_tokens.is_empty() {
            return None;
        }
        let anchor = anchor_tokens.join(" ");
        if !is_valid_offset_anchor_value(&anchor) {
            return None;
        }
        parts.anchor = Some(anchor);
    }
    // Locate the path token (if any); everything before it is the position.
    let path_idx = main_tokens.iter().position(|tok| offset_path_token_kind(tok));
    let (pos_tokens, rest_tokens): (&[String], &[String]) = match path_idx {
        Some(idx) => (&main_tokens[..idx], &main_tokens[idx..]),
        None => (main_tokens, &[]),
    };
    if !pos_tokens.is_empty() {
        let pos = pos_tokens.join(" ");
        if !is_valid_offset_position_value(&pos) {
            return None;
        }
        parts.position = Some(pos);
    }
    if rest_tokens.is_empty() {
        return if parts.position.is_some() || parts.anchor.is_some() {
            Some(parts)
        } else {
            None
        };
    }
    // Path token plus an optional trailing coordinate-box keyword.
    let mut consumed = 1usize;
    let mut path_str = rest_tokens[0].clone();
    if rest_tokens.len() > 1 {
        let next_lower = rest_tokens[1].to_ascii_lowercase();
        if GEOMETRY_BOXES.contains(&next_lower.as_str()) {
            path_str = format!("{path_str} {next_lower}");
            consumed = 2;
        }
    }
    if !is_valid_offset_path_value(&path_str) {
        return None;
    }
    parts.path = Some(path_str);
    // Remaining tokens: one distance and/or one (contiguous) rotate run.
    let tail = &rest_tokens[consumed..];
    let mut i = 0usize;
    while i < tail.len() {
        let tok = &tail[i];
        if parts.distance.is_none() && is_lp_token_motion(tok, true) && !is_angle_token_css(tok) {
            if !is_valid_offset_distance_value(tok) {
                return None;
            }
            parts.distance = Some(tok.clone());
            i += 1;
            continue;
        }
        if parts.rotate.is_some() {
            return None;
        }
        // Rotate run: keyword, angle, or keyword+angle / angle+keyword.
        let is_kw = tok.eq_ignore_ascii_case("auto") || tok.eq_ignore_ascii_case("reverse");
        let is_ang = is_angle_token_css(tok);
        if !is_kw && !is_ang {
            return None;
        }
        let mut run: Vec<String> = vec![tok.clone()];
        if i + 1 < tail.len() {
            let next = &tail[i + 1];
            let next_kw = next.eq_ignore_ascii_case("auto") || next.eq_ignore_ascii_case("reverse");
            let next_ang = is_angle_token_css(next);
            if (is_kw && next_ang) || (is_ang && next_kw) {
                run.push(next.clone());
                i += 1;
            }
        }
        let rotate = run.join(" ");
        if !is_valid_offset_rotate_value(&rotate) {
            return None;
        }
        parts.rotate = Some(rotate);
        i += 1;
    }
    Some(parts)
}

/// `offset` shorthand validity.
pub fn is_valid_offset_value(value: &str) -> bool {
    parse_offset_shorthand_value(value).is_some()
}

// ---------------------------------------------------------------------------
// `background-size` / `mask-size`
// ---------------------------------------------------------------------------

fn is_valid_size_token(tok: &str) -> bool {
    let t = tok.trim();
    t.eq_ignore_ascii_case("auto")
        || crate::css_math::contains_deferred_css_fn(t)
        || parse_lp_strict(t, false, false).is_some()
}

/// `cover`/`contain` alone, or 1–2 non-negative `<length-percentage>`/`auto`
/// per comma-separated layer.
pub fn is_valid_background_size_value(value: &str) -> bool {
    let layers = crate::values::split_top_level_commas(value.trim());
    !layers.is_empty()
        && layers.iter().all(|layer| {
            let tokens = split_css_tokens(layer.trim());
            match tokens.len() {
                1 => {
                    tokens[0].eq_ignore_ascii_case("cover")
                        || tokens[0].eq_ignore_ascii_case("contain")
                        || is_valid_size_token(&tokens[0])
                }
                2 => tokens.iter().all(|t| is_valid_size_token(t)),
                _ => false,
            }
        })
}

/// Canonicalizes one already-validated size layer: `cover`/`contain` stay,
/// `auto auto` collapses to `auto`, a lone non-`auto` dimension gains
/// ` auto` (`1px` → `1px auto` per CSSOM).
pub fn canonicalize_background_size_layer(layer: &str) -> String {
    let tokens = split_css_tokens(layer.trim());
    match tokens.as_slice() {
        [only] => {
            let lower = only.to_ascii_lowercase();
            if lower == "cover" || lower == "contain" || lower == "auto" {
                lower
            } else {
                format!("{} auto", tokens[0])
            }
        }
        [a, b] => {
            if a.eq_ignore_ascii_case("auto") && b.eq_ignore_ascii_case("auto") {
                "auto".to_string()
            } else {
                format!("{a} {b}")
            }
        }
        _ => layer.trim().to_string(),
    }
}

// ---------------------------------------------------------------------------
// Multi-layer repeat / clip / blend-mode lists
// ---------------------------------------------------------------------------

const REPEAT_SINGLE: [&str; 6] = ["repeat", "no-repeat", "repeat-x", "repeat-y", "space", "round"];
const REPEAT_PAIR: [&str; 4] = ["repeat", "no-repeat", "space", "round"];

/// Canonicalizes a `background-repeat`/`mask-repeat` list: single keywords
/// and two-value `<repeat-style>` pairs per comma-separated layer.
pub fn canonicalize_repeat_list(value: &str) -> Option<String> {
    let layers = crate::values::split_top_level_commas(value.trim());
    let mut out = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens = split_css_tokens(layer.trim());
        match tokens.as_slice() {
            [only] => {
                let lower = only.to_ascii_lowercase();
                if REPEAT_SINGLE.contains(&lower.as_str()) {
                    out.push(lower);
                } else {
                    return None;
                }
            }
            [first, second] => {
                let a = first.to_ascii_lowercase();
                let b = second.to_ascii_lowercase();
                if REPEAT_PAIR.contains(&a.as_str()) && REPEAT_PAIR.contains(&b.as_str()) {
                    out.push(format!("{a} {b}"));
                } else {
                    return None;
                }
            }
            _ => return None,
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join(", "))
    }
}

/// Canonicalizes a `background-clip` list. Per layer: one box keyword,
/// `text` alone, or the `border-area text` pair (either order).
pub fn canonicalize_background_clip_list(value: &str) -> Option<String> {
    const BOXES: [&str; 4] = ["border-box", "padding-box", "content-box", "border-area"];
    let layers = crate::values::split_top_level_commas(value.trim());
    let mut out = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens: Vec<String> = split_css_tokens(layer.trim())
            .iter()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        match tokens.as_slice() {
            [only] if BOXES.contains(&only.as_str()) || only == "text" => {
                out.push(tokens[0].clone());
            }
            [a, b] if (a == "border-area" && b == "text") || (a == "text" && b == "border-area") => {
                out.push("border-area text".to_string());
            }
            _ => return None,
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join(", "))
    }
}

// ---------------------------------------------------------------------------
// Phase 7: background origin/position longhands, border-image, mask longhands
// ---------------------------------------------------------------------------

fn fmt_css_num(v: f32) -> String {
    if !v.is_finite() {
        return "0".to_string();
    }
    let rounded = (v * 10000.0).round() / 10000.0;
    if (rounded - rounded.round()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Canonicalizes a comma-separated keyword list where every layer is a
/// single token from `allowed`. Empty layers (trailing commas) reject.
fn canonicalize_keyword_list(value: &str, allowed: &[&str]) -> Option<String> {
    let layers = crate::values::split_top_level_commas(value.trim());
    let mut out = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens = split_css_tokens(layer.trim());
        if tokens.len() != 1 {
            return None;
        }
        let lower = tokens[0].to_ascii_lowercase();
        if !allowed.contains(&lower.as_str()) {
            return None;
        }
        out.push(lower);
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join(", "))
    }
}

/// Canonicalizes a `background-origin` list.
pub fn canonicalize_background_origin_list(value: &str) -> Option<String> {
    canonicalize_keyword_list(value, &["border-box", "padding-box", "content-box"])
}

/// Canonicalizes a `mask-clip` list.
pub fn canonicalize_mask_clip_list(value: &str) -> Option<String> {
    canonicalize_keyword_list(
        value,
        &["border-box", "padding-box", "content-box", "no-clip"],
    )
}

/// Canonicalizes a `mask-origin` list.
pub fn canonicalize_mask_origin_list(value: &str) -> Option<String> {
    canonicalize_keyword_list(value, &["border-box", "padding-box", "content-box"])
}

/// Canonicalizes a `mask-mode` list.
pub fn canonicalize_mask_mode_list(value: &str) -> Option<String> {
    canonicalize_keyword_list(value, &["alpha", "luminance", "match-source"])
}

/// Canonicalizes a `mask-composite` list.
pub fn canonicalize_mask_composite_list(value: &str) -> Option<String> {
    canonicalize_keyword_list(value, &["add", "subtract", "intersect", "exclude"])
}

const BORDER_IMAGE_REPEAT_KEYWORDS: [&str; 4] = ["stretch", "repeat", "round", "space"];

/// Canonicalizes a `border-image-repeat` value (one or two keywords).
pub fn canonicalize_border_image_repeat(value: &str) -> Option<String> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 2 {
        return None;
    }
    let mut out = Vec::with_capacity(tokens.len());
    for tok in &tokens {
        let lower = tok.to_ascii_lowercase();
        if !BORDER_IMAGE_REPEAT_KEYWORDS.contains(&lower.as_str()) {
            return None;
        }
        out.push(lower);
    }
    Some(out.join(" "))
}

/// One `border-image` component token: non-negative number / length /
/// percentage (magnitude rules per component), `calc()` accepted (results
/// clamp at computed-value time).
fn is_border_image_lp_token(tok: &str, allow_percent: bool) -> bool {
    let Some(lp) = parse_lp_strict(tok.trim(), false, true) else {
        return false;
    };
    if !allow_percent
        && matches!(lp, LengthPercentage::Percent(_))
        && !tok.trim().to_ascii_lowercase().starts_with("calc(")
    {
        return false;
    }
    true
}

/// Parses a `border-image-slice` value into numeric tokens plus the `fill`
/// flag. `fill` must be the first or last token of the slice group.
pub fn parse_border_image_slice(value: &str) -> Option<(Vec<String>, bool)> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 5 {
        return None;
    }
    let mut numbers: Vec<String> = Vec::new();
    let mut fill = false;
    for (idx, tok) in tokens.iter().enumerate() {
        if tok.eq_ignore_ascii_case("fill") {
            if fill || (idx != 0 && idx != tokens.len() - 1) {
                return None;
            }
            fill = true;
            continue;
        }
        if !is_border_image_lp_token(tok, true) {
            return None;
        }
        numbers.push(tok.clone());
    }
    if numbers.is_empty() || numbers.len() > 4 {
        return None;
    }
    Some((numbers, fill))
}

/// Canonical `border-image-slice` string (`fill` serializes last).
pub fn canonicalize_border_image_slice(value: &str) -> Option<String> {
    let (numbers, fill) = parse_border_image_slice(value)?;
    let mut out = numbers.join(" ");
    if fill {
        out.push_str(" fill");
    }
    Some(out)
}

/// `border-image-width`: 1–4 `auto` | non-negative number | length | %.
pub fn is_valid_border_image_width_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    !tokens.is_empty()
        && tokens.len() <= 4
        && tokens
            .iter()
            .all(|t| t.eq_ignore_ascii_case("auto") || is_border_image_lp_token(t, true))
}

/// `border-image-outset`: 1–4 non-negative number | length (no % / auto).
pub fn is_valid_border_image_outset_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    !tokens.is_empty()
        && tokens.len() <= 4
        && tokens.iter().all(|t| is_border_image_lp_token(t, false))
}

/// `border-image-source`: `none` or a single `<image>` function token.
pub fn is_valid_border_image_source_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    tokens.len() == 1 && (tokens[0].eq_ignore_ascii_case("none") || is_mask_image_token(&tokens[0]))
}

/// Parsed `border-image` shorthand components (canonical strings).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BorderImageParts {
    pub source: Option<String>,
    pub slice: Option<String>,
    pub width: Option<String>,
    pub outset: Option<String>,
    pub repeat: Option<String>,
    pub fill: bool,
}

/// Expands top-level `/` separators into standalone tokens (parens/quotes
/// respected), mirroring the `mask` shorthand tokenizer.
fn expand_slash_tokens(layer: &str) -> Vec<String> {
    let mut expanded = String::with_capacity(layer.len() + 4);
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in layer.chars() {
        match quote {
            Some(q) => {
                expanded.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    expanded.push(ch);
                }
                '(' => {
                    depth += 1;
                    expanded.push(ch);
                }
                ')' => {
                    depth -= 1;
                    expanded.push(ch);
                }
                '/' if depth == 0 => expanded.push_str(" / "),
                _ => expanded.push(ch),
            },
        }
    }
    split_css_tokens(&expanded)
}

/// Parses the CSS Backgrounds 3 `border-image` shorthand:
/// `source || slice [/ width [/ outset]] || repeat` (components in any
/// order except the slash groups, which must follow the slice).
pub fn parse_border_image_shorthand(value: &str) -> Option<BorderImageParts> {
    let t = value.trim();
    if t.is_empty() || crate::values::split_top_level_commas(t).len() > 1 {
        return None;
    }
    let tokens = expand_slash_tokens(t);
    if tokens.is_empty() || tokens.first().is_some_and(|x| x == "/") {
        return None;
    }
    let mut parts = BorderImageParts::default();
    let mut slice_numbers: Vec<String> = Vec::new();
    let mut slice_fill = false;
    let mut fill_after: Option<usize> = None;
    let mut repeat_tokens: Vec<String> = Vec::new();
    let mut width_tokens: Vec<String> = Vec::new();
    let mut outset_tokens: Vec<String> = Vec::new();
    let mut stage = 0usize; // 0 = pre-slash, 1 = width group, 2 = outset group
    let mut slashes = 0usize;
    let mut prev_was_slash = false;
    for tok in &tokens {
        if tok == "/" {
            slashes += 1;
            if slashes > 2 {
                return None;
            }
            stage = slashes;
            prev_was_slash = true;
            continue;
        }
        prev_was_slash = false;
        let lower = tok.to_ascii_lowercase();
        if BORDER_IMAGE_REPEAT_KEYWORDS.contains(&lower.as_str()) {
            repeat_tokens.push(lower);
            if repeat_tokens.len() > 2 {
                return None;
            }
            continue;
        }
        if stage == 0 {
            if is_mask_image_token(tok) {
                if parts.source.is_some() {
                    return None;
                }
                parts.source = Some(tok.clone());
                continue;
            }
            if lower == "fill" {
                if slice_fill {
                    return None;
                }
                slice_fill = true;
                // `fill` is only legal at either end of the slice group;
                // record how many slice numbers preceded it.
                fill_after = Some(slice_numbers.len());
                continue;
            }
            if !is_border_image_lp_token(tok, true) {
                return None;
            }
            if slice_numbers.len() >= 4 {
                return None;
            }
            slice_numbers.push(tok.clone());
            continue;
        }
        if stage == 1 {
            if lower == "auto" || is_border_image_lp_token(tok, true) {
                if width_tokens.len() >= 4 {
                    return None;
                }
                width_tokens.push(tok.clone());
                continue;
            }
            return None;
        }
        // stage == 2 (outset)
        if !is_border_image_lp_token(tok, false) {
            return None;
        }
        if outset_tokens.len() >= 4 {
            return None;
        }
        outset_tokens.push(tok.clone());
    }
    if prev_was_slash {
        return None;
    }
    if let Some(after) = fill_after {
        if after != 0 && after != slice_numbers.len() {
            return None;
        }
    }
    if slice_fill && slice_numbers.is_empty() {
        return None;
    }
    if parts.source.is_none()
        && slice_numbers.is_empty()
        && width_tokens.is_empty()
        && outset_tokens.is_empty()
        && repeat_tokens.is_empty()
    {
        return None;
    }
    if stage >= 1 && width_tokens.is_empty() && outset_tokens.is_empty() {
        return None;
    }
    if stage >= 2 && outset_tokens.is_empty() {
        return None;
    }
    if !slice_numbers.is_empty() {
        let mut slice = slice_numbers.join(" ");
        if slice_fill {
            slice.push_str(" fill");
            parts.fill = true;
        }
        parts.slice = Some(slice);
    }
    if !width_tokens.is_empty() {
        parts.width = Some(width_tokens.join(" "));
    }
    if !outset_tokens.is_empty() {
        parts.outset = Some(outset_tokens.join(" "));
    }
    if !repeat_tokens.is_empty() {
        parts.repeat = Some(repeat_tokens.join(" "));
    }
    Some(parts)
}

/// Canonical `border-image` shorthand serialization from parsed parts.
pub fn serialize_border_image_parts(parts: &BorderImageParts) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(source) = &parts.source {
        out.push(source.clone());
    }
    if let Some(slice) = &parts.slice {
        out.push(slice.clone());
    }
    match (&parts.width, &parts.outset) {
        (Some(w), Some(o)) => out.push(format!("/ {w} / {o}")),
        (Some(w), None) => out.push(format!("/ {w}")),
        (None, Some(o)) => out.push(format!("/ / {o}")),
        (None, None) => {}
    }
    if let Some(repeat) = &parts.repeat {
        out.push(repeat.clone());
    }
    if out.is_empty() {
        "none".to_string()
    } else {
        out.join(" ")
    }
}

// ---------------------------------------------------------------------------
// Phase 8: list styles, counters, columns / column-rule
// ---------------------------------------------------------------------------

/// True when `tok` is a plausible CSS custom identifier (counter names,
/// custom list-style names): letter/`_`/`-`/non-ASCII/backslash-escape start,
/// no leading digit, not all dashes.
pub fn is_css_ident_token(tok: &str) -> bool {
    let t = tok.trim();
    if t.is_empty() || t == "-" || t == "--" {
        return false;
    }
    let first = t.chars().next().unwrap_or(' ');
    if !(first.is_ascii_alphabetic() || first == '_' || first == '-' || first == '\\' || !first.is_ascii()) {
        return false;
    }
    // A lone `-` followed by a digit is a number, not an ident.
    if first == '-' {
        let second = t.chars().nth(1).unwrap_or(' ');
        if second.is_ascii_digit() {
            return false;
        }
    }
    // Backslash escapes glue the following character into the identifier
    // (e.g. the escaped space in the counter name `a\ 8`).
    let mut chars = t.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if chars.next().is_none() {
                return false;
            }
            continue;
        }
        if !(c.is_ascii_alphanumeric() || c == '-' || c == '_' || !c.is_ascii()) {
            return false;
        }
    }
    true
}

const CSS_WIDE_OR_RESERVED: [&str; 7] = [
    "inherit", "initial", "unset", "revert", "revert-layer", "default", "none",
];

/// Predefined counter styles whose CSSOM serialization is the lowercase keyword.
const PREDEFINED_COUNTER_STYLES: [&str; 40] = [
    "disc", "circle", "square", "decimal", "decimal-leading-zero", "lower-roman",
    "upper-roman", "lower-greek", "lower-latin", "upper-latin", "armenian",
    "georgian", "lower-alpha", "upper-alpha", "disclosure-open",
    "disclosure-closed", "arabic-indic", "armenian", "bengali", "cambodian",
    "cjk-decimal", "devanagari", "decimal-leading-zero", "ethiopic-numeric",
    "georgian", "gujarati", "gurmukhi", "hangul", "hangul-consonant", "hebrew",
    "hiragana", "hiragana-iroha", "japanese-informal", "kannada", "katakana",
    "katakana-iroha", "khmer", "lao", "lower-armenian", "malayalam",
];

/// Canonicalizes a `symbols()` counter style body. `symbolic` is the default
/// system and is dropped; numeric/alphabetic require at least two symbols.
fn canonicalize_symbols_style(value: &str) -> Option<String> {
    let inner = value.trim().strip_prefix("symbols(")?.strip_suffix(')')?;
    let tokens = split_css_tokens(inner);
    if tokens.is_empty() {
        return None;
    }
    let mut strings: Vec<String> = Vec::new();
    let mut system: Option<String> = None;
    for (idx, tok) in tokens.iter().enumerate() {
        let quoted = (tok.starts_with('"') && tok.ends_with('"') && tok.len() >= 2)
            || (tok.starts_with('\'') && tok.ends_with('\'') && tok.len() >= 2);
        if quoted {
            strings.push(tok.clone());
        } else if idx == 0 {
            let lower = tok.to_ascii_lowercase();
            if !matches!(lower.as_str(), "cyclic" | "numeric" | "alphabetic" | "symbolic" | "fixed") {
                return None;
            }
            system = Some(lower);
        } else {
            return None;
        }
    }
    if strings.is_empty() {
        return None;
    }
    match system.as_deref() {
        Some("numeric") | Some("alphabetic") if strings.len() < 2 => return None,
        _ => {}
    }
    let mut out = String::from("symbols(");
    if let Some(sys) = &system {
        if sys != "symbolic" {
            out.push_str(sys);
            out.push(' ');
        }
    }
    out.push_str(&strings.join(" "));
    out.push(')');
    Some(out)
}

/// Canonicalizes a `list-style-type` value: predefined keywords lowercase,
/// custom idents keep author case, strings/symbols() pass through canonical.
pub fn canonicalize_list_style_type(value: &str) -> Option<String> {
    let t = value.trim();
    if t.is_empty() {
        return None;
    }
    if t.starts_with('"') || t.starts_with('\'') {
        let tokens = split_css_tokens(t);
        if tokens.len() == 1 {
            return Some(tokens[0].clone());
        }
        return None;
    }
    if t.to_ascii_lowercase().starts_with("symbols(") {
        return canonicalize_symbols_style(t);
    }
    let tokens = split_css_tokens(t);
    if tokens.len() != 1 {
        return None;
    }
    let tok = &tokens[0];
    if !is_css_ident_token(tok) {
        return None;
    }
    let lower = tok.to_ascii_lowercase();
    if lower == "japanese-informal" {
        return Some("japanese".to_string());
    }
    if lower == "cjk-ideographic" {
        return Some("trad-chinese".to_string());
    }
    if PREDEFINED_COUNTER_STYLES.contains(&lower.as_str()) || lower == "none" {
        return Some(lower);
    }
    Some(tok.clone())
}

/// Canonicalizes a `list-style-image` value (`none` or one image function).
pub fn canonicalize_list_style_image(value: &str) -> Option<String> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") {
        return Some("none".to_string());
    }
    let tokens = split_css_tokens(t);
    if tokens.len() != 1 {
        return None;
    }
    let tok = &tokens[0];
    let lower = tok.to_ascii_lowercase();
    const IMAGE_FNS: [&str; 9] = [
        "url(", "image(", "linear-gradient(", "radial-gradient(", "conic-gradient(",
        "repeating-linear-gradient(", "repeating-radial-gradient(", "repeating-conic-gradient(",
        "cross-fade(",
    ];
    if IMAGE_FNS.iter().any(|f| lower.starts_with(f)) {
        // WPT companions sometimes drop the closing paren of a gradient;
        // rebalance instead of rejecting the whole value.
        let depth = tok.chars().fold(0i32, |d, c| match c {
            '(' => d + 1,
            ')' => d - 1,
            _ => d,
        });
        if depth < 0 {
            return None;
        }
        let mut out = tok.clone();
        for _ in 0..depth {
            out.push(')');
        }
        return Some(out);
    }
    None
}

/// Parsed `list-style` shorthand components (canonical strings).
#[derive(Debug, Clone, PartialEq)]
pub struct ListStyleParts {
    pub style_type: String,
    pub position: crate::style::ListStylePosition,
    pub image: String,
}

/// Canonical `list-style` serialization: initial components (`outside`,
/// `disc`, image `none`) are omitted; a bare `none` type keeps the shorthand
/// from vanishing.
pub fn serialize_list_style_parts(
    style_type: &str,
    position: crate::style::ListStylePosition,
    image: &str,
) -> String {
    let mut out: Vec<String> = Vec::new();
    if position == crate::style::ListStylePosition::Inside {
        out.push("inside".to_string());
    }
    if !image.eq_ignore_ascii_case("none") {
        out.push(image.to_string());
    }
    if !style_type.eq_ignore_ascii_case("disc") {
        out.push(style_type.to_string());
    }
    if out.is_empty() {
        "none".to_string()
    } else {
        out.join(" ")
    }
}

/// Parses the `list-style` shorthand (`<position> || <image> || <type>`, any
/// order). Unspecified components take their initial values.
pub fn parse_list_style_shorthand(value: &str) -> Option<ListStyleParts> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() {
        return None;
    }
    let mut position: Option<crate::style::ListStylePosition> = None;
    let mut image: Option<String> = None;
    let mut style_type: Option<String> = None;
    let mut none_count = 0usize;
    for tok in &tokens {
        let lower = tok.to_ascii_lowercase();
        if lower == "inside" || lower == "outside" {
            let pos = crate::style::ListStylePosition::from_css_str(&lower)?;
            match position {
                None => position = Some(pos),
                Some(prev) if prev == pos => {}
                Some(_) => return None,
            }
        } else if lower == "none" {
            none_count += 1;
            if none_count > 2 {
                return None;
            }
        } else if canonicalize_list_style_image(tok).is_some_and(|c| c != "none") {
            if image.is_some() {
                return None;
            }
            image = Some(tok.clone());
        } else if let Some(canon) = canonicalize_list_style_type(tok) {
            if CSS_WIDE_OR_RESERVED[..6].contains(&canon.to_ascii_lowercase().as_str()) {
                return None;
            }
            if style_type.is_some() {
                return None;
            }
            style_type = Some(canon);
        } else {
            return None;
        }
    }
    match none_count {
        0 => {}
        1 => {
            if style_type.is_some() && image.is_some() {
                return None;
            } else if style_type.is_none() {
                style_type = Some("none".to_string());
            } else {
                image = Some("none".to_string());
            }
        }
        2 => {
            if style_type.is_some() || image.is_some() {
                return None;
            }
            style_type = Some("none".to_string());
            image = Some("none".to_string());
        }
        _ => return None,
    }
    Some(ListStyleParts {
        style_type: style_type.unwrap_or_else(|| "disc".to_string()),
        position: position.unwrap_or_default(),
        image: image.unwrap_or_else(|| "none".to_string()),
    })
}

/// One parsed counter-list item (`name [value]`, optionally `reversed(name)`).
#[derive(Debug, Clone, PartialEq)]
pub struct CounterItem {
    pub name: String,
    pub reversed: bool,
    /// Authored integer/calc token, if any (calc unevaluated).
    pub value: Option<String>,
}

fn counter_value_token(tok: &str) -> bool {
    let t = tok.trim();
    if t.is_empty() {
        return false;
    }
    let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    (lower.starts_with("calc(") || lower.starts_with("min(") || lower.starts_with("max(")
        || lower.starts_with("clamp("))
        && t.ends_with(')')
}

/// Tokenizes a counter list, treating an escaped space (`a\ 8`) as part of
/// the preceding identifier (CSS escape).
fn split_counter_tokens(value: &str) -> Vec<String> {
    const ESCAPED_SPACE: char = '\u{E001}';
    let masked = value.replace("\\ ", &ESCAPED_SPACE.to_string());
    split_css_tokens(&masked)
        .into_iter()
        .map(|t| t.replace(ESCAPED_SPACE, "\\ "))
        .collect()
}

/// Parses a `counter-reset`/`counter-increment`/`counter-set` list.
/// `allow_reversed` is true only for `counter-reset`.
pub fn parse_counter_list(value: &str, allow_reversed: bool) -> Option<Vec<CounterItem>> {
    let t = value.trim();
    if t.is_empty() || t.contains(',') && !t.to_ascii_lowercase().contains("calc(") {
        // Commas are not part of the counter-list grammar (calc() bodies may
        // carry them inside min()/max()/clamp(), which tokenization keeps
        // inside one token; reject commas outside parens by token check below).
        if !t.to_ascii_lowercase().contains("calc(") && t.contains(',') {
            return None;
        }
        if t.is_empty() {
            return None;
        }
    }
    let tokens = split_counter_tokens(t);
    if tokens.len() == 1 && tokens[0].eq_ignore_ascii_case("none") {
        return Some(Vec::new());
    }
    let mut items = Vec::new();
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        let lower = tok.to_ascii_lowercase();
        if lower.starts_with("reversed(") {
            if !allow_reversed {
                return None;
            }
            let inner = tok[tok.find('(')? + 1..].strip_suffix(')')?;
            if !is_css_ident_token(inner)
                || CSS_WIDE_OR_RESERVED.contains(&inner.to_ascii_lowercase().as_str())
            {
                return None;
            }
            let mut item = CounterItem {
                name: inner.to_string(),
                reversed: true,
                value: None,
            };
            if i + 1 < tokens.len() && counter_value_token(&tokens[i + 1]) {
                item.value = Some(tokens[i + 1].clone());
                i += 1;
            }
            items.push(item);
        } else {
            if !is_css_ident_token(tok)
                || CSS_WIDE_OR_RESERVED.contains(&lower.as_str())
                || lower == "reversed"
            {
                return None;
            }
            let mut item = CounterItem {
                name: tok.clone(),
                reversed: false,
                value: None,
            };
            if i + 1 < tokens.len() {
                let next = &tokens[i + 1];
                if counter_value_token(next) {
                    item.value = Some(next.clone());
                    i += 1;
                } else if next.parse::<f32>().is_ok() {
                    // Float literals (`3.14`) are invalid counter values.
                    return None;
                }
            }
            items.push(item);
        }
        i += 1;
    }
    if items.is_empty() {
        return None;
    }
    // A top-level comma anywhere outside a math token rejects (checked per
    // token: idents/numbers never contain one, calc tokens keep theirs).
    if items.iter().any(|it| {
        it.name.contains(',')
            || it.value.as_deref().is_some_and(|v| {
                v.contains(',') && !v.to_ascii_lowercase().contains("calc(")
            })
    }) {
        return None;
    }
    Some(items)
}

/// Canonicalizes a counter-list declaration. `none` serializes bare; other
/// items keep authored integer/calc tokens (defaults materialize at
/// computed-value time).
pub fn canonicalize_counter_list(value: &str, allow_reversed: bool) -> Option<String> {
    let items = parse_counter_list(value, allow_reversed)?;
    if items.is_empty() {
        return Some("none".to_string());
    }
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for item in &items {
        let name = if item.reversed {
            format!("reversed({})", item.name)
        } else {
            item.name.clone()
        };
        match &item.value {
            Some(v) => out.push(format!("{name} {v}")),
            None => out.push(name),
        }
    }
    Some(out.join(" "))
}

/// Formats a counter value in a counter style (decimal fallback for styles
/// outside the implemented set).
pub fn format_counter_value(value: i32, style: &str) -> String {
    let s = style.trim();
    let lower = s.to_ascii_lowercase();
    match lower.as_str() {
        "none" => String::new(),
        "decimal" => value.to_string(),
        "decimal-leading-zero" => {
            if value < 0 {
                format!("-{:02}", value.unsigned_abs())
            } else {
                format!("{value:02}")
            }
        }
        "lower-alpha" | "lower-latin" => to_alpha(value, false),
        "upper-alpha" | "upper-latin" => to_alpha(value, true),
        "lower-roman" => to_roman(value).map(|r| r.to_ascii_lowercase()).unwrap_or_else(|| value.to_string()),
        "upper-roman" => to_roman(value).unwrap_or_else(|| value.to_string()),
        "lower-greek" => to_greek(value),
        "disc" => "\u{2022}".to_string(),
        "circle" => "\u{25CB}".to_string(),
        "square" => "\u{25AA}".to_string(),
        "disclosure-open" => "\u{25BE}".to_string(),
        "disclosure-closed" => "\u{25B8}".to_string(),
        _ => {
            if (s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')) {
                s[1..s.len().saturating_sub(1)].to_string()
            } else if lower.starts_with("symbols(") {
                format_symbols_value(value, s)
            } else {
                value.to_string()
            }
        }
    }
}

fn to_alpha(value: i32, upper: bool) -> String {
    if value < 1 {
        return value.to_string();
    }
    let mut n = value;
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        let ch = (b'a' + (n % 26) as u8) as char;
        out.push(if upper { ch.to_ascii_uppercase() } else { ch });
        n /= 26;
    }
    out.into_iter().rev().collect()
}

fn to_roman(value: i32) -> Option<String> {
    if value < 1 || value > 3999 {
        return None;
    }
    const TABLE: [(i32, &str); 13] = [
        (1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"),
        (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I"),
    ];
    let mut n = value;
    let mut out = String::new();
    for (v, sym) in TABLE {
        while n >= v {
            out.push_str(sym);
            n -= v;
        }
    }
    Some(out)
}

fn to_greek(value: i32) -> String {
    if value < 1 {
        return value.to_string();
    }
    const GREEK: [char; 24] = [
        '\u{3B1}', '\u{3B2}', '\u{3B3}', '\u{3B4}', '\u{3B5}', '\u{3B6}', '\u{3B7}',
        '\u{3B8}', '\u{3B9}', '\u{3BA}', '\u{3BB}', '\u{3BC}', '\u{3BD}', '\u{3BE}',
        '\u{3BF}', '\u{3C0}', '\u{3C1}', '\u{3C3}', '\u{3C4}', '\u{3C5}', '\u{3C6}',
        '\u{3C7}', '\u{3C8}', '\u{3C9}',
    ];
    let mut n = value;
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(GREEK[(n % 24) as usize]);
        n /= 24;
    }
    out.into_iter().rev().collect()
}

fn format_symbols_value(value: i32, style: &str) -> String {
    let Some(inner) = style
        .trim()
        .strip_prefix("symbols(")
        .and_then(|v| v.strip_suffix(')'))
    else {
        return value.to_string();
    };
    let tokens = split_css_tokens(inner);
    let mut system = "symbolic";
    let mut symbols: Vec<String> = Vec::new();
    for (idx, tok) in tokens.iter().enumerate() {
        let unquoted = tok.trim_matches('"').trim_matches('\'');
        let quoted = tok.starts_with('"') || tok.starts_with('\'');
        if quoted {
            symbols.push(unquoted.to_string());
        } else if idx == 0 {
            system = match tok.to_ascii_lowercase().as_str() {
                "cyclic" => "cyclic",
                "numeric" => "numeric",
                "alphabetic" => "alphabetic",
                "fixed" => "fixed",
                _ => "symbolic",
            };
        }
    }
    if symbols.is_empty() {
        return value.to_string();
    }
    let unquote = |s: &str| s.to_string();
    match system {
        "fixed" => symbols
            .get((value - 1).max(0) as usize)
            .cloned()
            .unwrap_or_else(|| value.to_string()),
        "numeric" if symbols.len() >= 10 => {
            let sign = if value < 0 { "-" } else { "" };
            let digits: String = value
                .unsigned_abs()
                .to_string()
                .chars()
                .map(|c| symbols[(c as usize) - ('0' as usize)].clone())
                .collect::<Vec<String>>()
                .join("");
            format!("{sign}{digits}")
        }
        "alphabetic" => {
            if value < 1 {
                return value.to_string();
            }
            let mut n = value;
            let mut out = Vec::new();
            while n > 0 {
                n -= 1;
                out.push(symbols[(n as usize) % symbols.len()].clone());
                n /= symbols.len() as i32;
            }
            out.into_iter().rev().map(|s| unquote(&s)).collect::<Vec<String>>().join("")
        }
        _ => {
            let idx = (value - 1).rem_euclid(symbols.len() as i32) as usize;
            symbols[idx].clone()
        }
    }
}

/// Canonicalizes a `column-count` value (`auto` | integer >= 1 | math fn).
pub fn canonicalize_column_count(value: &str) -> Option<String> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some("auto".to_string());
    }
    if let Ok(n) = t.parse::<i64>() {
        return if n >= 1 { Some(n.to_string()) } else { None };
    }
    let lower = t.to_ascii_lowercase();
    if (lower.starts_with("calc(") || lower.starts_with("min(") || lower.starts_with("max(")
        || lower.starts_with("clamp("))
        && t.ends_with(')')
    {
        return Some(t.to_string());
    }
    None
}

/// Parses a `column-width` value (`auto` | non-negative length, no `%`).
pub fn parse_column_width_value(value: &str) -> Option<LengthPercentageAuto> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(LengthPercentageAuto::Auto);
    }
    let tokens = split_css_tokens(t);
    if tokens.len() != 1 {
        return None;
    }
    if tokens[0].ends_with('%') && !tokens[0].to_ascii_lowercase().starts_with("calc(") {
        return None;
    }
    let lp = parse_lp_strict(t, false, false)?;
    if matches!(lp, LengthPercentage::Percent(_)) {
        return None;
    }
    Some(lp_to_lpa(lp))
}

const COLUMN_RULE_WIDTH_KEYWORDS: [&str; 3] = ["thin", "medium", "thick"];

/// Canonicalizes a `column-rule-width` value (keyword or non-negative
/// length string; `0` serializes as `0px`).
pub fn canonicalize_column_rule_width(value: &str) -> Option<String> {
    let t = value.trim();
    let lower = t.to_ascii_lowercase();
    if COLUMN_RULE_WIDTH_KEYWORDS.contains(&lower.as_str()) {
        return Some(lower);
    }
    let tokens = split_css_tokens(t);
    if tokens.len() != 1 {
        return None;
    }
    if tokens[0].ends_with('%') && !lower.starts_with("calc(") {
        return None;
    }
    let lp = parse_lp_strict(t, false, false)?;
    match lp {
        LengthPercentage::Percent(_) => None,
        LengthPercentage::Points(p) => Some(format!("{}px", fmt_css_num(p))),
        _ => Some(tokens[0].clone()),
    }
}

/// Parses a `column-rule-style` keyword (border styles except `auto`).
pub fn parse_column_rule_style(value: &str) -> Option<crate::style::BorderStyle> {
    match crate::style::BorderStyle::from_str_loose(value) {
        Some(s) if s != crate::style::BorderStyle::Auto => Some(s),
        _ => None,
    }
}

/// Parsed `column-rule` shorthand components.
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnRuleParts {
    pub width: Option<String>,
    pub style: Option<crate::style::BorderStyle>,
    pub color: Option<String>,
}

/// Parses the `column-rule` shorthand (`<width> || <style> || <color>`).
pub fn parse_column_rule_shorthand(value: &str) -> Option<ColumnRuleParts> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() {
        return None;
    }
    let mut parts = ColumnRuleParts {
        width: None,
        style: None,
        color: None,
    };
    for tok in &tokens {
        let lower = tok.to_ascii_lowercase();
        if let Some(w) = canonicalize_column_rule_width(tok) {
            if parts.width.is_some() {
                return None;
            }
            parts.width = Some(w);
        } else if let Some(st) = parse_column_rule_style(tok) {
            if parts.style.is_some() {
                return None;
            }
            parts.style = Some(st);
        } else if lower == "currentcolor" || Color::parse(tok).is_some() {
            if parts.color.is_some() {
                return None;
            }
            parts.color = Some(tok.clone());
        } else {
            return None;
        }
    }
    Some(parts)
}

/// Canonical `column-rule` serialization omitting initial components
/// (`medium` / `none` / `currentcolor`).
pub fn serialize_column_rule_parts(
    width: Option<&str>,
    style: Option<crate::style::BorderStyle>,
    color: Option<&str>,
) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(w) = width {
        if !w.eq_ignore_ascii_case("medium") {
            out.push(w.to_string());
        }
    }
    if let Some(st) = style {
        if st != crate::style::BorderStyle::None {
            out.push(
                match st {
                    crate::style::BorderStyle::Solid => "solid",
                    crate::style::BorderStyle::Dashed => "dashed",
                    crate::style::BorderStyle::Dotted => "dotted",
                    crate::style::BorderStyle::Double => "double",
                    crate::style::BorderStyle::Hidden => "hidden",
                    crate::style::BorderStyle::Groove => "groove",
                    crate::style::BorderStyle::Ridge => "ridge",
                    crate::style::BorderStyle::Inset => "inset",
                    crate::style::BorderStyle::Outset => "outset",
                    crate::style::BorderStyle::None => "none",
                    crate::style::BorderStyle::Auto => "auto",
                }
                .to_string(),
            );
        }
    }
    if let Some(c) = color {
        if !c.eq_ignore_ascii_case("currentcolor") {
            out.push(c.to_string());
        }
    }
    if out.is_empty() {
        "none".to_string()
    } else {
        out.join(" ")
    }
}

/// Parsed `columns` shorthand (width/count longhands + canonical string).
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnsParts {
    pub width: Option<LengthPercentageAuto>,
    pub width_token: Option<String>,
    pub count: Option<String>,
    pub canonical: String,
}

fn columns_width_token(tok: &str) -> Option<Option<String>> {
    // Outer None: not a width token. Inner None: `auto`.
    let t = tok.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(None);
    }
    parse_column_width_value(t)?;
    if t == "0" {
        Some(Some("0px".to_string()))
    } else {
        Some(Some(t.to_string()))
    }
}

fn columns_count_token(tok: &str) -> Option<Option<String>> {
    let t = tok.trim();
    if t.eq_ignore_ascii_case("auto") {
        return Some(None);
    }
    canonicalize_column_count(t).map(Some)
}

/// Parses the `columns` shorthand: width and count in any order, plus the
/// slash form (`<left> / <right>`) the WPT suite exercises.
pub fn parse_columns_shorthand(value: &str) -> Option<ColumnsParts> {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() {
        return None;
    }
    // Split pre/post slash (a leading `/` on a token also separates).
    let mut pre: Vec<String> = Vec::new();
    let mut post: Vec<String> = Vec::new();
    let mut seen_slash = false;
    for tok in &tokens {
        if tok == "/" {
            if seen_slash {
                return None;
            }
            seen_slash = true;
        } else if let Some(rest) = tok.strip_prefix('/') {
            if seen_slash || rest.is_empty() {
                return None;
            }
            seen_slash = true;
            post.push(rest.to_string());
        } else if seen_slash {
            post.push(tok.clone());
        } else {
            pre.push(tok.clone());
        }
    }
    if seen_slash && (pre.is_empty() || post.len() != 1) {
        return None;
    }
    if pre.len() > 2 {
        return None;
    }
    let mut width_tok: Option<Option<String>> = None;
    let mut count_tok: Option<Option<String>> = None;
    let mut auto_seen = false;
    for tok in &pre {
        if tok.eq_ignore_ascii_case("auto") {
            if auto_seen && pre.len() > 1 && width_tok.is_some() && count_tok.is_some() {
                return None;
            }
            auto_seen = true;
            continue;
        }
        // `0` is a width (a zero count is invalid); integers >= 1 are counts;
        // lengths/math are widths.
        let is_count = tok
            .parse::<i64>()
            .is_ok_and(|n| n >= 1)
            && !tok.to_ascii_lowercase().starts_with("calc(");
        if is_count {
            if count_tok.is_some() {
                return None;
            }
            count_tok = Some(columns_count_token(tok)?);
        } else if let Some(w) = columns_width_token(tok) {
            if width_tok.is_some() {
                return None;
            }
            width_tok = Some(w);
        } else {
            return None;
        }
    }
    if pre.len() == 2 && !auto_seen && width_tok.is_none() && count_tok.is_none() {
        return None;
    }
    let post_width: Option<Option<String>> = if seen_slash {
        let tok = &post[0];
        if tok.eq_ignore_ascii_case("auto") {
            Some(None)
        } else {
            Some(columns_width_token(tok)?)
        }
    } else {
        None
    };
    let width_final: Option<String> = match &post_width {
        Some(Some(w)) => Some(w.clone()),
        Some(None) => width_tok.clone().flatten(),
        None => width_tok.clone().flatten(),
    };
    let count_final: Option<String> = count_tok.clone().flatten();
    // Canonical serialization.
    let mut left: Vec<String> = Vec::new();
    let width_disp = width_tok.clone().flatten();
    let count_disp = count_tok.clone().flatten();
    if let Some(w) = &width_disp {
        left.push(w.clone());
    }
    if let Some(c) = &count_disp {
        left.push(c.clone());
    }
    let canonical = if !seen_slash {
        if left.is_empty() {
            "auto".to_string()
        } else {
            left.join(" ")
        }
    } else {
        let right = &post[0];
        if right.eq_ignore_ascii_case("auto") {
            if left.is_empty() {
                "auto".to_string()
            } else {
                left.join(" ")
            }
        } else {
            let left_disp = if left.is_empty() {
                "auto".to_string()
            } else {
                left.join(" ")
            };
            format!("{left_disp} / {right}")
        }
    };
    Some(ColumnsParts {
        width: width_final.as_deref().and_then(parse_column_width_value),
        width_token: width_final,
        count: count_final,
        canonical,
    })
}

/// `background-position-x` / `-y`: per-layer single-axis values. One token
/// (axis keyword or length-percentage) or an edge keyword plus offset.
pub fn is_valid_background_position_x_value(value: &str) -> bool {
    is_valid_position_axis_value(value, true)
}

/// `background-position-y` counterpart of [`is_valid_background_position_x_value`].
pub fn is_valid_background_position_y_value(value: &str) -> bool {
    is_valid_position_axis_value(value, false)
}

fn is_valid_position_axis_value(value: &str, is_x: bool) -> bool {
    let keywords: [&str; 5] = if is_x {
        ["left", "right", "center", "x-start", "x-end"]
    } else {
        ["top", "bottom", "center", "y-start", "y-end"]
    };
    let edge_keywords: [&str; 2] = if is_x { ["left", "right"] } else { ["top", "bottom"] };
    let layers = crate::values::split_top_level_commas(value.trim());
    layers.iter().all(|layer| {
        let tokens = split_css_tokens(layer.trim());
        match tokens.as_slice() {
            [only] => {
                let lower = only.to_ascii_lowercase();
                keywords.contains(&lower.as_str())
                    || parse_lp_strict(only, true, false).is_some()
            }
            [kw, off] => {
                let lower = kw.to_ascii_lowercase();
                edge_keywords.contains(&lower.as_str())
                    && parse_lp_strict(off, true, false).is_some()
            }
            _ => false,
        }
    })
}

/// Base percentage + axis for a side keyword token (`x-start`/`x-end` map
/// to the inline-start/end edges under horizontal LTR).
fn position_axis_base(tok: &str) -> Option<(bool, f32)> {
    match tok.trim().to_ascii_lowercase().as_str() {
        "left" | "x-start" => Some((true, 0.0)),
        "right" | "x-end" => Some((true, 100.0)),
        "top" | "y-start" => Some((false, 0.0)),
        "bottom" | "y-end" => Some((false, 100.0)),
        "center" => Some((true, 50.0)),
        _ => None,
    }
}

/// Applies an edge offset to a base percentage (`right 10px` ->
/// `calc(100% - 10px)`, `left -20%` -> `-20%`).
fn position_offset_string(base_percent: f32, offset: &str) -> String {
    let off = offset.trim();
    if base_percent < 100.0 {
        return off.to_string();
    }
    if let Some(pct) = off.strip_suffix('%') {
        if let Ok(p) = pct.trim().parse::<f32>() {
            return format!("{}%", fmt_css_num(100.0 - p));
        }
    }
    if let Some(rest) = off.strip_prefix('-') {
        format!("calc(100% + {rest})")
    } else {
        format!("calc(100% - {off})")
    }
}

/// Splits a `background-position` value into per-layer X/Y axis strings
/// (comma lists preserved), for `background-position-x`/`-y` sync.
pub fn background_position_axes(value: &str) -> Option<(String, String)> {
    let layers = crate::values::split_top_level_commas(value.trim());
    let mut xs: Vec<String> = Vec::with_capacity(layers.len());
    let mut ys: Vec<String> = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens = split_css_tokens(layer.trim());
        let (x, y) = parse_position_axis_pair(&tokens)?;
        xs.push(x);
        ys.push(y);
    }
    if xs.is_empty() {
        None
    } else {
        Some((xs.join(", "), ys.join(", ")))
    }
}

fn parse_position_axis_pair(tokens: &[String]) -> Option<(String, String)> {
    let pct = |p: f32| format!("{}%", fmt_css_num(p));
    let kw = |t: &str| position_axis_base(t);
    let is_lp = |t: &str| parse_lp_strict(t, true, false).is_some();
    match tokens.len() {
        1 => {
            let t = &tokens[0];
            if let Some((is_x, base)) = kw(t) {
                if t.eq_ignore_ascii_case("center") {
                    return Some(("50%".to_string(), "50%".to_string()));
                }
                return Some(if is_x {
                    (pct(base), "50%".to_string())
                } else {
                    ("50%".to_string(), pct(base))
                });
            }
            if is_lp(t) {
                return Some((t.clone(), "50%".to_string()));
            }
            None
        }
        2 => {
            let (a, b) = (&tokens[0], &tokens[1]);
            match (kw(a), kw(b), is_lp(a), is_lp(b)) {
                (Some((ax, ab)), Some((bx, bb)), _, _) => {
                    let a_center = a.eq_ignore_ascii_case("center");
                    let b_center = b.eq_ignore_ascii_case("center");
                    if a_center && b_center {
                        Some(("50%".to_string(), "50%".to_string()))
                    } else if ax && !a_center {
                        Some((pct(ab), if b_center { "50%".to_string() } else { pct(bb) }))
                    } else if !ax && !a_center {
                        Some((if b_center { "50%".to_string() } else { pct(bb) }, pct(ab)))
                    } else if bx && !b_center {
                        Some((pct(bb), "50%".to_string()))
                    } else if !bx && !b_center {
                        Some(("50%".to_string(), pct(bb)))
                    } else {
                        None
                    }
                }
                (Some((ax, ab)), None, _, true) => {
                    if a.eq_ignore_ascii_case("center") {
                        Some(("50%".to_string(), b.clone()))
                    } else if ax {
                        Some((pct(ab), b.clone()))
                    } else {
                        Some((b.clone(), pct(ab)))
                    }
                }
                (None, Some((bx, bb)), true, _) => {
                    if b.eq_ignore_ascii_case("center") {
                        Some((a.clone(), "50%".to_string()))
                    } else if bx {
                        Some((pct(bb), a.clone()))
                    } else {
                        Some((a.clone(), pct(bb)))
                    }
                }
                (None, None, true, true) => Some((a.clone(), b.clone())),
                _ => None,
            }
        }
        3 => {
            let (a, b, c) = (&tokens[0], &tokens[1], &tokens[2]);
            if let (Some((ax, ab)), Some((bx, bb))) = (kw(a), kw(c)) {
                if !a.eq_ignore_ascii_case("center")
                    && is_lp(b)
                    && (c.eq_ignore_ascii_case("center") || bx != ax)
                {
                    let with_off = position_offset_string(ab, b);
                    let other = if c.eq_ignore_ascii_case("center") {
                        "50%".to_string()
                    } else {
                        pct(bb)
                    };
                    return Some(if ax { (with_off, other) } else { (other, with_off) });
                }
            }
            if let (Some((ax, ab)), Some((bx, bb))) = (kw(a), kw(b)) {
                if !b.eq_ignore_ascii_case("center")
                    && is_lp(c)
                    && (a.eq_ignore_ascii_case("center") || bx != ax)
                {
                    let with_off = position_offset_string(bb, c);
                    let other = if a.eq_ignore_ascii_case("center") {
                        "50%".to_string()
                    } else {
                        pct(ab)
                    };
                    return Some(if bx { (with_off, other) } else { (other, with_off) });
                }
            }
            None
        }
        4 => {
            let (a, b, c, d) = (&tokens[0], &tokens[1], &tokens[2], &tokens[3]);
            let (ka, kc) = (kw(a)?, kw(c)?);
            if a.eq_ignore_ascii_case("center") || c.eq_ignore_ascii_case("center") {
                return None;
            }
            if ka.0 == kc.0 || !is_lp(b) || !is_lp(d) {
                return None;
            }
            let va = position_offset_string(ka.1, b);
            let vb = position_offset_string(kc.1, d);
            Some(if ka.0 { (va, vb) } else { (vb, va) })
        }
        _ => None,
    }
}

/// After a `background-position-x`/`-y` longhand lands, materialize the
/// other axis (from the shorthand when present, else the `50%` center
/// default) and recompose `background_position` when it exists.
fn sync_background_position_after_axis(style: &mut Style, is_x: bool) {
    let axes = style
        .background_position
        .as_deref()
        .and_then(background_position_axes);
    if is_x && style.background_position_y.is_none() {
        style.background_position_y = Some(
            axes.as_ref().map(|a| a.1.clone()).unwrap_or_else(|| "50%".to_string()),
        );
    }
    if !is_x && style.background_position_x.is_none() {
        style.background_position_x = Some(
            axes.as_ref().map(|a| a.0.clone()).unwrap_or_else(|| "50%".to_string()),
        );
    }
    if style.background_position.is_some() {
        let xs: Vec<String> = crate::values::split_top_level_commas(
            style.background_position_x.as_deref().unwrap_or(""),
        )
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
        let ys: Vec<String> = crate::values::split_top_level_commas(
            style.background_position_y.as_deref().unwrap_or(""),
        )
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
        let ax: Vec<String> = axes
            .as_ref()
            .map(|a| {
                crate::values::split_top_level_commas(&a.0)
                    .iter()
                    .map(|s| s.trim().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let ay: Vec<String> = axes
            .as_ref()
            .map(|a| {
                crate::values::split_top_level_commas(&a.1)
                    .iter()
                    .map(|s| s.trim().to_string())
                    .collect()
            })
            .unwrap_or_default();
        let n = xs.len().max(ys.len()).max(ax.len()).max(ay.len()).max(1);
        let pick = |list: &[String], fallback: &[String], i: usize, default: &str| -> String {
            if !list.is_empty() {
                return list[i % list.len()].clone();
            }
            if !fallback.is_empty() {
                return fallback[i % fallback.len()].clone();
            }
            default.to_string()
        };
        let composed: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    "{} {}",
                    pick(&xs, &ax, i, "0%"),
                    pick(&ys, &ay, i, "50%")
                )
            })
            .collect();
        style.background_position = Some(composed.join(", "));
    }
}

/// Canonicalizes a `background-blend-mode` list.
pub fn canonicalize_blend_mode_list(value: &str) -> Option<String> {
    let layers = crate::values::split_top_level_commas(value.trim());
    let mut out = Vec::with_capacity(layers.len());
    for layer in layers {
        let tokens = split_css_tokens(layer.trim());
        if tokens.len() != 1 {
            return None;
        }
        match crate::style::MixBlendMode::from_css_str(&tokens[0]) {
            Some(mode) => out.push(mode.as_css_str().to_string()),
            None => return None,
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out.join(", "))
    }
}

// ---------------------------------------------------------------------------
// `box-shadow` / `text-shadow`
// ---------------------------------------------------------------------------

fn is_shadow_color_token(tok: &str) -> bool {
    let t = tok.trim();
    if t.eq_ignore_ascii_case("currentcolor") || crate::values::contains_currentcolor(t) {
        return true;
    }
    if Color::parse(t).is_some() || Color::parse_display_p3_linear(t).is_some() {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    [
        "rgb(", "rgba(", "hsl(", "hsla(", "hwb(", "lab(", "lch(", "oklch(", "oklab(", "color(",
        "color-mix(",
    ]
    .iter()
    .any(|p| lower.starts_with(p))
}

fn is_shadow_length_token(tok: &str) -> bool {
    // Lengths only: percentages (outside color functions) and unitless
    // non-zero numbers are invalid. Negative literals pass here (the
    // blur-radius check lives in `shadow_has_negative_blur_literal`, used
    // on original declaration text; upstream parsers fold `calc(-1px)` to
    // a plain `-1px`, which must stay valid).
    !tok.contains('%') && is_valid_shape_lp_token(tok, true).is_some()
}

fn is_valid_shadow_value(value: &str, is_text: bool) -> bool {
    let t = value.trim();
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    if t.is_empty() {
        return false;
    }
    let layers = crate::values::split_top_level_commas(t);
    layers.iter().all(|layer| {
        let tokens = split_css_tokens(layer.trim());
        // Grammar: [inset]? [color]? <length>{2,4} [color]? [inset]? — the
        // length run must be consecutive; color/inset may not split it.
        let mut i = 0usize;
        let mut seen_inset = false;
        let mut seen_color = false;
        let mut take_prefix = true;
        while take_prefix && i < tokens.len() {
            let tok = &tokens[i];
            if tok.eq_ignore_ascii_case("inset") && !seen_inset && !is_text {
                seen_inset = true;
                i += 1;
            } else if is_shadow_color_token(tok) && !seen_color {
                seen_color = true;
                i += 1;
            } else {
                take_prefix = false;
            }
            if i > 2 {
                return false;
            }
        }
        let len_start = i;
        while i < tokens.len() && is_shadow_length_token(&tokens[i]) {
            i += 1;
        }
        let (min, max) = if is_text { (2, 3) } else { (2, 4) };
        let count = i - len_start;
        if count < min || count > max {
            return false;
        }
        while i < tokens.len() {
            let tok = &tokens[i];
            if tok.eq_ignore_ascii_case("inset") && !seen_inset && !is_text {
                seen_inset = true;
            } else if is_shadow_color_token(tok) && !seen_color {
                seen_color = true;
            } else {
                return false;
            }
            i += 1;
        }
        true
    })
}

/// True when any shadow layer's blur radius (third length) is a negative
/// literal in the given (original) text. Applied by the `j2v-css`
/// pre-strip scanner on authored text only.
pub fn shadow_has_negative_blur_literal(value: &str, is_text: bool) -> bool {
    let _ = is_text;
    let layers = crate::values::split_top_level_commas(value.trim());
    layers.iter().any(|layer| {
        let tokens = split_css_tokens(layer.trim());
        let lengths: Vec<&String> = tokens
            .iter()
            .filter(|tok| is_shadow_length_token(tok))
            .collect();
        lengths.get(2).is_some_and(|tok| {
            parse_lp_strict(tok, true, false).is_some_and(|lp| lp_is_negative(&lp))
        })
    })
}

pub fn is_valid_box_shadow_value(value: &str) -> bool {
    is_valid_shadow_value(value, false)
}

pub fn is_valid_text_shadow_value(value: &str) -> bool {
    is_valid_shadow_value(value, true)
}

/// Longhand expansion of a `grid-template` / `grid` shorthand.
/// `rows`/`cols` hold `none` or a track list (areas form: row tracks).
#[derive(Debug, Clone, PartialEq)]
pub struct GridShorthandExpansion {
    pub rows: Option<String>,
    pub cols: Option<String>,
    pub areas: Option<crate::style::GridTemplateAreasValue>,
    pub auto_rows: Option<String>,
    pub auto_cols: Option<String>,
    pub auto_flow: Option<crate::style::GridAutoFlow>,
}

#[derive(Debug, Clone, PartialEq)]
enum GridSide {
    NoneKw,
    Tracks(String),
    Areas {
        area_rows: Vec<String>,
        tracks: Vec<String>,
    },
    AutoFlow {
        dense: bool,
        tracks: String,
    },
}

/// Splits on the single top-level `/` (outside parens/brackets/quotes).
/// `None` result = malformed (zero-field overflow, unbalanced, or >1 slash).
fn split_grid_slash(value: &str) -> Option<(String, Option<String>)> {
    let mut depth = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut slash_at: Option<usize> = None;
    for (i, ch) in value.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return None;
                }
            }
            '[' => bracket += 1,
            ']' => {
                bracket -= 1;
                if bracket < 0 {
                    return None;
                }
            }
            '/' if depth == 0 && bracket == 0 => {
                if slash_at.is_some() {
                    return None;
                }
                slash_at = Some(i);
            }
            _ => {}
        }
    }
    if depth != 0 || bracket != 0 || quote.is_some() {
        return None;
    }
    match slash_at {
        Some(i) => Some((
            value[..i].trim().to_string(),
            Some(value[i + 1..].trim().to_string()),
        )),
        None => Some((value.trim().to_string(), None)),
    }
}

#[derive(Debug, Clone, PartialEq)]
enum AreaTok {
    LineNames(String),
    Str(String),
    Track(String),
}

fn tokenize_grid_areas(s: &str) -> Option<Vec<AreaTok>> {
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '[' {
            let start = i;
            i += 1;
            while i < chars.len() && chars[i] != ']' {
                if chars[i] == '[' || chars[i] == '(' || chars[i] == ')' {
                    return None;
                }
                i += 1;
            }
            if i >= chars.len() {
                return None;
            }
            i += 1;
            out.push(AreaTok::LineNames(
                chars[start..i].iter().collect::<String>(),
            ));
            continue;
        }
        if c == '"' || c == '\'' {
            let q = c;
            let start = i;
            i += 1;
            while i < chars.len() && chars[i] != q {
                i += 1;
            }
            if i >= chars.len() {
                return None;
            }
            i += 1;
            out.push(AreaTok::Str(chars[start..i].iter().collect::<String>()));
            continue;
        }
        if c == ']' || c == '/' {
            return None;
        }
        let start = i;
        let mut depth = 0i32;
        while i < chars.len() {
            let ch = chars[i];
            if depth == 0 && (ch.is_whitespace() || ch == '[' || ch == ']' || ch == '"' || ch == '\'') {
                break;
            }
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth < 0 {
                        return None;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        if depth != 0 || start == i {
            return None;
        }
        out.push(AreaTok::Track(chars[start..i].iter().collect::<String>()));
    }
    Some(out)
}

/// Parses the named-area row form: `([line-names]? "areas" track?)+ [line-names]?`.
/// Adjacent line-name groups before a string merge; a trailing run of
/// more than one group is invalid. `repeat()` row tracks are invalid.
fn parse_grid_areas_side(s: &str) -> Option<(Vec<String>, Vec<String>)> {
    let toks = tokenize_grid_areas(s)?;
    let mut area_rows: Vec<String> = Vec::new();
    let mut tracks: Vec<String> = Vec::new();
    let mut i = 0usize;
    loop {
        // Leading line-name groups for this row (validated, then dropped:
        // layout uses areas+tracks; serialization is best-effort).
        let mut leading_empty = 0usize;
        let mut leading_total = 0usize;
        while i < toks.len() {
            match &toks[i] {
                AreaTok::LineNames(g) => {
                    if !is_valid_line_names_group(g) {
                        return None;
                    }
                    if g.trim() == "[]" {
                        leading_empty += 1;
                    }
                    leading_total += 1;
                    i += 1;
                }
                _ => break,
            }
        }
        // `[] [] "a"` is invalid: an all-empty leading run before the
        // first row may hold at most one group.
        if area_rows.is_empty() && leading_total > 1 && leading_empty == leading_total {
            return None;
        }
        if i >= toks.len() {
            break;
        }
        let AreaTok::Str(quoted) = &toks[i] else {
            return None;
        };
        area_rows.push(quoted.clone());
        i += 1;
        let mut track = "auto".to_string();
        if i < toks.len() {
            if let AreaTok::Track(t) = &toks[i] {
                let low = t.to_ascii_lowercase();
                if low.starts_with("repeat(") || !is_valid_grid_track_size(t) {
                    return None;
                }
                track = t.clone();
                i += 1;
            }
        }
        tracks.push(track);
    }
    if area_rows.is_empty() {
        return None;
    }
    // Trailing line-name run: at most one group may remain unconsumed is
    // impossible here (loop consumes leading groups then breaks at end);
    // instead validate the authored tail: recount trailing groups.
    let mut trailing = 0usize;
    for tok in toks.iter().rev() {
        if matches!(tok, AreaTok::LineNames(_)) {
            trailing += 1;
        } else {
            break;
        }
    }
    if trailing > 1 {
        return None;
    }
    Some((area_rows, tracks))
}

fn classify_grid_side(s: &str) -> Option<GridSide> {
    let t = s.trim();
    if t.is_empty() {
        return None;
    }
    if t.eq_ignore_ascii_case("none") {
        return Some(GridSide::NoneKw);
    }
    let tokens = split_css_tokens(t);
    if tokens.iter().any(|tok| tok.eq_ignore_ascii_case("auto-flow")) {
        let mut dense = false;
        let mut seen_flow = false;
        let mut track_parts: Vec<String> = Vec::new();
        for tok in &tokens {
            if tok.eq_ignore_ascii_case("auto-flow") {
                if seen_flow {
                    return None;
                }
                seen_flow = true;
            } else if tok.eq_ignore_ascii_case("dense") {
                if dense {
                    return None;
                }
                dense = true;
            } else {
                track_parts.push(tok.clone());
            }
        }
        let tracks = if track_parts.is_empty() {
            "auto".to_string()
        } else {
            track_parts.join(" ")
        };
        if !is_valid_grid_auto_track_list(&tracks) {
            return None;
        }
        return Some(GridSide::AutoFlow { dense, tracks });
    }
    if t.contains('"') || t.contains('\'') {
        let (area_rows, tracks) = parse_grid_areas_side(t)?;
        return Some(GridSide::Areas { area_rows, tracks });
    }
    if !is_valid_grid_track_list(t) {
        return None;
    }
    Some(GridSide::Tracks(t.to_string()))
}

/// Parses a `grid-template` (is_grid=false) or `grid` shorthand value
/// into longhands. Bare track lists without `/` or areas are invalid.
pub fn parse_grid_shorthand_value(value: &str, is_grid: bool) -> Option<GridShorthandExpansion> {
    use crate::style::GridAutoFlow;
    let v = value.trim();
    if v.is_empty() {
        return None;
    }
    let reset = |rows: Option<String>, cols: Option<String>| GridShorthandExpansion {
        rows,
        cols,
        areas: None,
        auto_rows: None,
        auto_cols: None,
        auto_flow: None,
    };
    if v.eq_ignore_ascii_case("none") {
        return Some(reset(Some("none".to_string()), Some("none".to_string())));
    }
    let (left, right) = split_grid_slash(v)?;
    let left_side = classify_grid_side(&left)?;
    let right_side = match &right {
        Some(r) => Some(classify_grid_side(r)?),
        None => None,
    };

    // Auto-flow form (grid only): one side auto-flow, other template side.
    let is_auto = |s: &GridSide| matches!(s, GridSide::AutoFlow { .. });
    if is_auto(&left_side) || right_side.as_ref().is_some_and(is_auto) {
        if !is_grid || right.is_none() {
            return None;
        }
        let template_tracks = |s: &GridSide| -> Option<Option<String>> {
            match s {
                GridSide::NoneKw => Some(None),
                GridSide::Tracks(t) => Some(Some(t.clone())),
                _ => None,
            }
        };
        return match (&left_side, &right_side) {
            (GridSide::AutoFlow { dense, tracks }, Some(other)) => {
                let cols = template_tracks(other)?;
                Some(GridShorthandExpansion {
                    rows: Some("none".to_string()),
                    cols: cols.or_else(|| Some("none".to_string())),
                    areas: None,
                    auto_rows: Some(tracks.clone()),
                    auto_cols: None,
                    auto_flow: Some(if *dense {
                        GridAutoFlow::RowDense
                    } else {
                        GridAutoFlow::Row
                    }),
                })
            }
            (other, Some(GridSide::AutoFlow { dense, tracks })) => {
                let rows = template_tracks(other)?;
                Some(GridShorthandExpansion {
                    rows: rows.or_else(|| Some("none".to_string())),
                    cols: Some("none".to_string()),
                    areas: None,
                    auto_rows: None,
                    auto_cols: Some(tracks.clone()),
                    auto_flow: Some(if *dense {
                        GridAutoFlow::ColumnDense
                    } else {
                        GridAutoFlow::Column
                    }),
                })
            }
            _ => None,
        };
    }

    if right.is_none() {
        // Only the areas form is valid without `/`.
        return match left_side {
            GridSide::Areas { area_rows, tracks } => Some(GridShorthandExpansion {
                rows: Some(tracks.join(" ")),
                cols: None,
                areas: Some(crate::style::GridTemplateAreasValue::Single(
                    area_rows.join(" "),
                )),
                auto_rows: None,
                auto_cols: None,
                auto_flow: None,
            }),
            _ => None,
        };
    }

    let right_side = right_side?;
    match (left_side, right_side) {
        (GridSide::Areas { area_rows, tracks }, GridSide::Tracks(cols)) => {
            Some(GridShorthandExpansion {
                rows: Some(tracks.join(" ")),
                cols: Some(cols),
                areas: Some(crate::style::GridTemplateAreasValue::Single(
                    area_rows.join(" "),
                )),
                auto_rows: None,
                auto_cols: None,
                auto_flow: None,
            })
        }
        // Areas rows cannot pair with `none` columns.
        (GridSide::Areas { .. }, GridSide::NoneKw) => None,
        (GridSide::NoneKw, GridSide::Tracks(cols)) => Some(reset(
            Some("none".to_string()),
            Some(cols),
        )),
        (GridSide::Tracks(rows), GridSide::NoneKw) => Some(reset(Some(rows), Some("none".to_string()))),
        (GridSide::NoneKw, GridSide::NoneKw) => {
            Some(reset(Some("none".to_string()), Some("none".to_string())))
        }
        (GridSide::Tracks(rows), GridSide::Tracks(cols)) => Some(reset(Some(rows), Some(cols))),
        _ => None,
    }
}

pub fn is_valid_grid_template_value(value: &str) -> bool {
    parse_grid_shorthand_value(value, false).is_some()
}

pub fn is_valid_grid_value(value: &str) -> bool {
    parse_grid_shorthand_value(value, true).is_some()
}

fn apply_grid_expansion(style: &mut Style, exp: GridShorthandExpansion, is_grid: bool) {
    style.grid_template_rows = exp.rows;
    style.grid_template_columns = exp.cols;
    style.grid_template_areas = exp.areas;
    if is_grid {
        style.grid_auto_rows = exp.auto_rows;
        style.grid_auto_columns = exp.auto_cols;
        style.grid_auto_flow = exp.auto_flow;
    }
}

fn is_valid_grid_track_list(value: &str) -> bool {
    let t = value.trim();
    if t.is_empty() {
        return false;
    }
    if t.eq_ignore_ascii_case("none") {
        return true;
    }
    let Some(tokens) = tokenize_grid_track_list(t) else {
        return false;
    };
    let mut track_items: Vec<&str> = Vec::new();
    let mut auto_repeat_indices: Vec<usize> = Vec::new();
    let mut prev_bracket = false;
    for tok in &tokens {
        if tok.starts_with('[') {
            if prev_bracket || !is_valid_line_names_group(tok) {
                return false;
            }
            prev_bracket = true;
            continue;
        }
        prev_bracket = false;
        let lower = tok.to_ascii_lowercase();
        if lower.starts_with("repeat(") && tok.ends_with(')') {
            let inner = &tok[7..tok.len() - 1];
            let Some((count_tok, sub_raw)) = split_two_top_level_args(inner) else {
                return false;
            };
            let is_auto_rep = count_tok.eq_ignore_ascii_case("auto-fill")
                || count_tok.eq_ignore_ascii_case("auto-fit");
            if !is_auto_rep && !count_tok.parse::<u32>().is_ok_and(|n| n >= 1) {
                return false;
            }
            let Some(sub_tokens) = tokenize_grid_track_list(sub_raw) else {
                return false;
            };
            let mut sub_tracks = 0usize;
            let mut sub_prev_bracket = false;
            for st in &sub_tokens {
                if st.starts_with('[') {
                    if sub_prev_bracket || !is_valid_line_names_group(st) {
                        return false;
                    }
                    sub_prev_bracket = true;
                } else {
                    sub_prev_bracket = false;
                    sub_tracks += 1;
                    if st.to_ascii_lowercase().starts_with("repeat(") {
                        return false;
                    }
                    if is_auto_rep {
                        if !is_valid_auto_repeat_subtrack(st) {
                            return false;
                        }
                    } else if !is_valid_grid_track_size(st) {
                        return false;
                    }
                }
            }
            if sub_tracks == 0 {
                return false;
            }
            if is_auto_rep {
                auto_repeat_indices.push(track_items.len());
            }
            track_items.push(tok.as_str());
        } else {
            if !is_valid_grid_track_size(tok) {
                return false;
            }
            track_items.push(tok.as_str());
        }
    }
    if track_items.is_empty() || auto_repeat_indices.len() > 1 {
        return false;
    }
    if let Some(&auto_idx) = auto_repeat_indices.first() {
        for (idx, item) in track_items.iter().enumerate() {
            if idx != auto_idx && !is_fixed_grid_track_size(item) {
                return false;
            }
        }
    }
    true
}

/// `grid-auto-columns`/`grid-auto-rows`: a space-separated list of
/// track sizes; line names and `repeat()` are not allowed, and each
/// track must pass the shared track-size validator (negative
/// breadths and malformed `minmax()`/`fit-content()` are rejected).
pub fn is_valid_grid_auto_track_list(value: &str) -> bool {
    // CSS comments carry no meaning (`grid-auto-columns: auto /**/`).
    let mut cleaned = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find("/*") {
        cleaned.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => {
                rest = "";
                break;
            }
        }
    }
    cleaned.push_str(rest);
    let t = cleaned.trim();
    if t.is_empty() {
        return false;
    }
    let Some(tokens) = tokenize_grid_track_list(t) else {
        return false;
    };
    !tokens.is_empty()
        && tokens
            .iter()
            .all(|tok| !tok.starts_with('[') && is_valid_grid_track_size(tok))
}

/// Splits on top-level commas, respecting quotes and parentheses.
fn split_top_commas_quoted(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut prev = '\0';
    for ch in s.chars() {
        if let Some(q) = quote {
            cur.push(ch);
            if ch == q && prev != '\\' {
                quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
            cur.push(ch);
        } else if ch == '(' {
            depth += 1;
            cur.push(ch);
        } else if ch == ')' {
            depth -= 1;
            cur.push(ch);
        } else if ch == ',' && depth == 0 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(ch);
        }
        prev = ch;
    }
    out.push(cur);
    out
}

const CSS_WIDE_KEYWORDS: [&str; 7] = [
    "initial",
    "inherit",
    "unset",
    "default",
    "revert",
    "revert-layer",
    "revert-rule",
];
const GENERIC_FAMILIES: [&str; 14] = [
    "serif",
    "sans-serif",
    "monospace",
    "cursive",
    "fantasy",
    "system-ui",
    "ui-serif",
    "ui-sans-serif",
    "ui-monospace",
    "ui-rounded",
    "emoji",
    "math",
    "fangsong",
    "-apple-system",
];

fn is_css_ident(token: &str) -> bool {
    let t = token;
    if t.is_empty() {
        return false;
    }
    let mut chars = t.chars();
    let first = chars.next().unwrap_or('\0');
    let start_ok = first.is_ascii_alphabetic()
        || first == '_'
        || (first == '-' && chars.clone().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '-'));
    start_ok
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Validates and canonicalizes a `font-family` list. Quoted names that are
/// valid unquoted ident sequences (and not generic/CSS-wide keywords) lose
/// their quotes; digit-starting or keyword names keep them.
fn canonical_font_family(value: &str) -> Option<String> {
    let parts = split_top_commas_quoted(value);
    if parts.is_empty() {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    for part in &parts {
        let p = part.trim();
        if p.is_empty() {
            return None;
        }
        let bytes = p.as_bytes();
        let quoted = bytes.len() >= 2
            && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
                || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''));
        if quoted {
            let inner = &p[1..p.len() - 1];
            if inner.is_empty() {
                return None;
            }
            let tokens: Vec<&str> = inner.split_whitespace().collect();
            let needs_quotes = tokens.iter().any(|t| !is_css_ident(t))
                || (tokens.len() == 1
                    && (GENERIC_FAMILIES.contains(&tokens[0].to_ascii_lowercase().as_str())
                        || CSS_WIDE_KEYWORDS
                            .contains(&tokens[0].to_ascii_lowercase().as_str())));
            if needs_quotes {
                out.push(format!("\"{}\"", inner.replace('\\', "\\\\").replace('"', "\\\"")));
            } else {
                out.push(inner.to_string());
            }
            continue;
        }
        // Unquoted: ident sequence, no CSS-wide/generic mixing, no digit starts.
        let tokens: Vec<&str> = p.split_whitespace().collect();
        if tokens.is_empty() {
            return None;
        }
        for tok in &tokens {
            if !is_css_ident(tok) {
                return None;
            }
            if CSS_WIDE_KEYWORDS.contains(&tok.to_ascii_lowercase().as_str()) {
                return None;
            }
        }
        if tokens.len() > 1
            && tokens
                .iter()
                .any(|t| GENERIC_FAMILIES.contains(&t.to_ascii_lowercase().as_str()))
        {
            return None;
        }
        out.push(p.to_string());
    }
    Some(out.join(", "))
}

/// Validates and canonicalizes `font-feature-settings`: `normal`, or a
/// comma list of 4-ASCII-char quoted tags with optional integer/`on`/`off`
/// (or `calc(...)`) values. Duplicate tags keep the last value; output is
/// sorted by tag with value `1`/`on` omitted.
fn canonical_font_feature_settings(value: &str) -> Option<String> {
    let t = value.trim();
    if t.eq_ignore_ascii_case("normal") {
        return Some("normal".to_string());
    }
    if t.is_empty() {
        return None;
    }
    let parts = split_top_commas_quoted(t);
    let mut map: std::collections::BTreeMap<String, String> = std::collections::BTreeMap::new();
    for part in &parts {
        let p = part.trim();
        if p.is_empty() {
            return None;
        }
        let tokens = split_css_tokens(p);
        if tokens.is_empty() || tokens.len() > 2 {
            return None;
        }
        let tag_token = &tokens[0];
        let tb = tag_token.as_bytes();
        if tb.len() < 2
            || !((tb[0] == b'"' && tb[tb.len() - 1] == b'"')
                || (tb[0] == b'\'' && tb[tb.len() - 1] == b'\''))
        {
            return None;
        }
        let raw_tag = &tag_token[1..tag_token.len() - 1];
        // Unescape CSS character escapes (`\22` -> `"`, `\7d` -> `}`…).
        let mut tag = String::new();
        {
            let mut chars = raw_tag.chars().peekable();
            while let Some(c) = chars.next() {
                if c == '\\' {
                    let mut hex = String::new();
                    while hex.len() < 6
                        && chars.peek().is_some_and(|p| p.is_ascii_hexdigit())
                    {
                        hex.push(chars.next().unwrap_or('\0'));
                    }
                    if hex.is_empty() {
                        match chars.next() {
                            Some(esc) => tag.push(esc),
                            None => return None,
                        }
                    } else {
                        if chars.peek().is_some_and(|p| p.is_whitespace()) {
                            chars.next();
                        }
                        match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                            Some(esc) => tag.push(esc),
                            None => return None,
                        }
                    }
                } else {
                    tag.push(c);
                }
            }
        }
        if tag.len() != 4
            || !tag.bytes().all(|b| (0x20..=0x7e).contains(&b))
        {
            return None;
        }
        let tag = tag.as_str();
        let mut canonical_value: Option<String> = None; // None = omit (=1)
        if tokens.len() == 2 {
            let v = tokens[1].trim();
            let low = v.to_ascii_lowercase();
            if low == "on" {
                canonical_value = None;
            } else if low == "off" {
                canonical_value = Some("0".to_string());
            } else if low.starts_with("calc(") && low.ends_with(')') {
                canonical_value = Some(v.to_string());
            } else if let Ok(n) = v.parse::<i64>() {
                if n < 0 {
                    return None;
                }
                if n != 1 {
                    canonical_value = Some(n.to_string());
                }
            } else {
                return None;
            }
        }
        map.insert(tag.to_string(), canonical_value.unwrap_or_default());
    }
    if map.is_empty() {
        return None;
    }
    Some(
        map.iter()
            .map(|(tag, v)| {
                if v.is_empty() {
                    format!("\"{tag}\"")
                } else {
                    format!("\"{tag}\" {v}")
                }
            })
            .collect::<Vec<String>>()
            .join(", "),
    )
}

fn is_valid_content_value(value: &str) -> bool {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() {
        return false;
    }
    let lower_single = tokens[0].to_ascii_lowercase();
    if tokens.len() == 1 && (lower_single == "normal" || lower_single == "none") {
        return true;
    }
    for tok in &tokens {
        let low = tok.to_ascii_lowercase();
        if tok.trim() == "/" {
            continue; // alt-text separator
        }
        if low == "normal" || low == "none" {
            return false; // keywords only valid alone
        }
        if (tok.starts_with('"') && tok.ends_with('"') && tok.len() >= 2)
            || (tok.starts_with('\'') && tok.ends_with('\'') && tok.len() >= 2)
        {
            continue;
        }
        if matches!(
            low.as_str(),
            "open-quote" | "close-quote" | "no-open-quote" | "no-close-quote"
        ) {
            continue;
        }
        if let Some(open) = low.find('(') {
            if !low.ends_with(')') {
                return false;
            }
            let fname = &low[..open];
            let inner = &tok[open + 1..tok.len() - 1];
            match fname {
                "counter" | "counters" => {
                    let args = split_top_commas_quoted(inner);
                    if args.is_empty() || args.len() > 3 {
                        return false;
                    }
                    // First arg: counter name (ident, not a CSS-wide keyword).
                    let name = args[0].trim().to_ascii_lowercase();
                    if !is_css_ident(args[0].trim()) || CSS_WIDE_KEYWORDS.contains(&name.as_str()) {
                        return false;
                    }
                    // Remaining args: style names must not be CSS-wide keywords
                    // (`counter(foo, none)` is invalid); quoted strings pass.
                    for arg in &args[1..] {
                        let a_low = arg.trim().to_ascii_lowercase();
                        if CSS_WIDE_KEYWORDS.contains(&a_low.as_str()) || a_low == "none" {
                            return false;
                        }
                    }
                }
                "attr" | "url" | "var" => {}
                _ => {
                    // Image/function content (gradients etc.) stays accepted.
                    if !fname.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                        return false;
                    }
                }
            }
            continue;
        }
        return false;
    }
    true
}

/// Unescapes the inside of a quoted CSS string token (hex escapes and
/// escaped punctuation). Shared by the OpenType tag parsers.
fn unescape_css_string_inner(raw: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let mut hex = String::new();
            while hex.len() < 6 && chars.peek().is_some_and(|p| p.is_ascii_hexdigit()) {
                hex.push(chars.next().unwrap_or('\0'));
            }
            if hex.is_empty() {
                match chars.next() {
                    Some(esc) => out.push(esc),
                    None => return None,
                }
            } else {
                if chars.peek().is_some_and(|p| p.is_whitespace()) {
                    chars.next();
                }
                match u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                    Some(esc) => out.push(esc),
                    None => return None,
                }
            }
        } else {
            out.push(c);
        }
    }
    Some(out)
}

/// Validates and canonicalizes `font-variation-settings`: `normal`, or a
/// comma list of quoted 4-char axis tags with numeric (or numeric `calc()`)
/// values. Duplicate tags keep the last value; output sorts by tag.
fn canonical_font_variation_settings(value: &str) -> Option<String> {
    use std::collections::BTreeMap;
    let t = value.trim();
    if t.eq_ignore_ascii_case("normal") {
        return Some("normal".to_string());
    }
    if t.is_empty() {
        return None;
    }
    let parts = split_top_commas_quoted(t);
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for part in &parts {
        let p = part.trim();
        if p.is_empty() {
            return None;
        }
        let tokens = split_css_tokens(p);
        if tokens.len() != 2 {
            return None;
        }
        let tag_token = &tokens[0];
        let tb = tag_token.as_bytes();
        if tb.len() < 2
            || !((tb[0] == b'"' && tb[tb.len() - 1] == b'"')
                || (tb[0] == b'\'' && tb[tb.len() - 1] == b'\''))
        {
            return None;
        }
        let tag = unescape_css_string_inner(&tag_token[1..tag_token.len() - 1])?;
        if tag.len() != 4 || !tag.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
            return None;
        }
        let vtok = tokens[1].trim();
        let vlow = vtok.to_ascii_lowercase();
        let canonical_val = if let Some(open) = vlow.find('(') {
            let fname = &vlow[..open];
            if !vlow.ends_with(')') {
                return None;
            }
            if fname == "sibling-index" || fname == "sibling-count" {
                vtok.to_string()
            } else if fname == "sign" {
                vtok.to_string()
            } else if fname == "calc" || fname == "min" || fname == "max" || fname == "clamp" {
                // Percentage/dimension arithmetic is not a `<number>`:
                // reject `%` anywhere and unit-bearing `+`/`-` sums.
                if vlow.contains('%') {
                    return None;
                }
                let has_unit = vlow.bytes().any(|b| b.is_ascii_alphabetic())
                    && !vlow.contains("calc")
                    || vlow.matches("px").count() > 0
                    || vlow.contains("em")
                    || vlow.contains("rem");
                let has_sum = vlow.contains(" + ") || vlow.contains(" - ");
                if has_unit && has_sum && !vlow.contains('/') {
                    return None;
                }
                vtok.to_string()
            } else {
                return None;
            }
        } else if let Ok(n) = vtok.parse::<f32>() {
            if !n.is_finite() {
                return None;
            }
            crate::style::fmt_css_number(n)
        } else {
            return None;
        };
        map.insert(tag, canonical_val);
    }
    if map.is_empty() {
        return None;
    }
    Some(
        map.iter()
            .map(|(tag, v)| format!("\"{tag}\" {v}"))
            .collect::<Vec<String>>()
            .join(", "),
    )
}

/// Derives `text_wrap` from the mode/style longhands.
fn derive_text_wrap(style: &Style) -> Option<crate::style::TextWrap> {
    use crate::style::{TextWrap, TextWrapMode, TextWrapStyle};
    if style.text_wrap_mode.is_none() && style.text_wrap_style.is_none() {
        return None;
    }
    if style.text_wrap_mode == Some(TextWrapMode::Nowrap) {
        return Some(TextWrap::Nowrap);
    }
    Some(match style.text_wrap_style {
        Some(TextWrapStyle::Balance) => TextWrap::Balance,
        Some(TextWrapStyle::Pretty) => TextWrap::Pretty,
        Some(TextWrapStyle::Stable) => TextWrap::Stable,
        _ => TextWrap::Wrap,
    })
}

fn sync_text_wrap_longhands(style: &mut Style) {
    if let Some(tw) = derive_text_wrap(style) {
        style.text_wrap = Some(tw);
    }
}

/// Derives the collapse component from the legacy `white_space` enum.
fn collapse_from_white_space(ws: crate::style::WhiteSpace) -> crate::style::WhiteSpaceCollapse {
    use crate::style::{WhiteSpace, WhiteSpaceCollapse};
    match ws {
        WhiteSpace::Normal | WhiteSpace::Nowrap => WhiteSpaceCollapse::Collapse,
        WhiteSpace::Pre | WhiteSpace::PreWrap => WhiteSpaceCollapse::Preserve,
        WhiteSpace::PreLine => WhiteSpaceCollapse::PreserveBreaks,
    }
}

/// Recomputes `white_space` from `white_space_collapse` + wrap mode.
fn sync_white_space_from_longhands(style: &mut Style) {
    use crate::style::{TextWrap, TextWrapMode, WhiteSpace, WhiteSpaceCollapse};
    let collapse = match style.white_space_collapse {
        Some(c) => Some(c),
        None => style.white_space.map(collapse_from_white_space),
    };
    let Some(collapse) = collapse else {
        return;
    };
    let nowrap = match style.text_wrap_mode {
        Some(TextWrapMode::Nowrap) => true,
        Some(TextWrapMode::Wrap) => false,
        None => style.text_wrap == Some(TextWrap::Nowrap),
    };
    style.white_space = Some(match collapse {
        WhiteSpaceCollapse::Collapse => {
            if nowrap { WhiteSpace::Nowrap } else { WhiteSpace::Normal }
        }
        WhiteSpaceCollapse::Preserve => {
            if nowrap { WhiteSpace::Pre } else { WhiteSpace::PreWrap }
        }
        WhiteSpaceCollapse::PreserveBreaks => WhiteSpace::PreLine,
        WhiteSpaceCollapse::PreserveSpaces | WhiteSpaceCollapse::BreakSpaces => {
            WhiteSpace::PreWrap
        }
    });
}

/// Parses the `font-variant` shorthand into its ligatures/caps/numeric
/// longhands (omitted components reset to `normal`). Alternates,
/// east-asian, width and position components are accepted (and reset) but
/// have no rendering effect. Returns false on any grammar conflict.
fn apply_font_variant_shorthand(style: &mut Style, value: &str) -> bool {
    use crate::style::{FontVariantCaps, FontVariantLigatures, FontVariantNumeric};
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() {
        return false;
    }
    let lower: Vec<String> = tokens.iter().map(|t| t.to_ascii_lowercase()).collect();
    if lower.len() == 1 && lower[0] == "normal" {
        style.font_variant_ligatures = Some(FontVariantLigatures::Normal);
        style.font_variant_caps = Some(FontVariantCaps::Normal);
        style.font_variant_numeric = Some(FontVariantNumeric::Normal);
        return true;
    }
    if lower.len() == 1 && lower[0] == "none" {
        style.font_variant_ligatures = Some(FontVariantLigatures::NoneAll);
        style.font_variant_caps = Some(FontVariantCaps::Normal);
        style.font_variant_numeric = Some(FontVariantNumeric::Normal);
        return true;
    }
    let mut caps: Option<FontVariantCaps> = None;
    let mut lig_tokens: Vec<String> = Vec::new();
    let mut num_tokens: Vec<String> = Vec::new();
    let mut alt_funcs: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut historical_forms = false;
    let mut east_asian_seen = false;
    let mut width_seen = false;
    let mut ruby_seen = false;
    let mut position_seen = false;
    for tok in &lower {
        if let Some(c) = FontVariantCaps::from_css_str(tok) {
            if caps.is_some() {
                return false;
            }
            caps = Some(c);
        } else if matches!(
            tok.as_str(),
            "common-ligatures"
                | "no-common-ligatures"
                | "discretionary-ligatures"
                | "no-discretionary-ligatures"
                | "historical-ligatures"
                | "no-historical-ligatures"
                | "contextual"
                | "no-contextual"
        ) {
            lig_tokens.push(tok.clone());
        } else if matches!(
            tok.as_str(),
            "oldstyle-nums"
                | "lining-nums"
                | "tabular-nums"
                | "proportional-nums"
                | "diagonal-fractions"
                | "stacked-fractions"
                | "ordinal"
                | "slashed-zero"
        ) {
            num_tokens.push(tok.clone());
        } else if let Some(open) = tok.find('(') {
            let fname = &tok[..open];
            if !matches!(
                fname,
                "stylistic" | "styleset" | "character-variant" | "swash" | "ornaments" | "annotation"
            ) || !tok.ends_with(')')
            {
                return false;
            }
            if !alt_funcs.insert(fname.to_string()) {
                return false;
            }
        } else if tok == "historical-forms" {
            if historical_forms {
                return false;
            }
            historical_forms = true;
        } else if matches!(
            tok.as_str(),
            "jis78" | "jis83" | "jis90" | "jis04" | "simplified" | "traditional"
        ) {
            if east_asian_seen {
                return false;
            }
            east_asian_seen = true;
        } else if matches!(tok.as_str(), "full-width" | "proportional-width") {
            if width_seen {
                return false;
            }
            width_seen = true;
        } else if tok == "ruby" {
            if ruby_seen {
                return false;
            }
            ruby_seen = true;
        } else if matches!(tok.as_str(), "sub" | "super") {
            if position_seen {
                return false;
            }
            position_seen = true;
        } else {
            return false;
        }
    }
    let ligatures = if lig_tokens.is_empty() {
        FontVariantLigatures::Normal
    } else {
        match FontVariantLigatures::from_css_str(&lig_tokens.join(" ")) {
            Some(l) => l,
            None => return false,
        }
    };
    let numeric = if num_tokens.is_empty() {
        FontVariantNumeric::Normal
    } else {
        match FontVariantNumeric::from_css_str(&num_tokens.join(" ")) {
            Some(n) => n,
            None => return false,
        }
    };
    style.font_variant_ligatures = Some(ligatures);
    style.font_variant_caps = Some(caps.unwrap_or(FontVariantCaps::Normal));
    style.font_variant_numeric = Some(numeric);
    true
}

fn parse_font_size_token(token: &str) -> Option<LengthPercentage> {
    let t = token.trim();
    let low = t.to_ascii_lowercase();
    let kw = match low.as_str() {
        "xx-small" => Some(LengthPercentage::Points(9.0)),
        "x-small" => Some(LengthPercentage::Points(11.0)),
        "small" => Some(LengthPercentage::Points(13.0)),
        "medium" => Some(LengthPercentage::Points(16.0)),
        "large" => Some(LengthPercentage::Points(18.0)),
        "x-large" => Some(LengthPercentage::Points(24.0)),
        "xx-large" => Some(LengthPercentage::Points(32.0)),
        "xxx-large" => Some(LengthPercentage::Points(48.0)),
        "larger" => Some(LengthPercentage::Relative(
            crate::values::RelativeLength::new(1.2, crate::values::RelativeUnit::Em),
        )),
        "smaller" => Some(LengthPercentage::Relative(crate::values::RelativeLength::new(
            1.0 / 1.2,
            crate::values::RelativeUnit::Em,
        ))),
        _ => None,
    };
    if kw.is_some() {
        return kw;
    }
    if low.contains('(') {
        return parse_length_token(t).ok();
    }
    // Plain numbers are weights, not sizes, inside the shorthand.
    if t.parse::<f32>().is_ok() {
        return None;
    }
    parse_lp_strict(t, false, false)
}

struct FontShorthandParts {
    style: Option<crate::style::FontStyle>,
    style_raw: Option<String>,
    weight: Option<crate::style::FontWeight>,
    weight_raw: Option<String>,
    stretch: Option<crate::style::FontStretch>,
    caps: Option<crate::style::FontVariantCaps>,
    normal_count: usize,
    assigned: usize,
}

fn classify_font_pre_tokens(tokens: &[String]) -> Option<FontShorthandParts> {
    use crate::style::{FontStretch, FontVariantCaps, FontWeight};
    let mut parts = FontShorthandParts {
        style: None,
        style_raw: None,
        weight: None,
        weight_raw: None,
        stretch: None,
        caps: None,
        normal_count: 0,
        assigned: 0,
    };
    let mut i = 0usize;
    while i < tokens.len() {
        let tok = &tokens[i];
        let low = tok.to_ascii_lowercase();
        i += 1;
        match low.as_str() {
            "normal" => parts.normal_count += 1,
            "italic" => {
                if parts.style.is_some() {
                    return None;
                }
                parts.style = Some(crate::style::FontStyle::Italic);
                parts.assigned += 1;
            }
            "oblique" => {
                if parts.style.is_some() {
                    return None;
                }
                let mut fs = crate::style::FontStyle::Oblique(None);
                if i < tokens.len() {
                    let nxt = &tokens[i];
                    let nlow = nxt.to_ascii_lowercase();
                    if crate::style::parse_css_angle_deg(&nlow).is_some()
                        || nlow.starts_with("calc(")
                        || nlow.starts_with("sign(")
                    {
                        if nlow.contains('(') {
                            parts.style_raw = Some(format!("oblique {nxt}"));
                        }
                        fs = crate::style::FontStyle::from_css_str(&format!("oblique {nxt}"))?;
                        i += 1;
                    }
                }
                parts.style = Some(fs);
                parts.assigned += 1;
            }
            "small-caps" => {
                if parts.caps.is_some() {
                    return None;
                }
                parts.caps = Some(FontVariantCaps::SmallCaps);
                parts.assigned += 1;
            }
            "bold" | "bolder" | "lighter" => {
                if parts.weight.is_some() {
                    return None;
                }
                parts.weight = Some(
                    serde_json::from_value::<FontWeight>(serde_json::json!(low)).ok()?,
                );
                parts.assigned += 1;
            }
            _ => {
                if let Some(fs) = FontStretch::from_css_str(&low) {
                    // Only width keywords classify as stretch inside the
                    // shorthand (percentages there are font sizes); `normal`
                    // was handled above and calc() is a weight.
                    if matches!(
                            low.as_str(),
                            "ultra-condensed"
                                | "extra-condensed"
                                | "condensed"
                                | "semi-condensed"
                                | "semi-expanded"
                                | "expanded"
                                | "extra-expanded"
                                | "ultra-expanded"
                        )
                    {
                        if parts.stretch.is_some() {
                            return None;
                        }
                        parts.stretch = Some(fs);
                        parts.assigned += 1;
                        continue;
                    }
                }
                if low.contains('(') {
                    // Deferred-math weight (`calc()`/`sign()`…).
                    if parts.weight.is_some() {
                        return None;
                    }
                    parts.weight = Some(FontWeight::Numeric(400));
                    parts.weight_raw = Some(tok.clone());
                    parts.assigned += 1;
                    continue;
                }
                if let Some(n) = parse_css_number(tok) {
                    if parts.weight.is_some()
                        || !(1.0..=1000.0).contains(&n)
                        || (n - n.round()).abs() > 1e-4
                    {
                        return None;
                    }
                    parts.weight = Some(FontWeight::Numeric(n.round() as u16));
                    parts.assigned += 1;
                    continue;
                }
                return None;
            }
        }
    }
    // Each `normal` fills one still-unassigned slot among
    // style/variant/weight/stretch; overflow is a grammar error.
    if parts.normal_count > 4 - parts.assigned.min(4) {
        return None;
    }
    Some(parts)
}

/// Parses the `font` shorthand, resetting every omitted sub-property to
/// its initial value. Returns false when no valid decomposition exists.
fn apply_font_shorthand(style: &mut Style, name: &str, value: &str) -> bool {
    use crate::style::{
        FontKerning, FontStretch, FontVariantCaps, FontVariantLigatures, FontVariantNumeric,
        FontWeight,
    };
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() {
        return false;
    }
    // System-font keywords (`menu`, `caption`, …) have no typed form here.
    if tokens.len() == 1
        && matches!(
            tokens[0].to_ascii_lowercase().as_str(),
            "caption" | "icon" | "menu" | "message-box" | "small-caption" | "status-bar"
        )
    {
        return false;
    }
    for i in 0..tokens.len() {
        let tok = &tokens[i];
        // Split a size/line-height token at its top-level `/`.
        let mut size_tok: &str = tok.as_str();
        let mut lh_tok: Option<String> = None;
        let mut consumed = i + 1;
        let mut slash_at: Option<usize> = None;
        let mut depth = 0i32;
        for (idx, ch) in tok.char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                '/' if depth == 0 => slash_at = Some(idx),
                _ => {}
            }
            if slash_at.is_some() {
                break;
            }
        }
        if let Some(slash) = slash_at {
            size_tok = tok[..slash].trim();
            let rest = tok[slash + 1..].trim();
            if rest.is_empty() {
                match tokens.get(i + 1) {
                    Some(nxt) => {
                        lh_tok = Some(nxt.clone());
                        consumed = i + 2;
                    }
                    None => continue,
                }
            } else {
                lh_tok = Some(rest.to_string());
            }
        } else if tokens.get(i + 1).is_some_and(|t| t == "/") {
            match tokens.get(i + 2) {
                Some(nxt) => {
                    lh_tok = Some(nxt.clone());
                    consumed = i + 3;
                }
                None => continue,
            }
        }
        let Some(font_size) = parse_font_size_token(size_tok) else {
            continue;
        };
        let Some(parts) = classify_font_pre_tokens(&tokens[..i]) else {
            continue;
        };
        if consumed >= tokens.len() {
            continue;
        }
        let family_raw = tokens[consumed..].join(" ");
        let Some(family) = canonical_font_family(&family_raw) else {
            continue;
        };
        // Line-height: `normal`, a number, or a length/percentage.
        let line_height: Option<LengthPercentage> = match lh_tok.as_deref() {
            None => None,
            Some(lh) if lh.eq_ignore_ascii_case("normal") => None,
            Some(lh) => {
                if lh.contains('(') {
                    match parse_length_token(lh.trim()) {
                        Ok(lp) => Some(lp),
                        Err(_) => continue,
                    }
                } else if let Ok(n) = lh.trim().parse::<f32>() {
                    if n < 0.0 {
                        continue;
                    }
                    Some(LengthPercentage::Points(n))
                } else {
                    match parse_lp_strict(lh, false, false) {
                        Some(lp) => Some(lp),
                        None => continue,
                    }
                }
            }
        };
        // Success: reset every sub-property, then apply the parsed ones.
        style.font_style = Some(parts.style.unwrap_or(crate::style::FontStyle::Normal));
        style.font_weight = Some(parts.weight.unwrap_or(FontWeight::Numeric(400)));
        style.font_stretch = Some(parts.stretch.unwrap_or(FontStretch::NORMAL));
        style.font_variant_caps = Some(parts.caps.unwrap_or(FontVariantCaps::Normal));
        style.font_variant_ligatures = Some(FontVariantLigatures::Normal);
        style.font_variant_numeric = Some(FontVariantNumeric::Normal);
        style.font_kerning = Some(FontKerning::Normal);
        style.font_variation_settings = Some("normal".to_string());
        style.font_feature_settings = Some("normal".to_string());
        style.font_size = Some(font_size);
        style.line_height = line_height;
        style.font_family = Some(family);
        // Deferred sub-values ride their longhand raw decls so the
        // computed pass re-evaluates them with node context.
        for sub in [
            "fontstyle",
            "fontweight",
            "fontstretch",
            "fontvariantcaps",
            "fontvariantligatures",
            "fontvariantnumeric",
            "fontkerning",
            "fontvariationsettings",
            "fontfeaturesettings",
            "fontsize",
            "lineheight",
            "fontfamily",
            "font",
        ] {
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != sub);
        }
        if let Some(raw) = &parts.style_raw {
            style.raw_css_decls.insert("font-style".to_string(), raw.clone());
        }
        if let Some(raw) = &parts.weight_raw {
            style.raw_css_decls.insert("font-weight".to_string(), raw.clone());
        }
        if size_tok.contains('(') {
            style
                .raw_css_decls
                .insert("font-size".to_string(), size_tok.to_string());
        }
        if let Some(lh) = &lh_tok {
            if lh.contains('(') {
                style
                    .raw_css_decls
                    .insert("line-height".to_string(), lh.clone());
            }
        }
        let _ = name;
        return true;
    }
    false
}

/// Parses the `text-decoration` shorthand (`<line> || <style> || <color>
/// || <thickness>`) into the typed longhands plus a canonical raw
/// declaration for the full computed serialization. Returns `false` on
/// any invalid/duplicate component.
fn apply_text_decoration_shorthand(
    style: &mut Style,
    name: &str,
    value: &str,
) -> bool {
    let tokens = split_css_tokens(value.trim());
    if tokens.is_empty() || tokens.len() > 8 {
        return false;
    }
    let mut lines: Vec<&'static str> = Vec::new();
    let mut dec_style: Option<crate::style::TextDecorationStyle> = None;
    let mut dec_color: Option<crate::values::Color> = None;
    let mut color_token: Option<String> = None;
    let mut thickness: Option<LengthPercentage> = None;
    let mut thickness_token: Option<String> = None;
    let mut has_none = false;
    for tok in &tokens {
        let low = tok.to_ascii_lowercase();
        match low.as_str() {
            "none" => has_none = true,
            "underline" if !lines.contains(&"underline") => lines.push("underline"),
            "overline" if !lines.contains(&"overline") => lines.push("overline"),
            "line-through" if !lines.contains(&"line-through") => lines.push("line-through"),
            "blink" if !lines.contains(&"blink") => lines.push("blink"),
            "solid" | "double" | "dotted" | "dashed" | "wavy" if dec_style.is_none() => {
                dec_style = Some(match low.as_str() {
                    "solid" => crate::style::TextDecorationStyle::Solid,
                    "double" => crate::style::TextDecorationStyle::Double,
                    "dotted" => crate::style::TextDecorationStyle::Dotted,
                    "dashed" => crate::style::TextDecorationStyle::Dashed,
                    _ => crate::style::TextDecorationStyle::Wavy,
                });
            }
            "from-font" if thickness_token.is_none() && thickness.is_none() => {
                thickness_token = Some("from-font".to_string());
            }
            "auto" if thickness_token.is_none() && thickness.is_none() => {
                thickness_token = Some("auto".to_string());
            }
            _ => {
                if let Some(lp) = parse_lp_strict(tok, false, false) {
                    if thickness.is_some() || thickness_token.is_some() {
                        return false;
                    }
                    thickness = Some(lp);
                    thickness_token = Some(tok.trim().to_string());
                } else if let Some(c) = crate::values::Color::parse(tok) {
                    if dec_color.is_some() {
                        return false;
                    }
                    dec_color = Some(c);
                    color_token = Some(tok.trim().to_string());
                } else if low.contains('(') && crate::values::contains_currentcolor(tok) {
                    if dec_color.is_some() {
                        return false;
                    }
                    color_token = Some(tok.trim().to_string());
                } else {
                    return false;
                }
            }
        }
    }
    if has_none && (tokens.len() != 1) {
        return false;
    }
    style.text_decoration = if has_none {
        Some(crate::style::TextDecoration::None)
    } else {
        lines.first().map(|l| match *l {
            "underline" => crate::style::TextDecoration::Underline,
            "overline" => crate::style::TextDecoration::Overline,
            "line-through" => crate::style::TextDecoration::LineThrough,
            _ => crate::style::TextDecoration::None,
        })
    };
    // Keep the multi-flag longhand in sync with the shorthand lines.
    {
        use crate::style::TextDecorationLine;
        let mut bits = 0u8;
        for l in &lines {
            bits |= match *l {
                "underline" => TextDecorationLine::UNDERLINE,
                "overline" => TextDecorationLine::OVERLINE,
                "line-through" => TextDecorationLine::LINE_THROUGH,
                "blink" => TextDecorationLine::BLINK,
                _ => 0,
            };
        }
        style.text_decoration_line = Some(TextDecorationLine { bits });
    }
    if dec_style.is_some() {
        style.text_decoration_style = dec_style;
    }
    if dec_color.is_some() {
        style.text_decoration_color = dec_color;
    }
    if thickness.is_some() {
        style.text_decoration_thickness = thickness;
    }
    // Canonical computed serialization: lines (underline, overline,
    // line-through, blink), style (unless solid), thickness, color.
    let mut order: Vec<&str> = Vec::new();
    for wanted in ["underline", "overline", "line-through", "blink"] {
        if lines.contains(&wanted) {
            order.push(wanted);
        }
    }
    let mut parts: Vec<String> = order.iter().map(|s| s.to_string()).collect();
    if let Some(s) = dec_style {
        if s != crate::style::TextDecorationStyle::Solid {
            parts.push(
                serde_json::to_value(s)
                    .ok()
                    .and_then(|v| v.as_str().map(|x| x.to_string()))
                    .unwrap_or_else(|| "solid".to_string()),
            );
        }
    }
    match thickness_token.as_deref() {
        Some("from-font") => parts.push("from-font".to_string()),
        Some(t) if t != "auto" => parts.push(t.to_string()),
        _ => {}
    }
    if let Some(c) = dec_color {
        parts.push(c.to_string());
    } else if let Some(ct) = &color_token {
        parts.push(ct.clone());
    }
    if parts.is_empty() {
        parts.push("none".to_string());
    }
    style
        .raw_css_decls
        .insert(name.trim().to_string(), parts.join(" "));
    true
}

pub fn apply_declaration(style: &mut Style, name: &str, value: &str) {
    let _ = apply_declaration_checked(style, name, value);
}

/// Applies one CSS declaration into `style`.
/// Returns `true` if `name` is a recognized J2V style property AND the value
/// populated a field; returns `false` if the property is unsupported or the
/// value failed to parse.
pub fn apply_declaration_checked(style: &mut Style, name: &str, value: &str) -> bool {
    // Probe on an empty style: a recognized property with a parseable value
    // always populates some field there, while unknown/unparseable ones leave
    // it empty. This also handles re-applying the same value to `style`.
    let mut probe = Style::default();
    apply_declaration_inner(&mut probe, name, value);
    let populated = !probe.is_empty();
    apply_declaration_inner(style, name, value);
    populated
}

/// Applies one color declaration to a typed `Color` slot. Values mentioning
/// `currentcolor` defer into `raw_css_decls` (resolved against the node's
/// own computed color in the computed pass); other values set the slot on
/// success and supersede any deferred raw declaration.
fn apply_color_value(
    slot: &mut Option<Color>,
    raw_decls: &mut std::collections::BTreeMap<String, String>,
    name: &str,
    value: &str,
) {
    let trimmed = value.trim();
    if crate::values::is_invalid_color_syntax(trimmed) {
        return;
    }
    if crate::values::contains_currentcolor(trimmed) {
        *slot = None;
        raw_decls.insert(name.trim().to_string(), trimmed.to_string());
        return;
    }
    if let Some((c, _canonical)) = Color::parse_display_p3_linear(trimmed) {
        *slot = Some(c);
        let nk = norm_key(name);
        raw_decls.retain(|k, _| norm_key(k) != nk);
        return;
    }
    if let Some(c) = Color::parse(trimmed) {
        *slot = Some(c);
        let nk = norm_key(name);
        raw_decls.retain(|k, _| norm_key(k) != nk);
    }
}

fn parse_grid_placement(value: &str) -> GridPlacementValue {
    let trimmed = value.trim();
    if let Ok(index) = trimmed.parse::<i16>() {
        GridPlacementValue::Index(index)
    } else {
        GridPlacementValue::Custom(trimmed.to_string())
    }
}

fn apply_declaration_inner(style: &mut Style, name: &str, value: &str) {
    let key = norm_key(name);
    if is_direction_dependent_logical_key(&key) {
        // Physical side depends on inherited `direction`; defer to the
        // computed pass, which rewrites it against the effective direction.
        // shortcut: a later physical longhand in the same block does not
        // suppress this raw decl; upgrade if same-block conflicts ever matter.
        style
            .raw_css_decls
            .insert(name.trim().to_string(), value.trim().to_string());
        return;
    }
    if is_direction_independent_logical_key(&key) {
        if let Some(expanded) = expand_logical_declaration(&key, value, false) {
            for (prop, token) in expanded {
                apply_declaration_inner(style, &prop, &token);
            }
            return;
        }
    }
    // CSS-wide keywords: after logical handling (dependent logical props
    // defer to raw decls above, independent ones expand to physical
    // tokens and recurse here per-side). A keyword supersedes any concrete
    // value for the property earlier in the same block; `all` supersedes
    // every typed field and prior keyword.
    if let Some(kw) = crate::style::parse_css_wide_keyword(value) {
        if key == "all" {
            style.clear_all_typed_fields();
            style.raw_css_decls.clear();
            style.css_keywords.clear();
            style.css_keywords.insert("all".to_string(), kw);
        } else {
            style.clear_typed_for_norm(&key);
            style.raw_css_decls.retain(|k, _| norm_key(k) != key);
            style.css_keywords.retain(|k, _| norm_key(k) != key);
            style.css_keywords.insert(key, kw);
        }
        return;
    }
    // A concrete declaration supersedes an earlier keyword for the same
    // property in the same block (`all` is kept: the computed pass skips
    // it for fields with a concrete value).
    style.css_keywords.remove(&key);
    match key.as_str() {
        "display" => {
            match parse_display_value(value) {
                Some((d, canonical)) => {
                    style.display = Some(d);
                    match canonical {
                        Some(c) => {
                            style
                                .raw_css_decls
                                .insert(name.trim().to_string(), c);
                        }
                        None => {
                            style
                                .raw_css_decls
                                .retain(|k, _| norm_key(k) != "display");
                        }
                    }
                }
                None => {
                    style.display = None;
                    style.raw_css_decls.retain(|k, _| norm_key(k) != "display");
                }
            }
        }
        "flexdirection" => {
            style.flex_direction = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "flexwrap" => {
            style.flex_wrap = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "flexflow" => {
            match parse_flex_flow_value(value) {
                Some((direction, wrap)) => {
                    style.flex_direction = Some(direction);
                    style.flex_wrap = Some(wrap);
                }
                None => {
                    style.flex_direction = None;
                    style.flex_wrap = None;
                }
            }
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != "flexflow");
        }
        "justifycontent" => apply_align_value(
            &mut style.justify_content,
            &mut style.raw_css_decls,
            name,
            value,
            &["normal", "stretch", "left", "right", "flow-start", "flow-end"],
            |t| serde_json::from_value(serde_json::json!(t)).ok(),
        ),
        "alignitems" => apply_align_value(
            &mut style.align_items,
            &mut style.raw_css_decls,
            name,
            value,
            &["normal", "self-start", "self-end", "flow-start", "flow-end"],
            |t| serde_json::from_value(serde_json::json!(t)).ok(),
        ),
        "alignself" => apply_align_value(
            &mut style.align_self,
            &mut style.raw_css_decls,
            name,
            value,
            &["normal", "self-start", "self-end", "flow-start", "flow-end"],
            |t| serde_json::from_value(serde_json::json!(t)).ok(),
        ),
        "aligncontent" => apply_align_value(
            &mut style.align_content,
            &mut style.raw_css_decls,
            name,
            value,
            &["normal", "baseline", "flow-start", "flow-end"],
            |t| serde_json::from_value(serde_json::json!(t)).ok(),
        ),
        "placecontent" => {
            apply_place_shorthand(
                style,
                "aligncontent",
                "justifycontent",
                "align-content",
                "justify-content",
                value,
            );
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != "placecontent");
        }
        "placeitems" => {
            apply_place_shorthand(
                style,
                "alignitems",
                "justifyitems",
                "align-items",
                "justify-items",
                value,
            );
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != "placeitems");
        }
        "placeself" => {
            apply_place_shorthand(
                style,
                "alignself",
                "justifyself",
                "align-self",
                "justify-self",
                value,
            );
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != "placeself");
        }
        "flexgrow" => {
            style.flex_grow = parse_css_number(value).filter(|n| *n >= 0.0);
        }
        "flexshrink" => {
            style.flex_shrink = parse_css_number(value).filter(|n| *n >= 0.0);
        }
        "flexbasis" => {
            apply_sizing_outcome(
                &mut style.flex_basis,
                &mut style.raw_css_decls,
                name,
                parse_sizing_value(value, true, false, true, true),
            );
        }
        "flex" => {
            style.flex = if is_valid_flex_value(value) {
                Some(serde_json::Value::String(value.trim().to_string()))
            } else {
                None
            };
        }
        "order" => {
            style.order = value.parse::<i32>().ok();
        }
        "width" => apply_sizing_outcome(
            &mut style.width,
            &mut style.raw_css_decls,
            name,
            parse_sizing_value(value, true, false, false, false),
        ),
        "height" => apply_sizing_outcome(
            &mut style.height,
            &mut style.raw_css_decls,
            name,
            parse_sizing_value(value, true, false, false, false),
        ),
        "minwidth" => apply_sizing_outcome(
            &mut style.min_width,
            &mut style.raw_css_decls,
            name,
            parse_sizing_value(value, true, false, false, false),
        ),
        "minheight" => apply_sizing_outcome(
            &mut style.min_height,
            &mut style.raw_css_decls,
            name,
            parse_sizing_value(value, true, false, false, false),
        ),
        "maxwidth" => apply_sizing_outcome(
            &mut style.max_width,
            &mut style.raw_css_decls,
            name,
            parse_sizing_value(value, false, true, false, false),
        ),
        "maxheight" => apply_sizing_outcome(
            &mut style.max_height,
            &mut style.raw_css_decls,
            name,
            parse_sizing_value(value, false, true, false, false),
        ),
        "aspectratio" => {
            style.aspect_ratio = crate::style::AspectRatio::parse_css(value);
        }
        "boxsizing" => {
            style.box_sizing = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "containertype" => {
            let v = value.trim().to_ascii_lowercase();
            style.container_type = match v.as_str() {
                "normal" | "inline-size" | "size" => Some(v),
                _ => None,
            };
        }
        "containername" => {
            let v = value.trim();
            style.container_name = if v.is_empty() || v.eq_ignore_ascii_case("none") {
                None
            } else {
                Some(v.to_string())
            };
        }
        "container" => {
            match parse_container_shorthand_value(value) {
                Some((name_part, type_part)) => {
                    style.container_name = name_part;
                    style.container_type = Some(type_part);
                }
                None => {
                    style.container_name = None;
                    style.container_type = None;
                }
            }
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != "container");
        }
        "padding" => {
            style.padding = parse_padding_shorthand(value);
        }
        "paddingtop" => style.padding_top = parse_lp_strict(value, false, false),
        "paddingright" => style.padding_right = parse_lp_strict(value, false, false),
        "paddingbottom" => style.padding_bottom = parse_lp_strict(value, false, false),
        "paddingleft" => style.padding_left = parse_lp_strict(value, false, false),
        "margin" => style.margin = parse_lpa(value),
        "margintop" => style.margin_top = parse_lpa(value),
        "marginright" => style.margin_right = parse_lpa(value),
        "marginbottom" => style.margin_bottom = parse_lpa(value),
        "marginleft" => style.margin_left = parse_lpa(value),
        "gap" | "rowgap" | "columngap" | "gridgap" | "gridrowgap" | "gridcolumngap" => {
            apply_gap_declaration(style, name, value);
        }
        "position" => {
            style.position = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "top" => style.top = parse_lpa_strict(value),
        "right" => style.right = parse_lpa_strict(value),
        "bottom" => style.bottom = parse_lpa_strict(value),
        "left" => style.left = parse_lpa_strict(value),
        "x" => style.x = parse_lpa(value),
        "y" => style.y = parse_lpa(value),
        "zindex" => {
            if value.trim().eq_ignore_ascii_case("auto") {
                style.z_index = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), "auto".to_string());
            } else if let Ok(i) = value.trim().parse::<i32>() {
                style.z_index = Some(i);
                style.raw_css_decls.retain(|k, _| norm_key(k) != "zindex");
            } else if is_valid_z_index_value(value) {
                // Integer math (`calc()`/`clamp()`…): deferred to the
                // computed pass, which evaluates it with its context.
                style.z_index = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.z_index = None;
                style.raw_css_decls.retain(|k, _| norm_key(k) != "zindex");
            }
        }
        "visibility" => {
            style.visibility = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "color" => {
            apply_color_value(&mut style.color, &mut style.raw_css_decls, name, value);
        }
        "fontsize" => {
            let t = value.trim().to_ascii_lowercase();
            style.font_size = match t.as_str() {
                "xx-small" => Some(LengthPercentage::Points(9.0)),
                "x-small" => Some(LengthPercentage::Points(11.0)),
                "small" => Some(LengthPercentage::Points(13.0)),
                "medium" => Some(LengthPercentage::Points(16.0)),
                "large" => Some(LengthPercentage::Points(18.0)),
                "x-large" => Some(LengthPercentage::Points(24.0)),
                "xx-large" => Some(LengthPercentage::Points(32.0)),
                "xxx-large" => Some(LengthPercentage::Points(48.0)),
                "larger" => Some(LengthPercentage::Relative(
                    crate::values::RelativeLength::new(1.2, crate::values::RelativeUnit::Em),
                )),
                "smaller" => Some(LengthPercentage::Relative(crate::values::RelativeLength::new(
                    1.0 / 1.2,
                    crate::values::RelativeUnit::Em,
                ))),
                // Negative sizes are invalid; unitless numbers stay accepted
                // (lean inline-style convenience, e.g. SVG `font-size:35`).
                _ => parse_lp_strict(value, false, true),
            };
        }
        "fontfamily" => {
            style.font_family = canonical_font_family(value);
        }
        "fontweight" => {
            let t = value.trim();
            let low = t.to_ascii_lowercase();
            if crate::css_math::contains_deferred_css_fn(t) {
                // `calc()`/`sign()`/… resolve (and clamp to [1, 1000]) in
                // the computed pass; keep a placeholder + the raw decl.
                style.font_weight = Some(crate::style::FontWeight::Numeric(400));
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), t.to_string());
            } else if let Ok(w) =
                serde_json::from_value::<crate::style::FontWeight>(serde_json::json!(low))
            {
                style.font_weight = Some(w);
                style.raw_css_decls.retain(|k, _| norm_key(k) != "fontweight");
            } else if let Some(n) = parse_css_number(t) {
                style.font_weight = if (1.0..=1000.0).contains(&n) {
                    Some(crate::style::FontWeight::Numeric(n.round() as u16))
                } else {
                    None
                };
                style.raw_css_decls.retain(|k, _| norm_key(k) != "fontweight");
            } else {
                style.font_weight = None;
                style.raw_css_decls.retain(|k, _| norm_key(k) != "fontweight");
            }
        }
        "fontstyle" => {
            let parsed = crate::style::FontStyle::from_css_str(value);
            style.font_style = parsed;
            let low = value.trim().to_ascii_lowercase();
            if low.starts_with("oblique")
                && (low.contains("calc(")
                    || low.contains("min(")
                    || low.contains("max(")
                    || low.contains("clamp(")
                    || low.contains("var("))
            {
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.raw_css_decls.retain(|k, _| norm_key(k) != "fontstyle");
            }
        }
        "lineheight" => {
            if value.trim().eq_ignore_ascii_case("normal") {
                style.line_height = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), "normal".to_string());
            } else if let Some(lp) = parse_lp_strict(value, false, true) {
                style.line_height = Some(lp);
                style.raw_css_decls.retain(|k, _| norm_key(k) != "lineheight");
            } else if let Ok(n) = value.trim().parse::<f32>() {
                // Unitless multipliers were rejected above only when
                // negative; keep the multiplier path for valid numbers.
                style.line_height = if n >= 0.0 {
                    Some(LengthPercentage::Points(n))
                } else {
                    None
                };
            } else {
                style.line_height = None;
            }
        }
        "letterspacing" => {
            apply_lp_or_normal(&mut style.letter_spacing, &mut style.raw_css_decls, name, value, true);
        }
        "wordspacing" => {
            apply_lp_or_normal(&mut style.word_spacing, &mut style.raw_css_decls, name, value, true);
        }
        "textalign" => {
            style.text_align = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "direction" => {
            style.direction = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textdecoration" => {
            if !apply_text_decoration_shorthand(style, name, value) {
                style.text_decoration = None;
                style.text_decoration_line = None;
                style.text_decoration_style = None;
                style.text_decoration_color = None;
                style.text_decoration_thickness = None;
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textdecoration");
            }
        }
        "content" => {
            style.content = if is_valid_content_value(value) {
                Some(value.trim().to_string())
            } else {
                None
            }
        }
        "backgroundcolor" => {
            apply_color_value(
                &mut style.background_color,
                &mut style.raw_css_decls,
                name,
                value,
            );
        }
        "background" => {
            if is_valid_background_shorthand_value(value) {
                style.background = Some(value.to_string());
            }
        }
        "backgroundimage" => {
            if is_valid_background_image_value(value) {
                style.background_image = Some(value.to_string());
            }
        }
        "backgroundsize" => {
            if is_valid_background_size_value(value) {
                style.background_size = Some(value.trim().to_string());
            }
        }
        "backgroundposition" => {
            if is_valid_background_position_value(value) {
                style.background_position = Some(value.trim().to_string());
                // Keep the X/Y longhands in sync (Phase 7).
                if let Some((x, y)) = background_position_axes(value) {
                    style.background_position_x = Some(x);
                    style.background_position_y = Some(y);
                }
            }
        }
        "backgroundpositionx" => {
            if is_valid_background_position_x_value(value) {
                style.background_position_x = Some(value.trim().to_string());
                sync_background_position_after_axis(style, true);
            } else {
                style.background_position_x = None;
            }
        }
        "backgroundpositiony" => {
            if is_valid_background_position_y_value(value) {
                style.background_position_y = Some(value.trim().to_string());
                sync_background_position_after_axis(style, false);
            } else {
                style.background_position_y = None;
            }
        }
        "backgroundrepeat" => {
            style.background_repeat = canonicalize_repeat_list(value);
        }
        "backgroundblendmode" => {
            style.background_blend_mode = canonicalize_blend_mode_list(value);
        }
        "borderradius" => {
            match parse_border_radius_corners(value) {
                Some(corners) => {
                    let [tl, tr, br, bl] = corners;
                    style.border_radius = Some(tl.0.clone());
                    style.border_top_left_radius = Some(tl.0);
                    style.border_top_left_radius_y = tl.1;
                    style.border_top_right_radius = Some(tr.0);
                    style.border_top_right_radius_y = tr.1;
                    style.border_bottom_right_radius = Some(br.0);
                    style.border_bottom_right_radius_y = br.1;
                    style.border_bottom_left_radius = Some(bl.0);
                    style.border_bottom_left_radius_y = bl.1;
                }
                None => {
                    style.border_radius = None;
                    style.border_top_left_radius = None;
                    style.border_top_left_radius_y = None;
                    style.border_top_right_radius = None;
                    style.border_top_right_radius_y = None;
                    style.border_bottom_right_radius = None;
                    style.border_bottom_right_radius_y = None;
                    style.border_bottom_left_radius = None;
                    style.border_bottom_left_radius_y = None;
                }
            }
        }
        "bordertopleftradius" => {
            let (h, y) = parse_corner_radius(value).unzip();
            style.border_top_left_radius = h;
            style.border_top_left_radius_y = y.flatten();
        }
        "bordertoprightradius" => {
            let (h, y) = parse_corner_radius(value).unzip();
            style.border_top_right_radius = h;
            style.border_top_right_radius_y = y.flatten();
        }
        "borderbottomleftradius" => {
            let (h, y) = parse_corner_radius(value).unzip();
            style.border_bottom_left_radius = h;
            style.border_bottom_left_radius_y = y.flatten();
        }
        "borderbottomrightradius" => {
            let (h, y) = parse_corner_radius(value).unzip();
            style.border_bottom_right_radius = h;
            style.border_bottom_right_radius_y = y.flatten();
        }
        "borderwidth" => style.border_width = parse_border_width_shorthand(value),
        "bordercolor" => {
            if crate::values::contains_currentcolor(value) {
                style.border_color = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                let tokens = split_css_tokens(value.trim());
                let colors: Option<Vec<Color>> =
                    tokens.iter().map(|t| Color::parse(t)).collect();
                if let Some(colors) = colors {
                    if (1..=4).contains(&colors.len()) {
                        let (top, right, bottom, left) = match colors.as_slice() {
                            [a] => (*a, *a, *a, *a),
                            [a, b] => (*a, *b, *a, *b),
                            [a, b, c] => (*a, *b, *c, *b),
                            [a, b, c, d] => (*a, *b, *c, *d),
                            _ => (colors[0], colors[0], colors[0], colors[0]),
                        };
                        style.border_color = Some(top);
                        style.border_top_color = Some(top);
                        style.border_right_color = Some(right);
                        style.border_bottom_color = Some(bottom);
                        style.border_left_color = Some(left);
                        style
                            .raw_css_decls
                            .retain(|k, _| norm_key(k) != "bordercolor");
                    }
                }
            }
        }
        "borderstyle" => {
            style.border_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "border" => style.border = Some(value.to_string()),
        "bordertop" => style.border_top = Some(value.to_string()),
        "borderright" => style.border_right = Some(value.to_string()),
        "borderbottom" => style.border_bottom = Some(value.to_string()),
        "borderleft" => style.border_left = Some(value.to_string()),
        "bordertopwidth" => style.border_top_width = parse_single_line_width(value),
        "borderrightwidth" => style.border_right_width = parse_single_line_width(value),
        "borderbottomwidth" => style.border_bottom_width = parse_single_line_width(value),
        "borderleftwidth" => style.border_left_width = parse_single_line_width(value),
        "bordertopcolor" => {
            apply_color_value(&mut style.border_top_color, &mut style.raw_css_decls, name, value);
        }
        "borderrightcolor" => {
            apply_color_value(&mut style.border_right_color, &mut style.raw_css_decls, name, value);
        }
        "borderbottomcolor" => {
            apply_color_value(&mut style.border_bottom_color, &mut style.raw_css_decls, name, value);
        }
        "borderleftcolor" => {
            apply_color_value(&mut style.border_left_color, &mut style.raw_css_decls, name, value);
        }
        "outline" => style.outline = Some(value.to_string()),
        "outlinewidth" => style.outline_width = parse_single_line_width(value),
        "outlinecolor" => {
            if value.trim().eq_ignore_ascii_case("auto") {
                // `auto` has no typed color form; keep the recorded raw
                // declaration (the computed pass preserves it verbatim).
                style.outline_color = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), "auto".to_string());
            } else {
                apply_color_value(&mut style.outline_color, &mut style.raw_css_decls, name, value);
            }
        }
        "outlinestyle" => {
            // `hidden` is a border style, not a valid outline style.
            style.outline_style = crate::style::BorderStyle::from_str_loose(value)
                .filter(|s| *s != crate::style::BorderStyle::Hidden);
        }
        "outlineoffset" => style.outline_offset = parse_lp(value),
        "boxshadow" => {
            if is_valid_box_shadow_value(value) {
                style.box_shadow = Some(value.trim().to_string());
            }
        }
        "opacity" => {
            let t = value.trim();
            style.opacity = if let Some(pct) = t.strip_suffix('%') {
                parse_css_number(pct.trim()).map(|n| n / 100.0)
            } else {
                parse_css_number(t)
            };
        }
        "overflow" => {
            apply_overflow_shorthand(style, value);
        }
        "overflowx" => {
            style.overflow_x = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "overflowy" => {
            style.overflow_y = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "transform" => style.transform = Some(value.to_string()),
        "translate" => {
            if is_valid_translate_value(value) {
                style.translate = Some(value.trim().to_string());
            }
        }
        "scale" => {
            if is_valid_scale_value(value) {
                style.scale = Some(value.trim().to_string());
            }
        }
        "rotate" => {
            if is_valid_rotate_value(value) {
                style.rotate = Some(value.trim().to_string());
            }
        }
        "transformbox" => {
            if is_valid_transform_box_value(value) {
                style.transform_box = Some(value.trim().to_ascii_lowercase());
            }
        }
        "offset" => {
            if let Some(parts) = parse_offset_shorthand_value(value) {
                style.offset = Some(value.trim().to_string());
                if let Some(position) = parts.position {
                    style.offset_position = Some(position);
                }
                if let Some(path) = parts.path {
                    style.offset_path = Some(path);
                }
                if let Some(distance) = parts.distance {
                    style.offset_distance = Some(distance);
                }
                if let Some(rotate) = parts.rotate {
                    style.offset_rotate = Some(rotate);
                }
                if let Some(anchor) = parts.anchor {
                    style.offset_anchor = Some(anchor);
                }
            }
        }
        "offsetpath" => {
            if let Some(path) = parse_offset_path_value(value) {
                style.offset_path = Some(path);
            }
        }
        "offsetdistance" => {
            if is_valid_offset_distance_value(value) {
                style.offset_distance = Some(value.trim().to_string());
            }
        }
        "offsetrotate" => {
            if is_valid_offset_rotate_value(value) {
                style.offset_rotate = Some(value.trim().to_string());
            }
        }
        "offsetanchor" => {
            if is_valid_offset_anchor_value(value) {
                style.offset_anchor = Some(value.trim().to_string());
            }
        }
        "offsetposition" => {
            if is_valid_offset_position_value(value) {
                style.offset_position = Some(value.trim().to_string());
            }
        }
        "transformorigin" => {
            if is_valid_transform_origin_value(value) {
                style.transform_origin = Some(value.trim().to_string());
            }
        }
        "objectfit" => {
            use crate::style::ObjectFit;
            let from_token = |t: &str| -> Option<ObjectFit> {
                Some(match t.to_ascii_lowercase().as_str() {
                    "fill" => ObjectFit::Fill,
                    "contain" => ObjectFit::Contain,
                    "cover" => ObjectFit::Cover,
                    "none" => ObjectFit::None,
                    "scale-down" => ObjectFit::ScaleDown,
                    _ => return None,
                })
            };
            let tokens: Vec<String> = value
                .trim()
                .split_whitespace()
                .map(|t| t.to_ascii_lowercase())
                .collect();
            let parsed: Option<Vec<ObjectFit>> =
                tokens.iter().map(|t| from_token(t)).collect();
            match (tokens.len(), parsed) {
                (1, Some(fits)) => {
                    style.object_fit = fits.into_iter().next();
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "objectfit");
                }
                (2, Some(mut fits)) if fits[0] != fits[1] => {
                    if fits.contains(&ObjectFit::ScaleDown) {
                        let other = if fits[0] == ObjectFit::ScaleDown {
                            fits.remove(1)
                        } else {
                            fits.remove(0)
                        };
                        if other == ObjectFit::Contain {
                            style.object_fit = Some(ObjectFit::ScaleDown);
                            style
                                .raw_css_decls
                                .retain(|k, _| norm_key(k) != "objectfit");
                        } else if other == ObjectFit::Cover {
                            style.object_fit = Some(other);
                            style.raw_css_decls.insert(
                                name.trim().to_string(),
                                "cover scale-down".to_string(),
                            );
                        } else {
                            // Only `contain`/`cover` pair with `scale-down`.
                            style.object_fit = None;
                            style
                                .raw_css_decls
                                .retain(|k, _| norm_key(k) != "objectfit");
                        }
                    } else {
                        style.object_fit = None;
                        style
                            .raw_css_decls
                            .retain(|k, _| norm_key(k) != "objectfit");
                    }
                }
                _ => {
                    style.object_fit = None;
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "objectfit");
                }
            }
        }
        "objectposition" => {
            if is_valid_object_position_value(value) {
                style.object_position = Some(value.trim().to_string());
            }
        }
        "imagerendering" => {
            style.image_rendering = crate::style::ImageRendering::from_css_str(value);
        }
        "filter" => {
            if is_valid_filter_list(value, true) {
                style.filter = Some(value.trim().to_string());
            }
        }
        "backdropfilter" => {
            if is_valid_filter_list(value, true) {
                style.backdrop_filter = Some(value.trim().to_string());
            }
        }
        "backgroundclip" => {
            style.background_clip = canonicalize_background_clip_list(value);
        }
        "backgroundorigin" => {
            style.background_origin = canonicalize_background_origin_list(value);
        }
        "borderimage" => {
            match parse_border_image_shorthand(value) {
                Some(parts) => {
                    if let Some(source) = &parts.source {
                        style.border_image_source = Some(source.clone());
                    }
                    if let Some(slice) = &parts.slice {
                        style.border_image_slice = Some(slice.clone());
                    }
                    if let Some(width) = &parts.width {
                        style.border_image_width = Some(width.clone());
                    }
                    if let Some(outset) = &parts.outset {
                        style.border_image_outset = Some(outset.clone());
                    }
                    if let Some(repeat) = &parts.repeat {
                        style.border_image_repeat = Some(repeat.clone());
                    }
                    style.border_image = Some(serialize_border_image_parts(&parts));
                }
                None => {
                    style.border_image = None;
                    style.border_image_source = None;
                    style.border_image_slice = None;
                    style.border_image_width = None;
                    style.border_image_outset = None;
                    style.border_image_repeat = None;
                }
            }
        }
        "borderimagesource" => {
            if is_valid_border_image_source_value(value) {
                style.border_image_source = Some(value.trim().to_string());
            } else {
                style.border_image_source = None;
            }
        }
        "borderimageslice" => {
            style.border_image_slice = canonicalize_border_image_slice(value);
        }
        "borderimagewidth" => {
            if is_valid_border_image_width_value(value) {
                style.border_image_width = Some(value.trim().to_string());
            } else {
                style.border_image_width = None;
            }
        }
        "borderimageoutset" => {
            if is_valid_border_image_outset_value(value) {
                style.border_image_outset = Some(value.trim().to_string());
            } else {
                style.border_image_outset = None;
            }
        }
        "borderimagerepeat" => {
            style.border_image_repeat = canonicalize_border_image_repeat(value);
        }
        "maskclip" => {
            style.mask_clip = canonicalize_mask_clip_list(value);
        }
        "maskorigin" => {
            style.mask_origin = canonicalize_mask_origin_list(value);
        }
        "maskmode" => {
            style.mask_mode = canonicalize_mask_mode_list(value);
        }
        "maskcomposite" => {
            style.mask_composite = canonicalize_mask_composite_list(value);
        }
        // Phase 8: editorial lists, counters, multi-column.
        "liststyle" => {
            match parse_list_style_shorthand(value) {
                Some(parts) => {
                    style.list_style_type = Some(parts.style_type.clone());
                    style.list_style_position = Some(parts.position);
                    style.list_style_image = Some(parts.image.clone());
                    style.list_style = Some(serialize_list_style_parts(
                        &parts.style_type,
                        parts.position,
                        &parts.image,
                    ));
                }
                None => {
                    style.list_style = None;
                    style.list_style_type = None;
                    style.list_style_position = None;
                    style.list_style_image = None;
                }
            }
        }
        "liststyletype" => {
            style.list_style_type = canonicalize_list_style_type(value);
        }
        "liststyleposition" => {
            style.list_style_position = crate::style::ListStylePosition::from_css_str(value);
        }
        "liststyleimage" => {
            style.list_style_image = canonicalize_list_style_image(value);
        }
        "counterreset" => {
            style.counter_reset = canonicalize_counter_list(value, true);
        }
        "counterincrement" => {
            style.counter_increment = canonicalize_counter_list(value, false);
        }
        "counterset" => {
            style.counter_set = canonicalize_counter_list(value, false);
        }
        "columns" => {
            match parse_columns_shorthand(value) {
                Some(parts) => {
                    style.columns = Some(parts.canonical.clone());
                    style.column_width = parts.width;
                    style.column_count = parts.count;
                }
                None => {
                    style.columns = None;
                    style.column_width = None;
                    style.column_count = None;
                }
            }
        }
        "columncount" => {
            style.column_count = canonicalize_column_count(value);
        }
        "columnwidth" => {
            style.column_width = parse_column_width_value(value);
        }
        "columnrule" => {
            match parse_column_rule_shorthand(value) {
                Some(parts) => {
                    style.column_rule_width = parts.width.clone();
                    style.column_rule_style = parts.style;
                    style.column_rule_color = None;
                    if let Some(color) = &parts.color {
                        apply_color_value(
                            &mut style.column_rule_color,
                            &mut style.raw_css_decls,
                            "column-rule-color",
                            color,
                        );
                    }
                    style.column_rule = Some(serialize_column_rule_parts(
                        parts.width.as_deref(),
                        parts.style,
                        parts.color.as_deref(),
                    ));
                }
                None => {
                    style.column_rule = None;
                    style.column_rule_width = None;
                    style.column_rule_style = None;
                    style.column_rule_color = None;
                }
            }
        }
        "columnrulewidth" => {
            style.column_rule_width = canonicalize_column_rule_width(value);
        }
        "columnrulestyle" => {
            style.column_rule_style = parse_column_rule_style(value);
        }
        "columnrulecolor" => {
            apply_color_value(
                &mut style.column_rule_color,
                &mut style.raw_css_decls,
                name,
                value,
            );
        }
        "columnspan" => {
            style.column_span = crate::style::ColumnSpan::from_css_str(value);
        }
        "mixblendmode" => {
            style.mix_blend_mode = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "isolation" => {
            style.isolation = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textstroke" => style.text_stroke = Some(value.to_string()),
        "textstrokewidth" => style.text_stroke_width = parse_lp(value),
        "textstrokecolor" => {
            apply_color_value(&mut style.text_stroke_color, &mut style.raw_css_decls, name, value);
        }
        "textshadow" => {
            if is_valid_text_shadow_value(value) {
                style.text_shadow = Some(value.trim().to_string());
            }
        }
        "clippath" => {
            if let Some(normalized) = parse_clip_path_value(value) {
                style.clip_path = Some(normalized);
            }
        }
        "mask" => {
            if let Some((canonical, first)) = parse_mask_shorthand(value) {
                style.mask = Some(canonical);
                if let Some(image) = first.image {
                    style.mask_image = Some(image);
                }
                if !first.position.is_empty() {
                    style.mask_position = Some(first.position.join(" "));
                }
                if !first.size.is_empty() {
                    style.mask_size = Some(first.size.join(" "));
                }
                if !first.repeat_tokens.is_empty() {
                    style.mask_repeat = Some(mask_repeat_canonical(&first.repeat_tokens));
                }
                // Phase 7: the shorthand resets the box/mode/composite
                // longhands, then applies the first layer's components.
                style.mask_origin = None;
                style.mask_clip = None;
                style.mask_mode = None;
                style.mask_composite = None;
                match first.boxes.as_slice() {
                    [only] if only == "no-clip" => {
                        style.mask_clip = Some("no-clip".to_string());
                    }
                    [only] => {
                        style.mask_origin = Some(only.clone());
                        style.mask_clip = Some(only.clone());
                    }
                    [origin, clip] => {
                        style.mask_origin = Some(origin.clone());
                        style.mask_clip = Some(clip.clone());
                    }
                    _ => {}
                }
                if let Some(mode) = first.mode {
                    style.mask_mode = Some(mode);
                }
                if let Some(composite) = first.composite {
                    style.mask_composite = Some(composite);
                }
            }
        }
        "maskimage" => style.mask_image = Some(value.to_string()),
        "masksize" => {
            if is_valid_background_size_value(value) {
                style.mask_size = Some(value.trim().to_string());
            }
        }
        "maskposition" => {
            if is_valid_mask_position_value(value) {
                style.mask_position = Some(value.trim().to_string());
            }
        }
        "animation" => style.animation = Some(value.to_string()),
        "animationname" => style.animation_name = Some(value.to_string()),
        "animationduration" => style.animation_duration = Some(value.to_string()),
        "animationtimingfunction" => style.animation_timing_function = Some(value.to_string()),
        "animationdelay" => style.animation_delay = Some(value.to_string()),
        "animationiterationcount" => style.animation_iteration_count = Some(value.to_string()),
        "animationdirection" => style.animation_direction = Some(value.to_string()),
        "animationfillmode" => style.animation_fill_mode = Some(value.to_string()),
        "animationplaystate" => style.animation_play_state = Some(value.to_string()),
        "animationcomposition" => style.animation_composition = Some(value.to_string()),
        "gridtemplatecolumns" => {
            if is_valid_grid_track_list(value) {
                style.grid_template_columns = Some(value.trim().to_string());
            }
        }
        "gridtemplaterows" => {
            if is_valid_grid_track_list(value) {
                style.grid_template_rows = Some(value.trim().to_string());
            }
        }
        "gridtemplate" => {
            match parse_grid_shorthand_value(value, false) {
                Some(exp) => apply_grid_expansion(style, exp, false),
                None => {
                    style.grid_template_rows = None;
                    style.grid_template_columns = None;
                    style.grid_template_areas = None;
                }
            }
            style
                .raw_css_decls
                .retain(|k, _| norm_key(k) != "gridtemplate");
        }
        "grid" => {
            match parse_grid_shorthand_value(value, true) {
                Some(exp) => apply_grid_expansion(style, exp, true),
                None => {
                    style.grid_template_rows = None;
                    style.grid_template_columns = None;
                    style.grid_template_areas = None;
                    style.grid_auto_rows = None;
                    style.grid_auto_columns = None;
                    style.grid_auto_flow = None;
                }
            }
            style.raw_css_decls.retain(|k, _| norm_key(k) != "grid");
        }
        "gridcolumn" => style.grid_column = Some(value.to_string()),
        "gridrow" => style.grid_row = Some(value.to_string()),
        "gridcolumnstart" => style.grid_column_start = Some(parse_grid_placement(value)),
        "gridcolumnend" => style.grid_column_end = Some(parse_grid_placement(value)),
        "gridrowstart" => style.grid_row_start = Some(parse_grid_placement(value)),
        "gridrowend" => style.grid_row_end = Some(parse_grid_placement(value)),
        "gridautocolumns" => {
            style.grid_auto_columns = if is_valid_grid_auto_track_list(value) {
                Some(value.trim().to_string())
            } else {
                None
            };
        }
        "gridautorows" => {
            style.grid_auto_rows = if is_valid_grid_auto_track_list(value) {
                Some(value.trim().to_string())
            } else {
                None
            };
        }
        "gridautoflow" => {
            style.grid_auto_flow = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "justifyitems" => apply_align_value(
            &mut style.justify_items,
            &mut style.raw_css_decls,
            name,
            value,
            &["normal", "self-start", "self-end", "flow-start", "flow-end", "left", "right"],
            |t| serde_json::from_value(serde_json::json!(t)).ok(),
        ),
        "justifyself" => apply_align_value(
            &mut style.justify_self,
            &mut style.raw_css_decls,
            name,
            value,
            &["normal", "self-start", "self-end", "flow-start", "flow-end", "left", "right"],
            |t| serde_json::from_value(serde_json::json!(t)).ok(),
        ),
        "gridtemplateareas" => {
            style.grid_template_areas = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "gridarea" => style.grid_area = Some(value.to_string()),
        "bordertopstyle" => {
            style.border_top_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "borderrightstyle" => {
            style.border_right_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "borderbottomstyle" => {
            style.border_bottom_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "borderleftstyle" => {
            style.border_left_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "font" => {
            if crate::css_math::contains_var_fn(value) {
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else if !apply_font_shorthand(style, name, value) {
                style.font_style = None;
                style.font_weight = None;
                style.font_stretch = None;
                style.font_size = None;
                style.line_height = None;
                style.font_family = None;
                style.font_variant_caps = None;
                style.font_variant_ligatures = None;
                style.font_variant_numeric = None;
                style.font_kerning = None;
                style.font_variation_settings = None;
                style.font_feature_settings = None;
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "font");
            }
        }
        "fontstretch" => {
            if crate::css_math::contains_var_fn(value) {
                style.font_stretch = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.font_stretch = crate::style::FontStretch::from_css_str(value);
                if style.font_stretch.is_some()
                    && crate::css_math::contains_deferred_css_fn(value)
                {
                    // Evaluated in the computed pass (parent-font `em` base).
                    style
                        .raw_css_decls
                        .insert(name.trim().to_string(), value.trim().to_string());
                } else {
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "fontstretch");
                }
            }
        }
        "fontkerning" => {
            if crate::css_math::contains_var_fn(value) {
                style.font_kerning = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.font_kerning = crate::style::FontKerning::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "fontkerning");
            }
        }
        "fontvariantcaps" => {
            if crate::css_math::contains_var_fn(value) {
                style.font_variant_caps = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.font_variant_caps = crate::style::FontVariantCaps::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "fontvariantcaps");
            }
        }
        "fontvariantligatures" => {
            if crate::css_math::contains_var_fn(value) {
                style.font_variant_ligatures = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.font_variant_ligatures =
                    crate::style::FontVariantLigatures::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "fontvariantligatures");
            }
        }
        "fontvariationsettings" => {
            if crate::css_math::contains_var_fn(value) {
                style.font_variation_settings = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.font_variation_settings = canonical_font_variation_settings(value);
                if style.font_variation_settings.is_some()
                    && crate::css_math::contains_deferred_css_fn(value)
                {
                    style
                        .raw_css_decls
                        .insert(name.trim().to_string(), value.trim().to_string());
                } else {
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "fontvariationsettings");
                }
            }
        }
        "fontvariant" => {
            if crate::css_math::contains_var_fn(value) {
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else if !apply_font_variant_shorthand(style, value) {
                style.font_variant_ligatures = None;
                style.font_variant_caps = None;
                style.font_variant_numeric = None;
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "fontvariant");
            } else {
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "fontvariant");
            }
        }
        "textindent" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_indent = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_indent = crate::style::TextIndent::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textindent");
            }
        }
        "textalignlast" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_align_last = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_align_last = crate::style::TextAlignLast::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textalignlast");
            }
        }
        "tabsize" => {
            if crate::css_math::contains_var_fn(value) {
                style.tab_size = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.tab_size = crate::style::TabSize::from_css_str(value);
                if style.tab_size.is_none()
                    && crate::css_math::contains_deferred_css_fn(value)
                    && !value.contains('%')
                {
                    // Unevaluated math (`sign()`/container units): defer
                    // verbatim; the computed pass evaluates what it can.
                    style
                        .raw_css_decls
                        .insert(name.trim().to_string(), value.trim().to_string());
                } else {
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "tabsize");
                }
            }
        }
        "textdecorationline" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_decoration_line = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_decoration_line =
                    crate::style::TextDecorationLine::from_css_str(value);
                style.text_decoration = style
                    .text_decoration_line
                    .map(|l| l.to_text_decoration());
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textdecorationline");
            }
        }
        "textunderlineoffset" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_underline_offset = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_underline_offset =
                    crate::style::TextUnderlineOffset::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textunderlineoffset");
            }
        }
        "textunderlineposition" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_underline_position = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_underline_position =
                    crate::style::TextUnderlinePosition::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textunderlineposition");
            }
        }
        "textdecorationskipink" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_decoration_skip_ink = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_decoration_skip_ink =
                    crate::style::TextDecorationSkipInk::from_css_str(value);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textdecorationskipink");
            }
        }
        "textwrapmode" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_wrap_mode = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_wrap_mode = crate::style::TextWrapMode::from_css_str(value);
                if style.text_wrap_mode.is_some() {
                    sync_text_wrap_longhands(style);
                    sync_white_space_from_longhands(style);
                }
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textwrapmode");
            }
        }
        "textwrapstyle" => {
            if crate::css_math::contains_var_fn(value) {
                style.text_wrap_style = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.text_wrap_style = crate::style::TextWrapStyle::from_css_str(value);
                if style.text_wrap_style.is_some() {
                    sync_text_wrap_longhands(style);
                }
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textwrapstyle");
            }
        }
        "whitespacecollapse" => {
            if crate::css_math::contains_var_fn(value) {
                style.white_space_collapse = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), value.trim().to_string());
            } else {
                style.white_space_collapse =
                    crate::style::WhiteSpaceCollapse::from_css_str(value);
                if style.white_space_collapse.is_some() {
                    sync_white_space_from_longhands(style);
                }
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "whitespacecollapse");
            }
        }
        "webkittextfillcolor" => {
            apply_color_value(
                &mut style.webkit_text_fill_color,
                &mut style.raw_css_decls,
                name,
                value,
            );
        }
        "fontvariantnumeric" => {
            style.font_variant_numeric = crate::style::FontVariantNumeric::from_css_str(value);
        }
        "fontfeaturesettings" => {
            style.font_feature_settings = canonical_font_feature_settings(value);
        }
        "texttransform" => {
            style.text_transform = crate::style::TextTransform::from_css_str(value);
        }
        "whitespace" => {
            style.white_space = serde_json::from_value(serde_json::json!(value)).ok();
            // Keep the collapse/mode longhands in sync (bidirectional).
            use crate::style::{TextWrapMode, WhiteSpace, WhiteSpaceCollapse};
            match style.white_space {
                Some(WhiteSpace::Normal) => {
                    style.white_space_collapse = Some(WhiteSpaceCollapse::Collapse);
                    style.text_wrap_mode = Some(TextWrapMode::Wrap);
                }
                Some(WhiteSpace::Nowrap) => {
                    style.white_space_collapse = Some(WhiteSpaceCollapse::Collapse);
                    style.text_wrap_mode = Some(TextWrapMode::Nowrap);
                }
                Some(WhiteSpace::Pre) => {
                    style.white_space_collapse = Some(WhiteSpaceCollapse::Preserve);
                    style.text_wrap_mode = Some(TextWrapMode::Nowrap);
                }
                Some(WhiteSpace::PreWrap) => {
                    style.white_space_collapse = Some(WhiteSpaceCollapse::Preserve);
                    style.text_wrap_mode = Some(TextWrapMode::Wrap);
                }
                Some(WhiteSpace::PreLine) => {
                    style.white_space_collapse = Some(WhiteSpaceCollapse::PreserveBreaks);
                    style.text_wrap_mode = Some(TextWrapMode::Wrap);
                }
                None => {
                    style.white_space_collapse = None;
                    style.text_wrap_mode = None;
                }
            }
        }
        "textwrap" => {
            // Two-keyword form: one wrap-mode (`wrap`/`nowrap`) plus one
            // white-space style (`auto`/`balance`/`pretty`/`stable`), in
            // either order. Pairs that serialize as two keywords
            // (`nowrap balance`) keep the `nowrap` rendering behavior.
            let tokens: Vec<String> = value
                .trim()
                .split_whitespace()
                .map(|t| t.to_ascii_lowercase())
                .collect();
            let mut mode: Option<&str> = None;
            let mut style_kw: Option<&str> = None;
            let mut valid = !tokens.is_empty() && tokens.len() <= 2;
            for tok in &tokens {
                match tok.as_str() {
                    "wrap" | "nowrap" if mode.is_none() => mode = Some(tok.as_str()),
                    "auto" | "balance" | "pretty" | "stable" if style_kw.is_none() => {
                        style_kw = Some(tok.as_str())
                    }
                    _ => valid = false,
                }
            }
            style.text_wrap = if valid {
                use crate::style::TextWrap;
                Some(match (mode, style_kw) {
                    (Some("nowrap"), _) => TextWrap::Nowrap,
                    (_, Some("balance")) => TextWrap::Balance,
                    (_, Some("pretty")) => TextWrap::Pretty,
                    (_, Some("stable")) => TextWrap::Stable,
                    _ => TextWrap::Wrap,
                })
            } else {
                None
            };
            // Keep the mode/style longhands in sync (bidirectional).
            if valid {
                use crate::style::{TextWrapMode, TextWrapStyle};
                style.text_wrap_mode = Some(match mode {
                    Some("nowrap") => TextWrapMode::Nowrap,
                    _ => TextWrapMode::Wrap,
                });
                style.text_wrap_style = Some(match style_kw {
                    Some("balance") => TextWrapStyle::Balance,
                    Some("pretty") => TextWrapStyle::Pretty,
                    Some("stable") => TextWrapStyle::Stable,
                    _ => TextWrapStyle::Auto,
                });
                sync_white_space_from_longhands(style);
            } else {
                style.text_wrap_mode = None;
                style.text_wrap_style = None;
            }
            if valid {
                // Canonical serialization: `nowrap` pairs keep both
                // keywords; `wrap` pairs collapse to the style keyword.
                let canonical = match (mode, style_kw) {
                    (Some("nowrap"), Some(s)) if s != "auto" => format!("nowrap {s}"),
                    (Some("nowrap"), _) => "nowrap".to_string(),
                    (_, Some("balance")) => "balance".to_string(),
                    (_, Some("pretty")) => "pretty".to_string(),
                    (_, Some("stable")) => "stable".to_string(),
                    _ => "wrap".to_string(),
                };
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), canonical);
            } else {
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textwrap");
            }
        }
        "textoverflow" => {
            style.text_overflow = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "lineclamp" => {
            // Grammar: `none`, or up to one each of integer >= 1,
            // `auto`, ellipsis (`ellipsis`/`no-ellipsis`/string), and
            // `-webkit-legacy` (which cannot stand alone).
            let tokens = split_css_tokens(value.trim());
            let mut int_val: Option<usize> = None;
            let mut seen_auto = false;
            let mut seen_ellipsis = false;
            let mut seen_legacy = false;
            let mut invalid = tokens.is_empty();
            for tok in &tokens {
                let low = tok.to_ascii_lowercase();
                if low == "none" {
                    if tokens.len() != 1 {
                        invalid = true;
                    }
                } else if low == "auto" {
                    if seen_auto {
                        invalid = true;
                    }
                    seen_auto = true;
                } else if low == "ellipsis" || low == "no-ellipsis" {
                    if seen_ellipsis {
                        invalid = true;
                    }
                    seen_ellipsis = true;
                } else if low == "-webkit-legacy" {
                    if seen_legacy {
                        invalid = true;
                    }
                    seen_legacy = true;
                } else if tok.starts_with('"') || tok.starts_with('\'') {
                    if seen_ellipsis {
                        invalid = true;
                    }
                    seen_ellipsis = true;
                } else if let Ok(n) = tok.parse::<i64>() {
                    if n < 1 || int_val.is_some() {
                        invalid = true;
                    }
                    int_val = Some(n.max(0) as usize);
                } else {
                    invalid = true;
                }
            }
            if seen_legacy && int_val.is_none() && !seen_auto && !seen_ellipsis {
                invalid = true;
            }
            let is_none_kw = tokens.len() == 1 && tokens[0].eq_ignore_ascii_case("none");
            if invalid {
                style.line_clamp = None;
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "lineclamp");
            } else {
                style.line_clamp = int_val;
                if is_none_kw || tokens.len() > 1 || int_val.is_none() {
                    style
                        .raw_css_decls
                        .insert(name.trim().to_string(), value.trim().to_string());
                } else {
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "lineclamp");
                }
            }
        }
        "maxlines" => {
            style.max_lines = value.trim().parse::<usize>().ok();
        }
        "wordbreak" => {
            style.word_break = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "overflowwrap" => {
            style.overflow_wrap = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textdecorationstyle" => {
            style.text_decoration_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textdecorationcolor" => {
            apply_color_value(
                &mut style.text_decoration_color,
                &mut style.raw_css_decls,
                name,
                value,
            );
        }
        "textdecorationthickness" => {
            let t = value.trim().to_ascii_lowercase();
            if t == "auto" || t == "from-font" {
                style.text_decoration_thickness = None;
                style
                    .raw_css_decls
                    .insert(name.trim().to_string(), t);
            } else {
                // Negative lengths parse (clamped to 0 at computed time);
                // unitless numbers stay invalid.
                style.text_decoration_thickness = parse_lp_strict(value, true, false);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "textdecorationthickness");
            }
        }
        "baselineshift" => {
            let t = value.trim().to_ascii_lowercase();
            if matches!(t.as_str(), "sub" | "super" | "bottom" | "center" | "top") {
                style.baseline_shift = None;
                style.raw_css_decls.insert(name.trim().to_string(), t);
            } else {
                style.baseline_shift = parse_lp_strict(value, true, false);
                style
                    .raw_css_decls
                    .retain(|k, _| norm_key(k) != "baselineshift");
            }
        }
        "verticalalign" => {
            let low = value.trim().to_ascii_lowercase();
            let va_tokens = split_css_tokens(value.trim());
            if va_tokens.len() > 1 {
                // Multi-token form: `[first|last]? [align]? [shift]?` where
                // shift is a length/percentage or `sub`/`super`/`baseline`.
                let align_kws = [
                    "baseline",
                    "alphabetic",
                    "ideographic",
                    "middle",
                    "central",
                    "mathematical",
                    "text-top",
                    "text-bottom",
                    "top",
                    "bottom",
                    "center",
                ];
                let mut first_last: Option<String> = None;
                let mut align: Option<String> = None;
                let mut shift: Option<String> = None;
                let mut va_valid = true;
                for tok in &va_tokens {
                    let t = tok.to_ascii_lowercase();
                    if t == "first" || t == "last" {
                        if first_last.is_some() {
                            va_valid = false;
                        }
                        first_last = Some(t);
                    } else if t == "sub" || t == "super" {
                        if shift.is_some() {
                            va_valid = false;
                        }
                        shift = Some(t);
                    } else if t == "baseline" {
                        if align.is_none() {
                            align = Some(t);
                        } else if shift.is_none() {
                            shift = Some(t);
                        } else {
                            va_valid = false;
                        }
                    } else if align_kws.contains(&t.as_str()) {
                        if align.is_none() {
                            align = Some(t);
                        } else {
                            va_valid = false;
                        }
                    } else if parse_lp_strict(tok, true, false).is_some() {
                        if shift.is_some() {
                            va_valid = false;
                        }
                        shift = Some(tok.trim().to_string());
                    } else {
                        va_valid = false;
                    }
                }
                if va_valid {
                    let shift_is_zero = shift.as_deref().is_some_and(|s| {
                        matches!(parse_lp_strict(s, true, false), Some(LengthPercentage::Points(0.0)))
                    });
                    let mut parts: Vec<String> = Vec::new();
                    if let Some(fl) = &first_last {
                        parts.push(fl.clone());
                    }
                    let align_kw = align.as_deref();
                    let shift_kw = shift.as_deref().filter(|_| !shift_is_zero);
                    if let Some(a) = align_kw {
                        if a != "baseline" {
                            parts.push(a.to_string());
                        }
                    }
                    if let Some(s) = shift_kw {
                        if s != "baseline" {
                            parts.push(s.to_string());
                        }
                    }
                    if parts.is_empty() {
                        parts.push("baseline".to_string());
                    }
                    style.vertical_align = None;
                    style.raw_css_decls.insert(
                        name.trim().to_string(),
                        parts.join(" "),
                    );
                } else {
                    style.vertical_align = None;
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "verticalalign");
                }
            } else if matches!(
                low.as_str(),
                "center" | "first" | "last" | "alphabetic" | "ideographic"
            ) {
                // Inline-layout keywords with no enum form; record verbatim.
                style.vertical_align = None;
                style.raw_css_decls.insert(name.trim().to_string(), low);
            } else if let Ok(v) = serde_json::from_value::<crate::style::VerticalAlign>(serde_json::json!(value)) {
                style.vertical_align = Some(v);
                style.raw_css_decls.retain(|k, _| norm_key(k) != "verticalalign");
            } else if let Some(lp) = parse_lp_strict(value, true, false) {
                if matches!(lp, LengthPercentage::Points(0.0)) {
                    // A zero length shift computes to `baseline`.
                    style.vertical_align = Some(crate::style::VerticalAlign::Baseline);
                    style
                        .raw_css_decls
                        .retain(|k, _| norm_key(k) != "verticalalign");
                } else {
                    // Length/percentage alignment has no enum form; record it
                    // verbatim (table cell alignment falls back to middle).
                    style.vertical_align = None;
                    style
                        .raw_css_decls
                        .insert(name.trim().to_string(), value.trim().to_string());
                }
            } else {
                style.vertical_align = None;
            }
        }
        "bordercollapse" => {
            style.border_collapse = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "borderspacing" => style.border_spacing = parse_lp(value),
        "tablelayout" => {
            style.table_layout = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "captionside" => {
            style.caption_side = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "emptycells" => {
            style.empty_cells = crate::style::EmptyCells::from_css_str(value);
        }
        "perspective" => {
            style.perspective = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "perspectiveorigin" => {
            if is_valid_perspective_origin_value(value) {
                style.perspective_origin = Some(value.trim().to_string());
            }
        }
        "backfacevisibility" => {
            style.backface_visibility = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "transformstyle" => {
            style.transform_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "maskrepeat" => {
            style.mask_repeat = canonicalize_repeat_list(value);
        }
        "masktype" => {
            style.mask_type = serde_json::from_value(serde_json::json!(value)).ok();
        }
        _ => {
            // Unknown / future CSS properties are ignored here; the
            // stylesheet engine + validator surface them with context.
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kebab_and_camel_case() {
        let s = parse_inline_style_str("display: flex; gap: 16px; color: #fff; fontSize: 24px").unwrap();
        assert_eq!(s.gap, Some(LengthPercentage::Points(16.0)));
        assert_eq!(s.color, Color::parse("#fff"));
        assert_eq!(s.font_size, Some(LengthPercentage::Points(24.0)));
    }

    #[test]
    fn parses_modern_color_syntax() {
        let s = parse_inline_style_str("color: rgb(255 0 0 / 0.5)").unwrap();
        let c = s.color.unwrap();
        assert!((c.r - 1.0).abs() < 0.01);
        assert!((c.a - 0.5).abs() < 0.01);
    }

    #[test]
    fn captures_css_wide_keywords_and_all() {
        use crate::style::CssWideKeyword;

        let s = parse_inline_style_str("color: INHERIT; background-color: revert-layer").unwrap();
        assert_eq!(s.color, None);
        assert_eq!(s.background_color, None);
        assert_eq!(s.css_keywords.get("color"), Some(&CssWideKeyword::Inherit));
        assert_eq!(
            s.css_keywords.get("backgroundcolor"),
            Some(&CssWideKeyword::RevertLayer)
        );

        // Later concrete declaration in the same block wins over keyword.
        let s = parse_inline_style_str("color: inherit; color: #ff0000").unwrap();
        assert_eq!(s.color, Color::parse("#ff0000"));
        assert!(s.css_keywords.is_empty());

        // Later keyword wins over earlier concrete declaration.
        let s = parse_inline_style_str("color: #ff0000; color: initial").unwrap();
        assert_eq!(s.color, None);
        assert_eq!(s.css_keywords.get("color"), Some(&CssWideKeyword::Initial));

        // `all` supersedes prior declarations in the block.
        let s = parse_inline_style_str("color: #ff0000; all: unset").unwrap();
        assert_eq!(s.color, None);
        assert_eq!(s.css_keywords.get("all"), Some(&CssWideKeyword::Unset));
        assert_eq!(s.css_keywords.len(), 1);
    }

    #[test]
    fn parses_block_contents_and_fixed_keywords() {
        use crate::style::{Display, Position};

        // CSS declaration strings (kebab-case values from stylesheets).
        let s = parse_inline_style_str(
            "display: block; position: fixed; right: 20px; bottom: 20px",
        )
        .unwrap();
        assert_eq!(s.display, Some(Display::Block));
        assert_eq!(s.position, Some(Position::Fixed));

        for (css, expected) in [
            ("display: flow-root", Display::FlowRoot),
            ("display: contents", Display::Contents),
            ("display: inline", Display::Inline),
            ("display: inline-block", Display::InlineBlock),
            ("display: inline-flex", Display::InlineFlex),
            ("display: inline-grid", Display::InlineGrid),
            ("display: list-item", Display::ListItem),
            ("display: table", Display::Table),
            ("display: inline-table", Display::InlineTable),
            ("display: table-row", Display::TableRow),
            ("display: table-cell", Display::TableCell),
            ("display: table-caption", Display::TableCaption),
            ("display: run-in", Display::RunIn),
            ("display: ruby", Display::Ruby),
        ] {
            let s = parse_inline_style_str(css).unwrap();
            assert_eq!(s.display, Some(expected), "{css}");
        }
        for (css, expected) in [
            ("position: static", Position::Static),
            ("position: sticky", Position::Sticky),
        ] {
            let s = parse_inline_style_str(css).unwrap();
            assert_eq!(s.position, Some(expected), "{css}");
        }

        // JSON object form (camelCase aliases accepted for the two-word values).
        let style: Style = serde_json::from_value(serde_json::json!({
            "display": "flowRoot", "position": "sticky"
        }))
        .unwrap();
        assert_eq!(style.display, Some(Display::FlowRoot));
        assert_eq!(style.position, Some(Position::Sticky));
        let style: Style = serde_json::from_value(serde_json::json!({
            "display": "inlineBlock", "position": "fixed"
        }))
        .unwrap();
        assert_eq!(style.display, Some(Display::InlineBlock));
        assert_eq!(style.position, Some(Position::Fixed));

        // Serialization round-trips to kebab-case CSS spellings.
        let v = serde_json::to_value(Style {
            display: Some(Display::InlineBlock),
            position: Some(Position::Fixed),
            ..Default::default()
        })
        .unwrap();
        assert_eq!(v["display"], "inline-block");
        assert_eq!(v["position"], "fixed");
    }

    #[test]
    fn sizing_keywords_and_strict_lengths() {
        let s = parse_inline_style_str("width: min-content; max-width: none; height: fit-content(10px)").unwrap();
        assert_eq!(s.width, None);
        assert_eq!(s.raw_css_decls.get("width").map(|v| v.as_str()), Some("min-content"));
        assert_eq!(s.raw_css_decls.get("max-width").map(|v| v.as_str()), Some("none"));
        assert_eq!(s.raw_css_decls.get("height").map(|v| v.as_str()), Some("fit-content(10px)"));

        // JSON numeric widths are unaffected (serde path, not this parser).
        let style: Style = serde_json::from_value(serde_json::json!({ "width": 60 })).unwrap();
        assert_eq!(style.width, Some(LengthPercentageAuto::Points(60.0)));

        for css in ["width: -10px", "width: -20%", "width: 60", "height: -0.5em", "max-width: auto", "flex-basis: -1px"] {
            let s = parse_inline_style_str(css).unwrap();
            assert!(s.is_empty(), "{css} should be rejected, got {s:?}");
        }

        let s = parse_inline_style_str("width: 0; flex-basis: stretch(10px)").unwrap();
        assert_eq!(s.width, Some(LengthPercentageAuto::Points(0.0)));
        assert_eq!(s.raw_css_decls.get("flex-basis").map(|v| v.as_str()), Some("stretch(10px)"));
    }

    #[test]
    fn gap_normal_and_two_value_forms() {
        let s = parse_inline_style_str("row-gap: normal").unwrap();
        assert_eq!(s.row_gap, None);
        assert_eq!(s.raw_css_decls.get("row-gap").map(|v| v.as_str()), Some("normal"));

        let s = parse_inline_style_str("gap: normal 10px").unwrap();
        assert_eq!(s.raw_css_decls.get("gap").map(|v| v.as_str()), Some("normal 10px"));

        let s = parse_inline_style_str("gap: 10px 20%").unwrap();
        assert_eq!(s.row_gap, Some(LengthPercentage::Points(10.0)));
        assert_eq!(s.column_gap, Some(LengthPercentage::Percent(0.2)));

        for css in ["gap: -10px", "column-gap: -1px", "column-gap: 10"] {
            let s = parse_inline_style_str(css).unwrap();
            assert!(s.is_empty(), "{css} should be rejected, got {s:?}");
        }
    }

    #[test]
    fn phase6_font_shorthand_decomposes_and_resets() {
        let s = parse_inline_style_str(
            "font: italic small-caps bold condensed 12px/1.5 \"My Font\", serif",
        )
        .unwrap();
        assert_eq!(s.font_style, Some(crate::style::FontStyle::Italic));
        assert_eq!(
            s.font_variant_caps,
            Some(crate::style::FontVariantCaps::SmallCaps)
        );
        assert_eq!(
            s.font_weight,
            Some(crate::style::FontWeight::Named(
                crate::style::FontWeightName::Bold
            ))
        );
        assert_eq!(
            s.font_stretch,
            Some(crate::style::FontStretch::Percent(75.0))
        );
        assert_eq!(s.font_size, Some(LengthPercentage::Points(12.0)));
        assert_eq!(s.line_height, Some(LengthPercentage::Points(1.5)));
        assert_eq!(s.font_family.as_deref(), Some("My Font, serif"));
        // Omitted sub-properties reset to initial (not left unset).
        assert_eq!(
            s.font_variant_ligatures,
            Some(crate::style::FontVariantLigatures::Normal)
        );
        assert_eq!(s.font_kerning, Some(crate::style::FontKerning::Normal));

        // A shorthand after a longhand resets that longhand to initial.
        let s = parse_inline_style_str("font-style: italic; font-weight: 700; font: 16px serif")
            .unwrap();
        assert_eq!(s.font_style, Some(crate::style::FontStyle::Normal));
        assert_eq!(
            s.font_weight,
            Some(crate::style::FontWeight::Numeric(400))
        );
        assert_eq!(
            s.font_stretch,
            Some(crate::style::FontStretch::NORMAL)
        );

        // WPT font-invalid forms stay rejected.
        for bad in [
            "menu icon",
            "italic oblique xx-small serif",
            "small-caps small-caps medium/normal sans-serif",
            "bold bolder xx-large/1.2 cursive",
            "italic small-caps lighter condensed smaller",
            "italic titling-caps medium serif",
            "100% larger / 2 fantasy",
        ] {
            let s = parse_inline_style_str(&format!("font: {bad}")).unwrap();
            assert_eq!(s.font_size, None, "{bad}");
            assert_eq!(s.font_family, None, "{bad}");
        }
    }

    #[test]
    fn phase6_font_variation_settings_canonicalizes() {
        let s = parse_inline_style_str("font-variation-settings: \"wght\" 700, \"wdth\" 110")
            .unwrap();
        assert_eq!(
            s.font_variation_settings.as_deref(),
            Some("\"wdth\" 110, \"wght\" 700")
        );
        // Duplicate tags keep the last value.
        let s = parse_inline_style_str("font-variation-settings: \"wght\" 700, \"wght\" 500")
            .unwrap();
        assert_eq!(s.font_variation_settings.as_deref(), Some("\"wght\" 500"));
        let s = parse_inline_style_str("font-variation-settings: normal").unwrap();
        assert_eq!(s.font_variation_settings.as_deref(), Some("normal"));
        for bad in ["700", "\"wgt\" 700", "\"wght\"", "'wght' 100px", "'wght' 42%"] {
            let s = parse_inline_style_str(&format!("font-variation-settings: {bad}")).unwrap();
            assert_eq!(s.font_variation_settings, None, "{bad}");
        }
    }

    #[test]
    fn phase6_text_decoration_line_multi_flags_and_sync() {
        let s = parse_inline_style_str("text-decoration-line: underline overline blink").unwrap();
        let line = s.text_decoration_line.expect("line recorded");
        assert!(line.has(crate::style::TextDecorationLine::UNDERLINE));
        assert!(line.has(crate::style::TextDecorationLine::OVERLINE));
        assert!(line.has(crate::style::TextDecorationLine::BLINK));
        assert_eq!(line.as_css_str(), "underline overline blink");
        assert_eq!(
            s.text_decoration,
            Some(crate::style::TextDecoration::Underline)
        );
        // The shorthand sets the same multi-flag longhand.
        let s = parse_inline_style_str("text-decoration: overline underline").unwrap();
        assert_eq!(
            s.text_decoration_line.map(|l| l.as_css_str()),
            Some("underline overline".to_string())
        );
        for bad in [
            "underline underline",
            "none underline",
            "spelling-error overline",
            "linethrough",
        ] {
            let s = parse_inline_style_str(&format!("text-decoration-line: {bad}")).unwrap();
            assert_eq!(s.text_decoration_line, None, "{bad}");
        }
    }

    #[test]
    fn phase6_variant_shorthand_and_wrap_longhand_sync() {
        let s = parse_inline_style_str("font-variant: small-caps tabular-nums").unwrap();
        assert_eq!(
            s.font_variant_caps,
            Some(crate::style::FontVariantCaps::SmallCaps)
        );
        assert_eq!(
            s.font_variant_numeric,
            Some(crate::style::FontVariantNumeric::TabularNums)
        );
        let s = parse_inline_style_str("font-variant: none").unwrap();
        assert_eq!(
            s.font_variant_ligatures,
            Some(crate::style::FontVariantLigatures::NoneAll)
        );

        let s = parse_inline_style_str("text-wrap-mode: nowrap").unwrap();
        assert_eq!(
            s.text_wrap_mode,
            Some(crate::style::TextWrapMode::Nowrap)
        );
        assert_eq!(s.text_wrap, Some(crate::style::TextWrap::Nowrap));

        let s = parse_inline_style_str("white-space-collapse: preserve").unwrap();
        assert_eq!(
            s.white_space_collapse,
            Some(crate::style::WhiteSpaceCollapse::Preserve)
        );
        assert_eq!(s.white_space, Some(crate::style::WhiteSpace::PreWrap));

        let s = parse_inline_style_str("white-space: pre").unwrap();
        assert_eq!(
            s.white_space_collapse,
            Some(crate::style::WhiteSpaceCollapse::Preserve)
        );
        assert_eq!(
            s.text_wrap_mode,
            Some(crate::style::TextWrapMode::Nowrap)
        );
    }

    #[test]
    fn phase6_tab_size_and_text_indent_parse() {
        let s = parse_inline_style_str("tab-size: 4").unwrap();
        assert_eq!(s.tab_size, Some(crate::style::TabSize::Number(4.0)));
        let s = parse_inline_style_str("tab-size: 10px").unwrap();
        assert_eq!(
            s.tab_size,
            Some(crate::style::TabSize::Length(LengthPercentage::Points(10.0)))
        );
        for bad in ["tab-size: -1", "tab-size: 30%", "text-indent: hanging", "text-indent: 10"] {
            let s = parse_inline_style_str(bad).unwrap();
            assert!(s.tab_size.is_none() && s.text_indent.is_none(), "{bad}");
        }
        let s = parse_inline_style_str("text-indent: 10px hanging each-line").unwrap();
        let ti = s.text_indent.expect("indent recorded");
        assert!(ti.hanging && ti.each_line);
        assert_eq!(ti.as_css_str(), "10px hanging each-line");
    }

    #[test]
    fn numeric_font_weight_opacity_and_text_wrap() {
        let s = parse_inline_style_str("font-weight: 600; opacity: 50%; text-wrap: wrap balance").unwrap();
        assert_eq!(s.font_weight, Some(crate::style::FontWeight::Numeric(600)));
        assert_eq!(s.opacity, Some(0.5));
        assert_eq!(s.text_wrap, Some(crate::style::TextWrap::Balance));

        let s = parse_inline_style_str("text-wrap: stable").unwrap();
        assert_eq!(s.text_wrap, Some(crate::style::TextWrap::Stable));

        let s = parse_inline_style_str("font-weight: 1623; text-wrap: wrap nowrap").unwrap();
        assert_eq!(s.font_weight, None);
        assert_eq!(s.text_wrap, None);
    }

    #[test]
    fn phase3_typography_validation() {
        // font-family: quoted names keep quotes only when needed.
        let s = parse_inline_style_str("font-family: \"21st Century\", fantasy").unwrap();
        assert_eq!(s.font_family.as_deref(), Some("\"21st Century\", fantasy"));
        let s = parse_inline_style_str("font-family: \"New Century Schoolbook\", serif").unwrap();
        assert_eq!(s.font_family.as_deref(), Some("New Century Schoolbook, serif"));
        let s = parse_inline_style_str("font-family: \"inherit\", \"serif\"").unwrap();
        assert_eq!(s.font_family.as_deref(), Some("\"inherit\", \"serif\""));
        for bad in [
            "font-family: FirstName, inherit, LastName",
            "font-family: default, FirstName",
            "font-family: 123px",
            "font-family: cursive serif",
        ] {
            let s = parse_inline_style_str(bad).unwrap();
            assert_eq!(s.font_family, None, "{bad}");
        }
        // font-style oblique angles.
        let s = parse_inline_style_str("font-style: oblique 14deg").unwrap();
        assert_eq!(s.font_style, Some(crate::style::FontStyle::Oblique(Some(14.0))));
        let s = parse_inline_style_str("font-style: oblique -100deg").unwrap();
        assert_eq!(s.font_style, Some(crate::style::FontStyle::Oblique(Some(-90.0))));
        let s = parse_inline_style_str("font-style: oblique").unwrap();
        assert_eq!(s.font_style, Some(crate::style::FontStyle::Oblique(None)));
        // Serde compatibility: bare "oblique" round-trips.
        assert_eq!(
            serde_json::to_value(crate::style::FontStyle::Oblique(None)).unwrap(),
            serde_json::json!("oblique")
        );
        // font-feature-settings canonicalization + rejection.
        let s = parse_inline_style_str("font-feature-settings: \"tnum\", \"hist\"").unwrap();
        assert_eq!(s.font_feature_settings.as_deref(), Some("\"hist\", \"tnum\""));
        let s = parse_inline_style_str("font-feature-settings: \"dlig\", \"smcp\", \"dlig\" 0").unwrap();
        assert_eq!(s.font_feature_settings.as_deref(), Some("\"dlig\" 0, \"smcp\""));
        for bad in [
            "font-feature-settings: \"aaaa\" 1.5",
            "font-feature-settings: dlig",
            "font-feature-settings: \"aaaa\",",
            "font-feature-settings: normal \"dlig\"",
            "font-feature-settings: \"aaaaa\"",
        ] {
            let s = parse_inline_style_str(bad).unwrap();
            assert_eq!(s.font_feature_settings, None, "{bad}");
        }
        // font-variant-numeric multi-keyword + conflicts.
        let s = parse_inline_style_str("font-variant-numeric: oldstyle-nums tabular-nums diagonal-fractions").unwrap();
        assert_eq!(s.font_variant_numeric.map(|f| f.as_css_str()).as_deref(),
            Some("oldstyle-nums tabular-nums diagonal-fractions"));
        assert_eq!(s.font_variant_numeric.unwrap().tags(), vec!["onum", "tnum", "frac"]);
        let s = parse_inline_style_str("font-variant-numeric: lining-nums oldstyle-nums").unwrap();
        assert_eq!(s.font_variant_numeric, None);
        let s = parse_inline_style_str("font-variant-numeric: tabular-nums proportional-nums").unwrap();
        assert_eq!(s.font_variant_numeric, None);
        // Single-keyword JSON serde stays compatible.
        assert_eq!(
            serde_json::to_value(crate::style::FontVariantNumeric::TabularNums).unwrap(),
            serde_json::json!("tabular-nums")
        );
        // font-size keywords.
        let s = parse_inline_style_str("font-size: xx-large").unwrap();
        assert_eq!(s.font_size, Some(LengthPercentage::Points(32.0)));
        let s = parse_inline_style_str("font-size: larger").unwrap();
        assert!(matches!(s.font_size, Some(LengthPercentage::Relative(_))));
        // Relative font-weight steps + calc clamping bounds.
        assert_eq!(
            crate::style::FontWeight::Named(crate::style::FontWeightName::Bolder).resolve_relative(400),
            700
        );
        assert_eq!(
            crate::style::FontWeight::Named(crate::style::FontWeightName::Lighter).resolve_relative(700),
            300
        );
        assert_eq!(crate::style::FontWeight::clamp_numeric(0.0), 1);
        assert_eq!(crate::style::FontWeight::clamp_numeric(1300.0), 1000);
        // line-clamp minimum.
        let s = parse_inline_style_str("line-clamp: 0").unwrap();
        assert_eq!(s.line_clamp, None);
        let s = parse_inline_style_str("line-clamp: 3").unwrap();
        assert_eq!(s.line_clamp, Some(3));
        // content strictness.
        let s = parse_inline_style_str("content: foo").unwrap();
        assert_eq!(s.content, None);
        let s = parse_inline_style_str("content: counter(foo, none)").unwrap();
        assert_eq!(s.content, None);
        let s = parse_inline_style_str("content: \"hi\" counter(cnt)").unwrap();
        assert!(s.content.is_some());
        // text-decoration shorthand decomposition.
        let s = parse_inline_style_str("text-decoration: underline overline dashed rgb(0, 255, 0)").unwrap();
        assert_eq!(s.text_decoration, Some(crate::style::TextDecoration::Underline));
        assert_eq!(s.text_decoration_style, Some(crate::style::TextDecorationStyle::Dashed));
        assert_eq!(s.text_decoration_color, Color::parse("rgb(0, 255, 0)"));
        let s = parse_inline_style_str("text-decoration: underline red from-font").unwrap();
        assert_eq!(s.raw_css_decls.get("text-decoration").map(|v| v.as_str()),
            Some("underline from-font rgba(255, 0, 0, 1.00)"));
        // vertical-align / baseline-shift lengths.
        let s = parse_inline_style_str("vertical-align: 10px").unwrap();
        assert_eq!(s.raw_css_decls.get("vertical-align").map(|v| v.as_str()), Some("10px"));
        let s = parse_inline_style_str("baseline-shift: 5").unwrap();
        assert_eq!(s.baseline_shift, None);
        let s = parse_inline_style_str("baseline-shift: calc(10px + 2px)").unwrap();
        // Inline calc() defers to a raw declaration for the computed pass.
        assert!(s.baseline_shift.is_some() || s.raw_css_decls.contains_key("baseline-shift"));
    }

    #[test]
    fn alignment_keywords_distinguish_start_and_flex_start() {
        // Keywords without a typed variant are recorded verbatim as raw
        // declarations (`start`/`end` keep their typed flex aliases).
        let s = parse_inline_style_str("align-items: normal; justify-content: stretch; align-self: last baseline").unwrap();
        assert_eq!(s.align_items, None);
        assert_eq!(s.raw_css_decls.get("align-items").map(|v| v.as_str()), Some("normal"));
        assert_eq!(s.justify_content, None);
        assert_eq!(s.raw_css_decls.get("justify-content").map(|v| v.as_str()), Some("stretch"));
        assert_eq!(s.align_self, None);
        assert_eq!(s.raw_css_decls.get("align-self").map(|v| v.as_str()), Some("last baseline"));

        let s = parse_inline_style_str("align-items: start; justify-items: left").unwrap();
        assert_eq!(s.align_items, Some(crate::style::AlignItems::FlexStart));
        assert_eq!(s.justify_items, None);
        assert_eq!(s.raw_css_decls.get("justify-items").map(|v| v.as_str()), Some("left"));

        let s = parse_inline_style_str("align-items: first baseline").unwrap();
        assert_eq!(s.align_items, Some(crate::style::AlignItems::Baseline));
    }

    #[test]
    fn skips_reactive_placeholders() {
        let s = parse_inline_style_str("color: ={{ myColor }}; width: 100px").unwrap();
        assert_eq!(s.color, None);
        assert_eq!(s.width, Some(LengthPercentageAuto::Points(100.0)));
    }

    #[test]
    fn parses_perspective_origin_and_webkit_text_stroke_aliases() {
        let s = parse_inline_style_str(
            "perspective-origin: 25% 75%; -webkit-text-stroke: 2px #ff0000; \
             -webkit-text-stroke-width: 3px; -webkit-text-stroke-color: #00ff00",
        )
        .unwrap();
        assert_eq!(s.perspective_origin.as_deref(), Some("25% 75%"));
        assert_eq!(s.text_stroke.as_deref(), Some("2px #ff0000"));
        assert_eq!(s.text_stroke_width, Some(LengthPercentage::Points(3.0)));
        assert_eq!(s.text_stroke_color, Color::parse("#00ff00"));

        // JSON object serde aliases for all three -webkit-text-stroke* names.
        let kebab: Style = serde_json::from_value(serde_json::json!({
            "-webkit-text-stroke": "1px #112233",
            "-webkit-text-stroke-width": "4px",
            "-webkit-text-stroke-color": "#445566"
        }))
        .unwrap();
        assert_eq!(kebab.text_stroke.as_deref(), Some("1px #112233"));
        assert_eq!(kebab.text_stroke_width, Some(LengthPercentage::Points(4.0)));
        assert_eq!(kebab.text_stroke_color, Color::parse("#445566"));

        let camel: Style = serde_json::from_value(serde_json::json!({
            "webkitTextStroke": "2px #aabbcc",
            "webkitTextStrokeWidth": "5px",
            "webkitTextStrokeColor": "#ddeeff"
        }))
        .unwrap();
        assert_eq!(camel.text_stroke.as_deref(), Some("2px #aabbcc"));
        assert_eq!(camel.text_stroke_width, Some(LengthPercentage::Points(5.0)));
        assert_eq!(camel.text_stroke_color, Color::parse("#ddeeff"));
    }

    #[test]
    fn clip_path_path_fn_handles_commas_inside_quotes_and_rejects_malformed() {
        let mut s = Style::default();
        assert!(apply_declaration_checked(
            &mut s,
            "clip-path",
            r#"path("M 0,0 L 10,10 Z")"#
        ));
        assert_eq!(s.clip_path.as_deref(), Some(r#"path("M 0,0 L 10,10 Z")"#));

        let mut s2 = Style::default();
        assert!(apply_declaration_checked(
            &mut s2,
            "clip-path",
            r#"path(evenodd, "M 0,0 L 10,10 Z")"#
        ));
        assert_eq!(
            s2.clip_path.as_deref(),
            Some(r#"path(evenodd, "M 0,0 L 10,10 Z")"#)
        );

        for bad in [
            r#"path(bogus, "M 0,0 L 10,10 Z")"#,
            r#"path("M 0 0" "M 1 1")"#,
            r#"path("M 0 0", "M 1 1", "M 2 2")"#,
            r#"path(nonzero, 'M0 0, L100 0, L0 100, L 0 0')"#,
            r#"path("")"#,
        ] {
            let mut sb = Style::default();
            assert!(
                !apply_declaration_checked(&mut sb, "clip-path", bad),
                "expected {bad} to be rejected"
            );
            assert_eq!(sb.clip_path, None);
        }
    }

    #[test]
    fn display_p3_linear_color_does_not_leak_raw_css_decls() {
        let mut s = Style::default();
        assert!(apply_declaration_checked(
            &mut s,
            "color",
            "color(display-p3-linear 1 0.5 0.2)"
        ));
        assert!(s.color.is_some());
        assert!(
            s.raw_css_decls.is_empty(),
            "display-p3-linear must not leave raw_css_decls populated: {:?}",
            s.raw_css_decls
        );

        let mut node = crate::node::Node {
            tag: "div".to_string(),
            style: Some(s),
            ..Default::default()
        };
        let ctx = crate::computed::StyleContext::new(800.0, 600.0, 16.0);
        crate::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
        let computed = node.style.as_ref().unwrap();
        assert!(computed.color.is_some());
        assert!(computed.raw_css_decls.is_empty());
    }

    #[test]
    fn radial_gradient_rejects_extra_or_negative_radii_and_handles_commas_in_stops() {
        assert!(!is_valid_background_image_value(
            "radial-gradient(circle 10px -20px, red, blue)"
        ));
        assert!(!is_valid_background_image_value(
            "radial-gradient(ellipse 10px -20px, red, blue)"
        ));
        assert!(!is_valid_background_image_value(
            "radial-gradient(circle 10px 20px, red, blue)"
        ));
        assert!(is_valid_background_image_value(
            "radial-gradient(circle 10px at center, rgb(255, 0, 0), blue)"
        ));
        assert!(is_valid_background_image_value(
            "radial-gradient(circle in oklab, rgb(255, 0, 0), blue)"
        ));
    }

    #[test]
    fn border_radius_expands_two_three_four_values_and_elliptical() {
        let s = parse_inline_style_str("border-radius: 1px 2% 3px 4%").unwrap();
        assert_eq!(s.border_top_left_radius, Some(LengthPercentage::Points(1.0)));
        assert_eq!(
            s.border_top_right_radius,
            Some(LengthPercentage::Percent(0.02))
        );
        assert_eq!(s.border_bottom_right_radius, Some(LengthPercentage::Points(3.0)));
        assert_eq!(
            s.border_bottom_left_radius,
            Some(LengthPercentage::Percent(0.04))
        );
        assert_eq!(s.border_top_left_radius_y, None);

        let s = parse_inline_style_str("border-radius: 1px 2px 3px").unwrap();
        assert_eq!(s.border_bottom_left_radius, Some(LengthPercentage::Points(2.0)));

        let s = parse_inline_style_str("border-radius: 5em / 1px 2%").unwrap();
        assert_eq!(s.border_top_left_radius_y, Some(LengthPercentage::Points(1.0)));
        assert_eq!(
            s.border_top_right_radius_y,
            Some(LengthPercentage::Percent(0.02))
        );
        assert_eq!(s.border_bottom_right_radius_y, Some(LengthPercentage::Points(1.0)));

        // Rejections: unitless non-zero, negatives, >4 values, empty side.
        for bad in [
            "border-radius: 4 / 5",
            "border-radius: -1px",
            "border-radius: 1px 2px 3px 4px 5px",
            "border-radius: / 5px",
            "border-radius: 5px /",
        ] {
            let s = parse_inline_style_str(bad).unwrap();
            assert_eq!(s.border_radius, None, "{bad}");
            assert_eq!(s.border_top_left_radius, None, "{bad}");
        }
        assert!(is_valid_border_radius_value("calc(0.5em + 10px) 40%"));

        // Longhand two-value form keeps the vertical radius.
        let s = parse_inline_style_str("border-bottom-left-radius: 50% 60px").unwrap();
        assert_eq!(
            s.border_bottom_left_radius,
            Some(LengthPercentage::Percent(0.5))
        );
        assert_eq!(
            s.border_bottom_left_radius_y,
            Some(LengthPercentage::Points(60.0))
        );
    }

    #[test]
    fn aspect_ratio_auto_forms_and_serde_compat() {
        use crate::style::AspectRatio;
        let parse = |css: &str| parse_inline_style_str(css).unwrap().aspect_ratio;
        assert_eq!(parse("aspect-ratio: auto"), Some(AspectRatio::Auto));
        assert_eq!(
            parse("aspect-ratio: auto 16 / 9"),
            Some(AspectRatio::AutoRatio(16.0, 9.0))
        );
        assert_eq!(
            parse("aspect-ratio: 16 auto"),
            Some(AspectRatio::AutoRatio(16.0, 1.0))
        );
        assert_eq!(
            parse("aspect-ratio: 0 auto"),
            Some(AspectRatio::AutoRatio(0.0, 1.0))
        );
        assert_eq!(parse("aspect-ratio: 16 / 0"), Some(AspectRatio::Ratio(16.0, 0.0)));
        assert_eq!(parse("aspect-ratio: 0 / 0"), Some(AspectRatio::Ratio(0.0, 0.0)));
        assert_eq!(parse("aspect-ratio: 2"), Some(AspectRatio::Ratio(2.0, 1.0)));
        for bad in [
            "aspect-ratio: -1",
            "aspect-ratio: 16 / -9",
            "aspect-ratio: 16 9",
            "aspect-ratio: auto auto",
            "aspect-ratio: 16 /",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
        // JSON number and ratio-string forms both deserialize.
        let st: Style = serde_json::from_value(serde_json::json!({"aspectRatio": 1.777})).unwrap();
        assert_eq!(st.aspect_ratio, Some(AspectRatio::Ratio(1.777, 1.0)));
        let st: Style =
            serde_json::from_value(serde_json::json!({"aspectRatio": "16 / 9"})).unwrap();
        assert_eq!(st.aspect_ratio, Some(AspectRatio::Ratio(16.0, 9.0)));
        let st: Style =
            serde_json::from_value(serde_json::json!({"aspectRatio": "auto"})).unwrap();
        assert_eq!(st.aspect_ratio, Some(AspectRatio::Auto));
    }

    #[test]
    fn flex_shorthand_grammar() {
        for good in [
            "flex: none",
            "flex: auto",
            "flex: 1",
            "flex: 1 0",
            "flex: 1 30px",
            "flex: 1 2 30px",
            "flex: 30px",
            "flex: 0 0",
            "flex: 0 0 0",
            "flex: auto 0",
            "flex: calc(10px - 0.5em)",
            "flex: 1 1 calc(-10em)",
            "flex: calc(20px + 40%) 4 3",
            "flex: 1 1 content",
        ] {
            assert!(is_valid_flex_value(good.strip_prefix("flex: ").unwrap()), "{good}");
            let s = parse_inline_style_str(good).unwrap();
            // `calc()` forms defer to raw decls for the computed pass.
            assert!(
                s.flex.is_some() || s.raw_css_decls.contains_key("flex"),
                "{good}"
            );
        }
        for bad in [
            "flex: 2 3 4",
            "flex: 1 2 3",
            "flex: 10px 20px",
            "flex: 1 1 1 1",
            "flex: 1 bogus",
            "flex: 1 3px 2",
            "flex: 1 2 calc(0)",
            "flex: 1 2 calc(3 - 3)",
        ] {
            assert!(!is_valid_flex_value(bad.strip_prefix("flex: ").unwrap()), "{bad}");
            assert!(!is_valid_flex_declaration_value(bad.strip_prefix("flex: ").unwrap()), "{bad}");
        }
        // Plain negatives: invalid in source text (strict check), but
        // the lenient form accepts them because `lightningcss` may
        // serialize negative `calc()` results that way; computed
        // clamping handles them. Inline `flex: 1 -1` via the lean
        // parser is accepted leniently and clamped in computed.
        for bad in ["flex: 1 -2 3px", "flex: -2", "flex: 1 -1"] {
            assert!(!is_valid_flex_declaration_value(bad.strip_prefix("flex: ").unwrap()), "{bad}");
        }
        assert!(!is_valid_flex_declaration_value("-1"));
        assert!(!is_valid_flex_declaration_value("1 1 -10px"));
        assert!(is_valid_flex_declaration_value("calc(-1) calc(-1) 0"));
        assert!(is_valid_flex_declaration_value("1 1 calc(-10em)"));
    }

    #[test]
    fn positioning_rejects_unitless_but_json_numbers_still_work() {
        for css in ["left: 60", "top: 60", "right: -5", "bottom: 12"] {
            let s = parse_inline_style_str(css).unwrap();
            assert!(s.is_empty(), "{css} should be rejected: {s:?}");
        }
        for css in ["left: 0", "top: auto", "left: 60px", "left: -5%"] {
            let s = parse_inline_style_str(css).unwrap();
            assert!(!s.is_empty(), "{css} should be accepted");
        }
        // JSON numeric serde stays compatible (number means px).
        let st: Style = serde_json::from_value(serde_json::json!({"left": 60})).unwrap();
        assert_eq!(
            st.left,
            Some(LengthPercentageAuto::Points(60.0))
        );
    }

    #[test]
    fn z_index_integer_strictness() {
        assert!(is_valid_z_index_value("auto"));
        assert!(is_valid_z_index_value("-3"));
        assert!(is_valid_z_index_value("clamp(none, 30, 33)"));
        assert!(is_valid_z_index_value("clamp(30, 33, none)"));
        assert!(is_valid_z_index_value("calc(2 * 3)"));
        for bad in [
            "clamp(10, none, 20)",
            "clamp(10, -none, 20)",
            "clamp(none + 10, 15, 20)",
            "1.5",
            "10px",
            "clamp(10, 15 + none, 20)",
            "calc(10% / 20%)",
        ] {
            assert!(!is_valid_z_index_value(bad), "{bad}");
        }
    }

    #[test]
    fn grid_auto_track_validation() {
        assert!(is_valid_grid_auto_track_list("auto"));
        assert!(is_valid_grid_auto_track_list("10px 1fr minmax(10px, max-content)"));
        assert!(is_valid_grid_auto_track_list("calc(10px - 0.5em)"));
        assert!(is_valid_grid_auto_track_list("auto /**/"));
        for bad in [
            "-1px",
            "-4%",
            "minmax(1px)",
            "minmax(1px, 2px, 3px)",
            "minmax(5fr, 1px)",
            "minmax(6px, -7%)",
            "fit-content(-1px)",
            "[a] 10px",
            "repeat(2, 10px)",
        ] {
            assert!(!is_valid_grid_auto_track_list(bad), "{bad}");
        }
        let s = parse_inline_style_str("grid-auto-rows: -1px").unwrap();
        assert_eq!(s.grid_auto_rows, None);
    }

    #[test]
    fn alignment_safe_unsafe_and_baseline_rules() {
        assert!(is_valid_align_value("alignitems", "safe center"));
        assert!(is_valid_align_value("alignitems", "unsafe normal"));
        assert!(is_valid_align_value("alignself", "safe self-end"));
        assert!(is_valid_align_value("aligncontent", "safe flex-start"));
        assert!(is_valid_align_value("justifycontent", "unsafe right"));
        assert!(is_valid_align_value("justifyitems", "legacy left"));
        assert!(is_valid_align_value("justifyitems", "left legacy"));
        assert!(is_valid_align_value("justifyitems", "legacy"));
        assert!(is_valid_align_value("alignitems", "last baseline"));
        assert!(!is_valid_align_value("justifycontent", "last baseline"));
        assert!(!is_valid_align_value("alignitems", "safe stretch"));
        assert!(!is_valid_align_value("alignitems", "unsafe baseline"));
        assert!(!is_valid_align_value("aligncontent", "safe self-end"));
        assert!(!is_valid_align_value("aligncontent", "safe normal"));
        assert!(!is_valid_align_value("aligncontent", "left"));
        assert!(!is_valid_align_value("alignitems", "anchor-center"));
        assert!(!is_valid_align_value("alignself", "legacy"));
    }

    #[test]
    fn display_two_keyword_mapping() {
        use crate::style::Display;
        let d = |css: &str| parse_inline_style_str(css).unwrap();
        assert_eq!(d("display: block flow").display, Some(Display::Block));
        assert_eq!(d("display: inline flex").display, Some(Display::InlineFlex));
        assert_eq!(d("display: block grid").display, Some(Display::Grid));
        assert_eq!(d("display: inline flow-root").display, Some(Display::InlineBlock));
        assert_eq!(d("display: block list-item").display, Some(Display::ListItem));
        let s = d("display: inline list-item");
        assert_eq!(s.display, Some(Display::Inline));
        assert_eq!(
            s.raw_css_decls.get("display").map(|v| v.as_str()),
            Some("inline list-item")
        );
        let s = d("display: flow-root list-item");
        assert_eq!(
            s.raw_css_decls.get("display").map(|v| v.as_str()),
            Some("flow-root list-item")
        );
        // Draft/non-video values stay unsupported.
        for css in ["display: run-in flex", "display: block ruby", "display: grid-lanes"] {
            assert_eq!(d(css).display, None, "{css}");
        }
    }

    #[test]
    fn outline_style_auto_and_object_fit_scale_down() {
        use crate::style::{BorderStyle, ObjectFit};
        let s = parse_inline_style_str("outline-style: auto").unwrap();
        assert_eq!(s.outline_style, Some(BorderStyle::Auto));
        let s = parse_inline_style_str("outline-style: groove").unwrap();
        assert_eq!(s.outline_style, Some(BorderStyle::Groove));
        let s = parse_inline_style_str("outline-style: hidden").unwrap();
        assert_eq!(s.outline_style, None);
        let s = parse_inline_style_str("object-fit: scale-down").unwrap();
        assert_eq!(s.object_fit, Some(ObjectFit::ScaleDown));
        let s = parse_inline_style_str("object-fit: scale-down cover").unwrap();
        assert_eq!(s.object_fit, Some(ObjectFit::Cover));
        assert_eq!(
            s.raw_css_decls.get("object-fit").map(|v| v.as_str()),
            Some("cover scale-down")
        );
        let s = parse_inline_style_str("object-fit: contain scale-down").unwrap();
        assert_eq!(s.object_fit, Some(ObjectFit::ScaleDown));
        let s = parse_inline_style_str("object-fit: fill scale-down").unwrap();
        assert_eq!(s.object_fit, None);
    }

    #[test]
    fn phase2_repeat_clip_blend_lists() {
        assert_eq!(
            canonicalize_repeat_list("space round").as_deref(),
            Some("space round")
        );
        assert_eq!(
            canonicalize_repeat_list("Repeat Space, repeat-x").as_deref(),
            Some("repeat space, repeat-x")
        );
        assert_eq!(canonicalize_repeat_list("repeat-x repeat"), None);
        assert_eq!(canonicalize_repeat_list("bounce"), None);
        assert_eq!(
            canonicalize_background_clip_list("text border-area").as_deref(),
            Some("border-area text")
        );
        assert_eq!(
            canonicalize_background_clip_list("border-box, padding-box, content-box, border-area").as_deref(),
            Some("border-box, padding-box, content-box, border-area")
        );
        assert_eq!(canonicalize_background_clip_list("padding-box text"), None);
        assert_eq!(canonicalize_background_clip_list("margin-box"), None);
        assert_eq!(
            canonicalize_blend_mode_list("normal, luminosity").as_deref(),
            Some("normal, luminosity")
        );
        assert_eq!(canonicalize_blend_mode_list("normal luminosity"), None);
    }

    #[test]
    fn phase7_border_image_shorthand_and_longhands() {
        // Full shorthand decomposes into all five longhands.
        let mut style = Style::default();
        assert!(apply_declaration_checked(
            &mut style,
            "border-image",
            "url(border.png) 30 30% fill / 10px 2 / 5px repeat round"
        ));
        assert_eq!(style.border_image_source.as_deref(), Some("url(border.png)"));
        assert_eq!(style.border_image_slice.as_deref(), Some("30 30% fill"));
        assert_eq!(style.border_image_width.as_deref(), Some("10px 2"));
        assert_eq!(style.border_image_outset.as_deref(), Some("5px"));
        assert_eq!(style.border_image_repeat.as_deref(), Some("repeat round"));
        assert_eq!(
            style.border_image.as_deref(),
            Some("url(border.png) 30 30% fill / 10px 2 / 5px repeat round")
        );
        // Empty width group with outset, gradient source, leading fill.
        let parts = parse_border_image_shorthand("linear-gradient(red, blue) fill 1 2 / / 1px").unwrap();
        assert_eq!(parts.slice.as_deref(), Some("1 2 fill"));
        assert_eq!(parts.outset.as_deref(), Some("1px"));
        assert_eq!(parts.width, None);
        // Invalid forms reject and clear.
        for bad in [
            "auto",
            "fill",
            "1 2 3 4 5",
            "1% fill 2%",
            "-1 / 2px",
            "1 / -2px",
            "1 / none / 1px",
            "1 / / auto",
            "stretch repeat round",
            "none, url(x.png)",
        ] {
            let mut scratch = Style::default();
            assert!(
                !apply_declaration_checked(&mut scratch, "border-image", bad),
                "border-image: {bad} must reject"
            );
            assert!(scratch.border_image.is_none(), "border-image: {bad}");
        }
        // Longhand validation.
        assert!(is_valid_border_image_source_value("image(red)"));
        assert!(!is_valid_border_image_source_value("auto"));
        assert!(is_valid_border_image_width_value("1 auto 10px 20%"));
        assert!(!is_valid_border_image_width_value("-1px"));
        assert!(!is_valid_border_image_width_value("none"));
        assert!(is_valid_border_image_outset_value("1px 2"));
        assert!(!is_valid_border_image_outset_value("1%"));
        assert!(!is_valid_border_image_outset_value("auto"));
        assert_eq!(canonicalize_border_image_slice("fill 1 2").as_deref(), Some("1 2 fill"));
        assert_eq!(canonicalize_border_image_repeat("round space").as_deref(), Some("round space"));
        assert_eq!(canonicalize_border_image_repeat("stretch repeat round"), None);
    }

    #[test]
    fn phase7_background_position_axis_sync() {
        // `background-position` updates both longhands.
        let mut style = Style::default();
        apply_declaration(&mut style, "background-position", "right 10px top");
        assert_eq!(style.background_position_x.as_deref(), Some("calc(100% - 10px)"));
        assert_eq!(style.background_position_y.as_deref(), Some("0%"));
        // Setting X alone preserves Y (default 50% without a shorthand).
        let mut style = Style::default();
        apply_declaration(&mut style, "background-position-x", "25%");
        assert_eq!(style.background_position_x.as_deref(), Some("25%"));
        assert_eq!(style.background_position_y.as_deref(), Some("50%"));
        // Setting Y after X recomposes the shorthand.
        apply_declaration(&mut style, "background-position-y", "bottom");
        assert_eq!(style.background_position_y.as_deref(), Some("bottom"));
        // Invalid single-axis values reject.
        for bad in ["bottom", "center 10px", "20% left", "y-start"] {
            assert!(!is_valid_background_position_x_value(bad), "x: {bad}");
        }
        for bad in ["left", "x-end", "center 10px"] {
            assert!(!is_valid_background_position_y_value(bad), "y: {bad}");
        }
        assert!(is_valid_background_position_x_value("left -20%, x-end"));
        assert!(is_valid_background_position_y_value("top -20%, y-end"));
        // Keyword lists for origin / mask longhands.
        assert_eq!(
            canonicalize_background_origin_list("content-box, border-box").as_deref(),
            Some("content-box, border-box")
        );
        assert_eq!(canonicalize_background_origin_list("fill-box"), None);
        assert_eq!(canonicalize_mask_clip_list("no-clip").as_deref(), Some("no-clip"));
        assert_eq!(canonicalize_mask_mode_list("alpha luminance"), None);
        assert_eq!(
            canonicalize_mask_composite_list("add, subtract").as_deref(),
            Some("add, subtract")
        );
        assert_eq!(canonicalize_mask_composite_list("xor"), None);
    }

    #[test]
    fn phase2_strict_positions() {
        for ok in ["left", "10% center", "bottom right", "bottom 10% right 20%", "right 30% top -60px"] {
            assert!(is_valid_object_position_value(ok), "object-position: {ok}");
            assert!(is_valid_perspective_origin_value(ok), "perspective-origin: {ok}");
            assert!(is_valid_mask_position_value(ok), "mask-position: {ok}");
        }
        for bad in ["auto", "left 4px top", "bottom 10%", "center left 1px", "bottom right 8%", "1px 2px 3px", "left right"] {
            assert!(!is_valid_object_position_value(bad), "object-position: {bad}");
        }
        // background-position keeps the full three-value grammar.
        for ok in ["left 10px center", "bottom 16% left", "center right 7%", "right top 14%"] {
            assert!(is_valid_background_position_value(ok), "background-position: {ok}");
        }
        for bad in ["50% top 8px", "right 7% 50%", "1% center 2px"] {
            assert!(!is_valid_background_position_value(bad), "background-position: {bad}");
        }
        // transform-origin: 1-2 value position + optional Z length.
        for ok in ["bottom right 7px", "-1px bottom 5px", "-1px -2px -3px", "left center 6px", "center"] {
            assert!(is_valid_transform_origin_value(ok), "transform-origin: {ok}");
        }
        for bad in ["1px 2px 3%", "1px 2px left", "bottom 10% right 20%", "top 1px", "1px left"] {
            assert!(!is_valid_transform_origin_value(bad), "transform-origin: {bad}");
        }
    }

    #[test]
    fn phase5_individual_transforms_and_motion_path() {
        // translate / scale / rotate grammars.
        for ok in ["none", "0px", "100% 200px", "100px 200px 300px", "calc(10% + 10px) 0"] {
            assert!(is_valid_translate_value(ok), "translate: {ok}");
        }
        for bad in ["100deg", "100px 200px 300%", "100px junk", "1px 2px 3px 4px"] {
            assert!(!is_valid_translate_value(bad), "translate: {bad}");
        }
        for ok in ["none", "1", "100%", "100 200 300", "calc(200%)", "calc(2 * sign(1em - 1px))"] {
            assert!(is_valid_scale_value(ok), "scale: {ok}");
        }
        for bad in ["100px", "1 2 3 4", "1 junk", "calc(100px)", "calc(1s) 2"] {
            assert!(!is_valid_scale_value(bad), "scale: {bad}");
        }
        for ok in ["none", "45deg", "x 45deg", "400grad x", "0 0 0 400grad", "1 2 3 45deg"] {
            assert!(is_valid_rotate_value(ok), "rotate: {ok}");
        }
        for bad in ["100px", "100 400deg", "x y 45deg", "z", "1 2", "100 200 300 400 45deg"] {
            assert!(!is_valid_rotate_value(bad), "rotate: {bad}");
        }
        for ok in ["content-box", "border-box", "fill-box", "stroke-box", "view-box"] {
            assert!(is_valid_transform_box_value(ok), "transform-box: {ok}");
        }
        for bad in ["margin-box", "padding-box", "fill-box view-box", ""] {
            assert!(!is_valid_transform_box_value(bad), "transform-box: {bad}");
        }
        // Motion-path longhands.
        assert!(is_valid_offset_distance_value("10px"));
        assert!(is_valid_offset_distance_value("-200%"));
        assert!(!is_valid_offset_distance_value("none"));
        assert!(!is_valid_offset_distance_value("30deg"));
        for ok in ["auto", "reverse", "-400deg", "auto 5turn", "5turn auto", "reverse 0rad"] {
            assert!(is_valid_offset_rotate_value(ok), "offset-rotate: {ok}");
        }
        for bad in ["none", "0", "auto reverse", "reverse 30deg auto"] {
            assert!(!is_valid_offset_rotate_value(bad), "offset-rotate: {bad}");
        }
        assert!(is_valid_offset_anchor_value("auto"));
        assert!(is_valid_offset_anchor_value("left -10px top -20%"));
        assert!(!is_valid_offset_anchor_value("none"));
        assert!(!is_valid_offset_anchor_value("left 10% top"));
        assert!(is_valid_offset_position_value("normal"));
        assert!(is_valid_offset_position_value("right 10% bottom 20em"));
        assert!(!is_valid_offset_position_value("none"));
        for ok in [
            "none",
            "path(\"M 0 0 L 200 0\")",
            "ray(0deg)",
            "ray(90deg closest-corner contain)",
            "circle(100px at 50% 50%)",
            "ellipse()",
            "inset(10px round 20%)",
            "polygon(1px 2px, 3% 4%)",
            "xywh(0px 1% 2px 3em)",
            "rect(auto auto auto auto)",
            "content-box",
            "fill-box ellipse(at 50% 60%)",
            "shape(from 0px 0px, line to 10px 10px)",
        ] {
            assert!(is_valid_offset_path_value(ok), "offset-path: {ok}");
        }
        for bad in [
            "path(\"\")",
            "path(nonzero, \"M 0 0 H 100\")",
            "ray(0 sides)",
            "ray(closest-side)",
            "xywh(0px)",
            "polygon(round, 1px 2px)",
            "shape()",
            "shape(from 0px 0px, close path)",
        ] {
            assert!(!is_valid_offset_path_value(bad), "offset-path: {bad}");
        }
        // Shorthand expansion.
        let parts = parse_offset_shorthand_value(
            "left bottom ray(0rad closest-corner) 10px auto 30deg / right bottom",
        )
        .expect("shorthand parses");
        assert_eq!(parts.position.as_deref(), Some("left bottom"));
        assert_eq!(parts.path.as_deref(), Some("ray(0rad closest-corner)"));
        assert_eq!(parts.distance.as_deref(), Some("10px"));
        assert_eq!(parts.rotate.as_deref(), Some("auto 30deg"));
        assert_eq!(parts.anchor.as_deref(), Some("right bottom"));
        for bad in ["30deg", "none /", "path('m 0 0 h 100') 100px 200px", "none / 10px 20px 30deg"] {
            assert!(!is_valid_offset_value(bad), "offset: {bad}");
        }
        assert!(is_valid_offset_value("path(\"M 0 0 H 1\") reverse 30deg 50px"));
        assert!(is_valid_offset_value("100px"));
    }

    #[test]
    fn phase2_sizes_shadows_and_clip_path() {
        assert!(is_valid_background_size_value("1px"));
        assert!(is_valid_background_size_value("calc(10px + 0.5em) auto"));
        assert!(!is_valid_background_size_value("-1px"));
        assert!(!is_valid_background_size_value("cover 10px"));
        assert!(!is_valid_background_size_value("1px 2px 3px"));
        assert_eq!(canonicalize_background_size_layer("1px"), "1px auto");
        assert_eq!(canonicalize_background_size_layer("auto auto"), "auto");
        assert_eq!(canonicalize_background_size_layer("auto"), "auto");

        assert!(is_valid_box_shadow_value("none"));
        assert!(is_valid_box_shadow_value("1px 1px calc(-1px)"));
        assert!(is_valid_box_shadow_value("rgb(0, 255, 0) 1px 2px 3px 4px inset"));
        assert!(!is_valid_box_shadow_value("-4px red 4px"));
        assert!(!is_valid_box_shadow_value("4px inset -4px"));
        assert!(!is_valid_box_shadow_value("1 2"));
        assert!(!is_valid_text_shadow_value("10px 20px 30px 40px"));
        assert!(shadow_has_negative_blur_literal("1px 1px -1px", false));
        assert!(!shadow_has_negative_blur_literal("1px 1px calc(-1px)", false));

        assert!(is_valid_clip_path_value("circle(calc(10px + 0.5em) at -50% 50%)"));
        assert!(!is_valid_clip_path_value("circle(-10px at 20px 30px)"));
        assert!(!is_valid_clip_path_value("circle(123)"));
        assert!(!is_valid_clip_path_value("ellipse(10% -20% at 30% 40%)"));
        assert!(!is_valid_clip_path_value("inset(10px round -20px)"));
        assert!(!is_valid_clip_path_value("polygon(round 1%, 1px 2px)"));
        assert_eq!(
            parse_clip_path_value("ellipse(closest-side)").as_deref(),
            Some("ellipse()")
        );
        assert_eq!(
            parse_clip_path_value("polygon(round 0px, 1px 2px, 3px 4px)").as_deref(),
            Some("polygon(1px 2px, 3px 4px)")
        );
        assert_eq!(
            parse_clip_path_value("polygon(nonzero round 1px, 1px 2px, 3em 4em)").as_deref(),
            Some("polygon(round 1px, 1px 2px, 3em 4em)")
        );
        assert_eq!(
            parse_clip_path_value("half-border-box circle(7% at 8% 9%)").as_deref(),
            Some("circle(7% at 8% 9%) half-border-box")
        );
    }

    #[test]
    fn phase2_currentcolor_defers_to_raw() {
        let s = parse_inline_style_str("color: lime; background-color: currentColor").unwrap();
        assert_eq!(s.color, Color::parse("lime"));
        assert_eq!(s.background_color, None);
        assert_eq!(
            s.raw_css_decls.get("background-color").map(|v| v.as_str()),
            Some("currentColor")
        );
        let s = parse_inline_style_str("border-color: currentcolor").unwrap();
        assert_eq!(s.border_color, None);
        let s = parse_inline_style_str("border-color: red yellow green blue").unwrap();
        assert_eq!(s.border_top_color, Color::parse("red"));
        assert_eq!(s.border_right_color, Color::parse("yellow"));
        assert_eq!(s.border_bottom_color, Color::parse("green"));
        assert_eq!(s.border_left_color, Color::parse("blue"));
    }

    #[test]
    fn phase4_shorthand_expansions() {
        use crate::style::{AlignItems, EmptyCells, FlexDirection, FlexWrap, GridAutoFlow, ImageRendering, Overflow};

        // flex-flow: omitted component resets to its initial value.
        let s = parse_inline_style_str("flex-flow: column").unwrap();
        assert_eq!(s.flex_direction, Some(FlexDirection::Column));
        assert_eq!(s.flex_wrap, Some(FlexWrap::Nowrap));
        let s = parse_inline_style_str("flex-flow: wrap-reverse row-reverse").unwrap();
        assert_eq!(s.flex_direction, Some(FlexDirection::RowReverse));
        assert_eq!(s.flex_wrap, Some(FlexWrap::WrapReverse));
        for bad in ["flex-flow: balance", "flex-flow: row column", "flex-flow: wrap wrap"] {
            let s = parse_inline_style_str(bad).unwrap();
            assert_eq!(s.flex_direction, None, "{bad}");
            assert_eq!(s.flex_wrap, None, "{bad}");
        }

        // place-*: single value copies to both; two parts split backtracking.
        let s = parse_inline_style_str("place-items: center").unwrap();
        assert_eq!(s.align_items, Some(AlignItems::Center));
        assert_eq!(s.justify_items, Some(AlignItems::Center));
        let s = parse_inline_style_str("place-self: safe normal unsafe normal").unwrap();
        assert_eq!(s.align_self, None);
        assert_eq!(
            s.raw_css_decls.get("align-self").map(|v| v.as_str()),
            Some("safe normal")
        );
        assert_eq!(
            s.raw_css_decls.get("justify-self").map(|v| v.as_str()),
            Some("unsafe normal")
        );
        let s = parse_inline_style_str("place-content: left").unwrap();
        assert_eq!(s.align_content, None);
        assert_eq!(s.justify_content, None);

        // grid-template / grid expansions.
        let s = parse_inline_style_str("grid-template: none").unwrap();
        assert_eq!(s.grid_template_rows.as_deref(), Some("none"));
        assert_eq!(s.grid_template_columns.as_deref(), Some("none"));
        let s = parse_inline_style_str("grid-template: \"head head\" 40px \"nav main\" / 1fr 2fr").unwrap();
        assert_eq!(s.grid_template_rows.as_deref(), Some("40px auto"));
        assert_eq!(s.grid_template_columns.as_deref(), Some("1fr 2fr"));
        assert_eq!(
            s.grid_template_areas.as_ref().unwrap().to_rows(),
            vec!["head head", "nav main"]
        );
        let s = parse_inline_style_str("grid: 100px / auto-flow dense 50px").unwrap();
        assert_eq!(s.grid_template_rows.as_deref(), Some("100px"));
        assert_eq!(s.grid_auto_flow, Some(GridAutoFlow::ColumnDense));
        assert_eq!(s.grid_auto_columns.as_deref(), Some("50px"));
        for bad in ["grid-template: 10px", "grid-template: \"a\" / none", "grid: auto-flow 100px"] {
            let s = parse_inline_style_str(bad).unwrap();
            assert_eq!(s.grid_template_rows, None, "{bad}");
            assert_eq!(s.grid_template_columns, None, "{bad}");
        }

        // Logical overflow + legacy alias.
        let s = parse_inline_style_str("overflow-inline: hidden; overflow-block: scroll; word-wrap: break-word").unwrap();
        assert_eq!(s.overflow_x, Some(Overflow::Hidden));
        assert_eq!(s.overflow_y, Some(Overflow::Scroll));
        assert_eq!(s.overflow_wrap, Some(crate::style::OverflowWrap::BreakWord));

        // container shorthand.
        let s = parse_inline_style_str("container: sidebar / inline-size").unwrap();
        assert_eq!(s.container_name.as_deref(), Some("sidebar"));
        assert_eq!(s.container_type.as_deref(), Some("inline-size"));
        let s = parse_inline_style_str("container: sidebar").unwrap();
        assert_eq!(s.container_name.as_deref(), Some("sidebar"));
        assert_eq!(s.container_type.as_deref(), Some("normal"));
        let s = parse_inline_style_str("container: size").unwrap();
        assert_eq!(s.container_name, None);
        assert_eq!(s.container_type.as_deref(), Some("size"));
        let s = parse_inline_style_str("container: none / foo").unwrap();
        assert_eq!(s.container_name, None);
        assert_eq!(s.container_type, None);

        // Typed enums + invalid rejection.
        let s = parse_inline_style_str("image-rendering: pixelated; empty-cells: hide").unwrap();
        assert_eq!(s.image_rendering, Some(ImageRendering::Pixelated));
        assert_eq!(s.empty_cells, Some(EmptyCells::Hide));
        let s = parse_inline_style_str("image-rendering: none; empty-cells: auto").unwrap();
        assert_eq!(s.image_rendering, None);
        assert_eq!(s.empty_cells, None);

        // JSON object forms (camelCase shorthand keys expand too; the
        // Node-level style deserializer runs the shorthand interception).
        let node: crate::node::Node = serde_json::from_value(serde_json::json!({
            "tag": "div",
            "style": {
                "placeItems": "center",
                "flexFlow": "column wrap",
                "overflowInline": "clip",
                "wordWrap": "anywhere",
                "imageRendering": "crisp-edges",
                "emptyCells": "hide",
                "container": "side / size"
            }
        }))
        .unwrap();
        let st = node.style.as_ref().unwrap();
        assert_eq!(st.align_items, Some(AlignItems::Center));
        assert_eq!(st.justify_items, Some(AlignItems::Center));
        assert_eq!(st.flex_direction, Some(FlexDirection::Column));
        assert_eq!(st.flex_wrap, Some(FlexWrap::Wrap));
        assert_eq!(st.overflow_x, Some(Overflow::Clip));
        assert_eq!(st.overflow_wrap, Some(crate::style::OverflowWrap::Anywhere));
        assert_eq!(st.image_rendering, Some(ImageRendering::CrispEdges));
        assert_eq!(st.empty_cells, Some(EmptyCells::Hide));
        assert_eq!(st.container_name.as_deref(), Some("side"));
        assert_eq!(st.container_type.as_deref(), Some("size"));

        // var() deferral is preserved for the computed pass.
        let s = parse_inline_style_str("place-items: var(--pi)").unwrap();
        assert_eq!(s.align_items, None);
        assert_eq!(
            s.raw_css_decls.get("place-items").map(|v| v.as_str()),
            Some("var(--pi)")
        );
    }

    #[test]
    fn phase8_list_counter_columns_parse_and_reject() {
        let s = parse_inline_style_str(
            "list-style: inside square url(dot.png); counter-increment: step 2; \
             columns: 300px 3; column-rule: 2px dashed red; column-span: all",
        )
        .unwrap();
        assert_eq!(s.list_style_type.as_deref(), Some("square"));
        assert_eq!(
            s.list_style_position,
            Some(crate::style::ListStylePosition::Inside)
        );
        assert_eq!(s.list_style_image.as_deref(), Some("url(dot.png)"));
        assert_eq!(
            s.list_style.as_deref(),
            Some("inside url(dot.png) square")
        );
        assert_eq!(s.counter_increment.as_deref(), Some("step 2"));
        assert_eq!(s.column_count.as_deref(), Some("3"));
        assert_eq!(
            s.column_width,
            Some(LengthPercentageAuto::Points(300.0))
        );
        assert_eq!(s.columns.as_deref(), Some("300px 3"));
        assert_eq!(s.column_rule_width.as_deref(), Some("2px"));
        assert_eq!(s.column_rule_style, Some(crate::style::BorderStyle::Dashed));
        assert_eq!(s.column_span, Some(crate::style::ColumnSpan::All));

        for bad in [
            ("list-style-type", "\"a\" none"),
            ("list-style-type", "symbols(cyclic)"),
            ("list-style-type", "symbols(numeric \"n\")"),
            ("list-style-position", "auto"),
            ("list-style-image", "auto"),
            ("list-style", "square circle"),
            ("counter-reset", "section -1, other 2"),
            ("counter-increment", "reversed(step)"),
            ("counter-set", "section 3.14"),
            ("column-count", "0"),
            ("column-count", "2.5"),
            ("column-width", "-20px"),
            ("column-width", "30%"),
            ("columns", "10px 20px"),
            ("columns", "0 0"),
            ("column-rule", "red medium green"),
            ("column-rule-width", "-20px"),
            ("column-rule-color", "auto"),
            ("column-span", "none all"),
        ] {
            let mut scratch = Style::default();
            assert!(
                !apply_declaration_checked(&mut scratch, bad.0, bad.1),
                "{}: {} must reject",
                bad.0, bad.1
            );
        }

        // var() defers instead of dropping.
        let s = parse_inline_style_str("counter-reset: var(--r); column-count: var(--c)").unwrap();
        assert_eq!(s.raw_css_decls.get("counter-reset").map(|v| v.as_str()), Some("var(--r)"));
        assert_eq!(s.raw_css_decls.get("column-count").map(|v| v.as_str()), Some("var(--c)"));
    }
}
