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
                    if crate::css_math::contains_deferred_css_fn(s) {
                        raw_decls.insert(key, s.trim().to_string());
                        continue;
                    }
                    if logical {
                        // No typed `Style` field exists for logical names;
                        // expand (independent) or defer (dependent) below.
                        logical_decls.push((key, s.trim().to_string()));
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
            style.display = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "flexdirection" => {
            style.flex_direction = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "flexwrap" => {
            style.flex_wrap = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "justifycontent" => {
            style.justify_content = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "alignitems" => {
            style.align_items = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "alignself" => {
            style.align_self = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "aligncontent" => {
            style.align_content = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "flexgrow" => {
            style.flex_grow = value.parse::<f32>().ok();
        }
        "flexshrink" => {
            style.flex_shrink = value.parse::<f32>().ok();
        }
        "flexbasis" => {
            style.flex_basis = parse_lpa(value);
        }
        "flex" => {
            style.flex = Some(serde_json::Value::String(value.to_string()));
        }
        "order" => {
            style.order = value.parse::<i32>().ok();
        }
        "width" => style.width = parse_lpa(value),
        "height" => style.height = parse_lpa(value),
        "minwidth" => style.min_width = parse_lpa(value),
        "minheight" => style.min_height = parse_lpa(value),
        "maxwidth" => style.max_width = parse_lpa(value),
        "maxheight" => style.max_height = parse_lpa(value),
        "aspectratio" => {
            let t = value.trim();
            if let Some((w, h)) = t.split_once('/').or_else(|| t.split_once(':')) {
                if let (Ok(w), Ok(h)) = (w.trim().parse::<f32>(), h.trim().parse::<f32>()) {
                    if h != 0.0 {
                        style.aspect_ratio = Some(w / h);
                    }
                }
            } else if let Ok(v) = t.parse::<f32>() {
                style.aspect_ratio = Some(v);
            }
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
        "padding" => {
            if let Ok(e) = serde_json::from_value::<BoxEdges>(serde_json::json!(value)) {
                style.padding = Some(e);
            }
        }
        "paddingtop" => style.padding_top = parse_lp(value),
        "paddingright" => style.padding_right = parse_lp(value),
        "paddingbottom" => style.padding_bottom = parse_lp(value),
        "paddingleft" => style.padding_left = parse_lp(value),
        "margin" => style.margin = parse_lpa(value),
        "margintop" => style.margin_top = parse_lpa(value),
        "marginright" => style.margin_right = parse_lpa(value),
        "marginbottom" => style.margin_bottom = parse_lpa(value),
        "marginleft" => style.margin_left = parse_lpa(value),
        "gap" => style.gap = parse_lp(value),
        "rowgap" => style.row_gap = parse_lp(value),
        "columngap" => style.column_gap = parse_lp(value),
        "gridgap" => style.grid_gap = parse_lp(value),
        "gridrowgap" => style.grid_row_gap = parse_lp(value),
        "gridcolumngap" => style.grid_column_gap = parse_lp(value),
        "position" => {
            style.position = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "top" => style.top = parse_lpa(value),
        "right" => style.right = parse_lpa(value),
        "bottom" => style.bottom = parse_lpa(value),
        "left" => style.left = parse_lpa(value),
        "x" => style.x = parse_lpa(value),
        "y" => style.y = parse_lpa(value),
        "zindex" => {
            style.z_index = value.parse::<i32>().ok();
        }
        "visibility" => {
            style.visibility = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "color" => {
            if let Some(c) = Color::parse(value) {
                style.color = Some(c);
            }
        }
        "fontsize" => {
            // Reuse LengthPercentage deserialization (handles px, %, em, rem, vw...).
            if let Ok(lp) = serde_json::from_value::<LengthPercentage>(serde_json::json!(value)) {
                style.font_size = Some(lp);
            }
        }
        "fontfamily" => {
            style.font_family = Some(value.trim_matches(|c| c == '"' || c == '\'').to_string());
        }
        "fontweight" => {
            style.font_weight = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "fontstyle" => {
            style.font_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "lineheight" => {
            if let Ok(lp) = serde_json::from_value::<LengthPercentage>(serde_json::json!(value)) {
                style.line_height = Some(lp);
            } else if let Ok(n) = value.parse::<f32>() {
                style.line_height = Some(LengthPercentage::Points(n));
            }
        }
        "letterspacing" => style.letter_spacing = parse_lp(value),
        "wordspacing" => style.word_spacing = parse_lp(value),
        "textalign" => {
            style.text_align = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "direction" => {
            style.direction = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textdecoration" => {
            style.text_decoration = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "content" => style.content = Some(value.trim().to_string()),
        "backgroundcolor" => {
            if let Some(c) = Color::parse(value) {
                style.background_color = Some(c);
            }
        }
        "background" => style.background = Some(value.to_string()),
        "backgroundimage" => style.background_image = Some(value.to_string()),
        "backgroundsize" => style.background_size = Some(value.to_string()),
        "backgroundposition" => style.background_position = Some(value.to_string()),
        "backgroundrepeat" => {
            style.background_repeat = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "backgroundblendmode" => {
            style.background_blend_mode = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "borderradius" => style.border_radius = parse_lp(value),
        "bordertopleftradius" => style.border_top_left_radius = parse_lp(value),
        "bordertoprightradius" => style.border_top_right_radius = parse_lp(value),
        "borderbottomleftradius" => style.border_bottom_left_radius = parse_lp(value),
        "borderbottomrightradius" => style.border_bottom_right_radius = parse_lp(value),
        "borderwidth" => style.border_width = parse_lp(value),
        "bordercolor" => {
            if let Some(c) = Color::parse(value) {
                style.border_color = Some(c);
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
        "bordertopwidth" => style.border_top_width = parse_lp(value),
        "borderrightwidth" => style.border_right_width = parse_lp(value),
        "borderbottomwidth" => style.border_bottom_width = parse_lp(value),
        "borderleftwidth" => style.border_left_width = parse_lp(value),
        "bordertopcolor" => {
            if let Some(c) = Color::parse(value) {
                style.border_top_color = Some(c);
            }
        }
        "borderrightcolor" => {
            if let Some(c) = Color::parse(value) {
                style.border_right_color = Some(c);
            }
        }
        "borderbottomcolor" => {
            if let Some(c) = Color::parse(value) {
                style.border_bottom_color = Some(c);
            }
        }
        "borderleftcolor" => {
            if let Some(c) = Color::parse(value) {
                style.border_left_color = Some(c);
            }
        }
        "outline" => style.outline = Some(value.to_string()),
        "outlinewidth" => style.outline_width = parse_lp(value),
        "outlinecolor" => {
            if let Some(c) = Color::parse(value) {
                style.outline_color = Some(c);
            }
        }
        "outlinestyle" => {
            style.outline_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "outlineoffset" => style.outline_offset = parse_lp(value),
        "boxshadow" => style.box_shadow = Some(value.to_string()),
        "opacity" => {
            style.opacity = value.parse::<f32>().ok();
        }
        "overflow" => {
            style.overflow = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "overflowx" => {
            style.overflow_x = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "overflowy" => {
            style.overflow_y = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "transform" => style.transform = Some(value.to_string()),
        "transformorigin" => style.transform_origin = Some(value.to_string()),
        "objectfit" => {
            style.object_fit = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "objectposition" => style.object_position = Some(value.to_string()),
        "filter" => style.filter = Some(value.to_string()),
        "backdropfilter" => style.backdrop_filter = Some(value.to_string()),
        "backgroundclip" => {
            style.background_clip = serde_json::from_value(serde_json::json!(value)).ok();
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
            if let Some(c) = Color::parse(value) {
                style.text_stroke_color = Some(c);
            }
        }
        "textshadow" => style.text_shadow = Some(value.to_string()),
        "clippath" => style.clip_path = Some(value.to_string()),
        "mask" => style.mask = Some(value.to_string()),
        "maskimage" => style.mask_image = Some(value.to_string()),
        "masksize" => style.mask_size = Some(value.to_string()),
        "maskposition" => style.mask_position = Some(value.to_string()),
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
        "gridtemplatecolumns" => style.grid_template_columns = Some(value.to_string()),
        "gridtemplaterows" => style.grid_template_rows = Some(value.to_string()),
        "gridcolumn" => style.grid_column = Some(value.to_string()),
        "gridrow" => style.grid_row = Some(value.to_string()),
        "gridcolumnstart" => style.grid_column_start = Some(parse_grid_placement(value)),
        "gridcolumnend" => style.grid_column_end = Some(parse_grid_placement(value)),
        "gridrowstart" => style.grid_row_start = Some(parse_grid_placement(value)),
        "gridrowend" => style.grid_row_end = Some(parse_grid_placement(value)),
        "gridautocolumns" => style.grid_auto_columns = Some(value.to_string()),
        "gridautorows" => style.grid_auto_rows = Some(value.to_string()),
        "gridautoflow" => {
            style.grid_auto_flow = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "justifyitems" => {
            style.justify_items = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "justifyself" => {
            style.justify_self = serde_json::from_value(serde_json::json!(value)).ok();
        }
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
        "fontvariantnumeric" => {
            style.font_variant_numeric = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "fontfeaturesettings" => style.font_feature_settings = Some(value.to_string()),
        "texttransform" => {
            style.text_transform = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "whitespace" => {
            style.white_space = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textwrap" => {
            style.text_wrap = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "textoverflow" => {
            style.text_overflow = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "lineclamp" => {
            style.line_clamp = value.trim().parse::<usize>().ok();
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
            if let Some(c) = Color::parse(value) {
                style.text_decoration_color = Some(c);
            }
        }
        "textdecorationthickness" => style.text_decoration_thickness = parse_lp(value),
        "baselineshift" => style.baseline_shift = parse_lp(value),
        "verticalalign" => {
            style.vertical_align = serde_json::from_value(serde_json::json!(value)).ok();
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
        "perspective" => {
            style.perspective = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "perspectiveorigin" => style.perspective_origin = Some(value.to_string()),
        "backfacevisibility" => {
            style.backface_visibility = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "transformstyle" => {
            style.transform_style = serde_json::from_value(serde_json::json!(value)).ok();
        }
        "maskrepeat" => {
            style.mask_repeat = serde_json::from_value(serde_json::json!(value)).ok();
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
}
