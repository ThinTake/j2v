//! Declaration mapping: lightningcss `Property` → `j2v_types::Style`.

use j2v_types::{apply_declaration_checked, style::Style};
use lightningcss::properties::Property;
use lightningcss::stylesheet::ParserOptions;

/// A declaration block split by cascade origin: normal declarations and
/// `!important` declarations are kept apart so the cascade can apply
/// `!important` rules above inline styles.
#[derive(Debug, Clone, Default)]
pub struct ParsedDeclarationBlock {
    pub normal: Style,
    pub important: Style,
    pub warnings: Vec<String>,
}

/// Rewrites a valid `transform-origin: <top|bottom> <left|right|center> <z>`
/// declaration into percentage form (`100% 100% <z>`), which lightningcss
/// leaves unparsed so the authored Z offset survives via the rescue path.
fn transform_origin_z_rewrite(value: &str) -> Option<String> {
    let tokens: Vec<&str> = value.split_whitespace().collect();
    if tokens.len() != 3 {
        return None;
    }
    let y_pct = match tokens[0].to_ascii_lowercase().as_str() {
        "top" => "0%",
        "bottom" => "100%",
        _ => return None,
    };
    let x_pct = match tokens[1].to_ascii_lowercase().as_str() {
        "left" => "0%",
        "right" => "100%",
        "center" => "50%",
        _ => return None,
    };
    if !j2v_types::style_string::is_valid_transform_origin_value(value) {
        return None;
    }
    Some(format!("{x_pct} {y_pct} {}", tokens[2]))
}

/// True when a `var()` fallback starts a `{...}` block but has trailing
/// tokens after it (invalid per CSS Variables; a fallback consisting of
/// exactly one brace block is valid and unwraps at substitution time).
fn has_invalid_var_brace_fallback(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    let Some(var_pos) = lower.find("var(") else {
        return false;
    };
    let rest = &value[var_pos + 4..];
    let Some(comma) = rest.find(',') else {
        return false;
    };
    let fallback = rest[comma + 1..].trim();
    let Some(stripped) = fallback.strip_prefix('{') else {
        return false;
    };
    // Find the matching close brace; anything beyond it (other than the
    // var()'s own closing paren) makes the fallback invalid.
    let bytes = stripped.as_bytes();
    let mut depth = 1i32;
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
                if depth == 0 {
                    let tail = stripped[idx + 1..].trim();
                    return !(tail.is_empty() || tail == ")");
                }
            }
            _ => {}
        }
    }
    false
}

/// Rejects `display` declarations repeating `list-item` (e.g.
/// `display: list-item list-item`), which `lightningcss` silently
/// deduplicates into a valid-looking `list-item` (`DisplayPair` stores it
/// as a bool). Returns the cleaned text plus one diagnostic per dropped
/// declaration. Scanner-based, like `remove_stray_semicolons_after_blocks`:
/// only matches `display:` at a declaration position (after `{`/`;`, or at
/// the top level for bare declaration strings), outside strings/comments.
/// shortcut: only the duplicate-`list-item` slip is pre-checked; other
/// invalid `display` shapes are already rejected by `lightningcss`.
pub(crate) fn strip_duplicate_list_item_display(
    src: &str,
    allow_top_level: bool,
) -> (String, Vec<String>) {
    let chars: Vec<char> = src.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut warnings = Vec::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut in_comment = false;
    let mut brace_depth = 0i32;
    let mut paren_depth = 0i32;
    let mut last_significant: Option<char> = None;
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if in_comment {
            out.push(ch);
            if ch == '*' && chars.get(i + 1) == Some(&'/') {
                out.push('/');
                i += 2;
                in_comment = false;
                continue;
            }
            i += 1;
            continue;
        }
        if let Some(q) = quote {
            out.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == q {
                quote = None;
                last_significant = Some(q);
            }
            i += 1;
            continue;
        }
        if ch == '/' && chars.get(i + 1) == Some(&'*') {
            out.push(ch);
            i += 1;
            in_comment = true;
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            out.push(ch);
            i += 1;
            continue;
        }
        let at_decl_pos = (allow_top_level && brace_depth == 0 && last_significant.is_none())
            || last_significant == Some('{')
            || last_significant == Some(';');
        if at_decl_pos && paren_depth == 0 && (brace_depth >= 1 || allow_top_level) {
            let rest_len = chars.len() - i;
            let matched_prop: Option<(&'static str, usize)> = if rest_len >= 7
                && chars[i..i + 7]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("display")
            {
                Some(("display", 7))
            } else if rest_len >= 23
                && chars[i..i + 23]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("border-bottom-right-radius")
            {
                Some(("border-bottom-right-radius", 23))
            } else if rest_len >= 21
                && chars[i..i + 21]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("border-bottom-left-radius")
            {
                Some(("border-bottom-left-radius", 21))
            } else if rest_len >= 20
                && chars[i..i + 20]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("border-top-right-radius")
            {
                Some(("border-top-right-radius", 20))
            } else if rest_len >= 19
                && chars[i..i + 19]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("border-top-left-radius")
            {
                Some(("border-top-left-radius", 19))
            } else if rest_len >= 17
                && chars[i..i + 17]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("grid-auto-columns")
            {
                Some(("grid-auto-columns", 17))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("justify-content")
            {
                Some(("justify-content", 15))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("overflow-inline")
            {
                Some(("overflow-inline", 15))
            } else if rest_len >= 14
                && chars[i..i + 14]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("grid-auto-rows")
            {
                Some(("grid-auto-rows", 14))
            } else if rest_len >= 14
                && chars[i..i + 14]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("overflow-block")
            {
                Some(("overflow-block", 14))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("border-radius")
            {
                Some(("border-radius", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("outline-style")
            {
                Some(("outline-style", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("justify-items")
            {
                Some(("justify-items", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("align-content")
            {
                Some(("align-content", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("grid-template")
            {
                Some(("grid-template", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("place-content")
            {
                Some(("place-content", 13))
            } else if rest_len >= 12
                && chars[i..i + 12]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("aspect-ratio")
            {
                Some(("aspect-ratio", 12))
            } else if rest_len >= 12
                && chars[i..i + 12]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("justify-self")
            {
                Some(("justify-self", 12))
            } else if rest_len >= 11
                && chars[i..i + 11]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("place-items")
            {
                Some(("place-items", 11))
            } else if rest_len >= 11
                && chars[i..i + 11]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("empty-cells")
            {
                Some(("empty-cells", 11))
            } else if rest_len >= 11
                && chars[i..i + 11]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("align-items")
            {
                Some(("align-items", 11))
            } else if rest_len >= 10
                && chars[i..i + 10]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("place-self")
            {
                Some(("place-self", 10))
            } else if rest_len >= 10
                && chars[i..i + 10]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("align-self")
            {
                Some(("align-self", 10))
            } else if rest_len >= 7
                && chars[i..i + 7]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("z-index")
            {
                Some(("z-index", 7))
            } else if rest_len >= 6
                && chars[i..i + 6]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("bottom")
            {
                Some(("bottom", 6))
            } else if rest_len >= 5
                && chars[i..i + 5]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("right")
            {
                Some(("right", 5))
            } else if rest_len >= 4
                && chars[i..i + 4]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("grid")
            {
                Some(("grid", 4))
            } else if rest_len >= 4
                && chars[i..i + 4]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("flex")
            {
                Some(("flex", 4))
            } else if rest_len >= 4
                && chars[i..i + 4]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("left")
            {
                Some(("left", 4))
            } else if rest_len >= 3
                && chars[i..i + 3]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("top")
            {
                Some(("top", 3))
            } else if rest_len >= 14
                && chars[i..i + 14]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-transform")
            {
                Some(("text-transform", 14))
            } else if rest_len >= 25
                && chars[i..i + 25]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-decoration-thickness")
            {
                Some(("text-decoration-thickness", 25))
            } else if rest_len >= 24
                && chars[i..i + 24]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-decoration-skip-ink")
            {
                Some(("text-decoration-skip-ink", 24))
            } else if rest_len >= 23
                && chars[i..i + 23]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-variation-settings")
            {
                Some(("font-variation-settings", 23))
            } else if rest_len >= 23
                && chars[i..i + 23]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-underline-position")
            {
                Some(("text-underline-position", 23))
            } else if rest_len >= 23
                && chars[i..i + 23]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("-webkit-text-fill-color")
            {
                Some(("-webkit-text-fill-color", 23))
            } else if rest_len >= 22
                && chars[i..i + 22]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-variant-ligatures")
            {
                Some(("font-variant-ligatures", 22))
            } else if rest_len >= 21
                && chars[i..i + 21]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-underline-offset")
            {
                Some(("text-underline-offset", 21))
            } else if rest_len >= 20
                && chars[i..i + 20]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-decoration-line")
            {
                Some(("text-decoration-line", 20))
            } else if rest_len >= 20
                && chars[i..i + 20]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("white-space-collapse")
            {
                Some(("white-space-collapse", 20))
            } else if rest_len >= 17
                && chars[i..i + 17]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-variant-caps")
            {
                Some(("font-variant-caps", 17))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-align-last")
            {
                Some(("text-align-last", 15))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-wrap-style")
            {
                Some(("text-wrap-style", 15))
            } else if rest_len >= 14
                && chars[i..i + 14]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-wrap-mode")
            {
                Some(("text-wrap-mode", 14))
            } else if rest_len >= 12
                && chars[i..i + 12]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-variant")
            {
                Some(("font-variant", 12))
            } else if rest_len >= 12
                && chars[i..i + 12]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-stretch")
            {
                Some(("font-stretch", 12))
            } else if rest_len >= 12
                && chars[i..i + 12]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-kerning")
            {
                Some(("font-kerning", 12))
            } else if rest_len >= 11
                && chars[i..i + 11]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-indent")
            {
                Some(("text-indent", 11))
            } else if rest_len >= 10
                && chars[i..i + 10]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font-width")
            {
                Some(("font-width", 10))
            } else if rest_len >= 8
                && chars[i..i + 8]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("tab-size")
            {
                Some(("tab-size", 8))
            } else if rest_len >= 4
                && chars[i..i + 4]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("font")
            {
                Some(("font", 4))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("backdrop-filter")
            {
                Some(("backdrop-filter", 15))
            } else if rest_len >= 18
                && chars[i..i + 18]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("perspective-origin")
            {
                Some(("perspective-origin", 18))
            } else if rest_len >= 16
                && chars[i..i + 16]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("image-rendering")
            {
                Some(("image-rendering", 16))
            } else if rest_len >= 16
                && chars[i..i + 16]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("transform-origin")
            {
                Some(("transform-origin", 16))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("object-position")
            {
                Some(("object-position", 15))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("background-size")
            {
                Some(("background-size", 15))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("mask-position")
            {
                Some(("mask-position", 13))
            } else if rest_len >= 11
                && chars[i..i + 11]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-shadow")
            {
                Some(("text-shadow", 11))
            } else if rest_len >= 10
                && chars[i..i + 10]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("box-shadow")
            {
                Some(("box-shadow", 10))
            } else if rest_len >= 9
                && chars[i..i + 9]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("clip-path")
            {
                Some(("clip-path", 9))
            } else if rest_len >= 9
                && chars[i..i + 9]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("mask-size")
            {
                Some(("mask-size", 9))
            } else if rest_len >= 9
                && chars[i..i + 9]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("flex-flow")
            {
                Some(("flex-flow", 9))
            } else if rest_len >= 9
                && chars[i..i + 9]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("word-wrap")
            {
                Some(("word-wrap", 9))
            } else if rest_len >= 9
                && chars[i..i + 9]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("container")
            {
                Some(("container", 9))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("offset-position")
            {
                Some(("offset-position", 15))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("offset-distance")
            {
                Some(("offset-distance", 15))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("offset-rotate")
            {
                Some(("offset-rotate", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("offset-anchor")
            {
                Some(("offset-anchor", 13))
            } else if rest_len >= 13
                && chars[i..i + 13]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("transform-box")
            {
                Some(("transform-box", 13))
            } else if rest_len >= 11
                && chars[i..i + 11]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("offset-path")
            {
                Some(("offset-path", 11))
            } else if rest_len >= 9
                && chars[i..i + 9]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("translate")
            {
                Some(("translate", 9))
            } else if rest_len >= 6
                && chars[i..i + 6]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("offset")
            {
                Some(("offset", 6))
            } else if rest_len >= 6
                && chars[i..i + 6]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("rotate")
            {
                Some(("rotate", 6))
            } else if rest_len >= 5
                && chars[i..i + 5]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("scale")
            {
                Some(("scale", 5))
            } else if rest_len >= 5
                && chars[i..i + 5]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("color")
            {
                Some(("color", 5))
            } else if rest_len >= 6
                && chars[i..i + 6]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("filter")
            {
                Some(("filter", 6))
            } else {
                None
            };
            if let Some((prop_name, prop_len)) = matched_prop {
                let mut j = i + prop_len;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && chars[j] == ':' && chars.get(j + 1) != Some(&':') {
                    let value_start = j + 1;
                    let mut k = value_start;
                    let mut depth = 0i32;
                    let mut in_sq = false;
                    let mut in_dq = false;
                    let mut esc = false;
                    while k < chars.len() {
                        let c = chars[k];
                        if in_sq || in_dq {
                            if esc {
                                esc = false;
                            } else if c == '\\' {
                                esc = true;
                            } else if (in_sq && c == '\'') || (in_dq && c == '"') {
                                in_sq = false;
                                in_dq = false;
                            }
                        } else {
                            match c {
                                '\'' => in_sq = true,
                                '"' => in_dq = true,
                                '(' => depth += 1,
                                ')' => {
                                    if depth > 0 {
                                        depth -= 1;
                                    }
                                }
                                ';' | '}' if depth == 0 => break,
                                _ => {}
                            }
                        }
                        k += 1;
                    }
                    let raw_val: String = chars[value_start..k].iter().collect();
                    let cleaned_val = raw_val
                        .trim()
                        .strip_suffix("!important")
                        .unwrap_or(raw_val.trim())
                        .trim_end_matches('!')
                        .trim();
                    let is_invalid = match prop_name {
                        "display" => {
                            let tokens: Vec<String> = cleaned_val
                                .split_whitespace()
                                .map(|t| t.to_ascii_lowercase())
                                .collect();
                            tokens.iter().filter(|t| t.as_str() == "list-item").count() > 1
                        }
                        "text-transform" => {
                            j2v_types::style::TextTransform::from_css_str(cleaned_val).is_none()
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_deferred_css_fn(cleaned_val)
                        }
                        "filter" | "backdrop-filter" => {
                            !j2v_types::style_string::is_valid_filter_list_strict(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        // Phase-1 strictness: `lightningcss` leniently
                        // rewrites unitless lengths to `px` (e.g.
                        // `border-radius: 4 / 5`, `flex: 2 3 4`), so the
                        // original declaration text is validated here,
                        // mirroring the lean parsers in `j2v-types`.
                        "flex" => {
                            !j2v_types::style_string::is_valid_flex_declaration_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "border-radius"
                        | "border-top-left-radius"
                        | "border-top-right-radius"
                        | "border-bottom-left-radius"
                        | "border-bottom-right-radius" => {
                            !j2v_types::style_string::is_valid_border_radius_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "aspect-ratio" => {
                            j2v_types::style::AspectRatio::parse_css(cleaned_val).is_none()
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !cleaned_val.contains('(')
                        }
                        "grid-auto-columns" | "grid-auto-rows" => {
                            !j2v_types::style_string::is_valid_grid_auto_track_list(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "top" | "right" | "bottom" | "left" => {
                            let t = cleaned_val.trim();
                            t.parse::<f32>().is_ok_and(|n| n != 0.0)
                        }
                        "z-index" => {
                            !j2v_types::style_string::is_valid_z_index_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "outline-style" => cleaned_val.eq_ignore_ascii_case("hidden"),
                        // Phase-2 strictness on original text: `lightningcss`
                        // leniently accepts/reserializes several invalid
                        // forms (3-value positions, negative sizes, unitless
                        // shape radii, var() brace fallbacks).
                        "object-position" => {
                            !j2v_types::style_string::is_valid_object_position_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "perspective-origin" => {
                            !j2v_types::style_string::is_valid_perspective_origin_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "transform-origin" => {
                            !j2v_types::style_string::is_valid_transform_origin_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "mask-position" => {
                            !j2v_types::style_string::is_valid_mask_position_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "background-size" | "mask-size" => {
                            !j2v_types::style_string::is_valid_background_size_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "clip-path" => {
                            // `shape()` is a draft function passed through
                            // verbatim only when it arrived via var()
                            // substitution (handled by the var guard).
                            let is_shape_fn = cleaned_val
                                .trim_start()
                                .to_ascii_lowercase()
                                .starts_with("shape(");
                            (is_shape_fn
                                || !j2v_types::style_string::is_valid_clip_path_value(cleaned_val))
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "box-shadow" => {
                            (!j2v_types::style_string::is_valid_box_shadow_value(cleaned_val)
                                || j2v_types::style_string::shadow_has_negative_blur_literal(
                                    cleaned_val, false,
                                ))
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "text-shadow" => {
                            (!j2v_types::style_string::is_valid_text_shadow_value(cleaned_val)
                                || j2v_types::style_string::shadow_has_negative_blur_literal(
                                    cleaned_val, true,
                                ))
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "color" => has_invalid_var_brace_fallback(cleaned_val),
                        "text-decoration-thickness" => {
                            // Authored-value strictness (`lightningcss`
                            // reprints unitless numbers as px dimensions):
                            // negatives parse (clamped at computed time),
                            // unitless/garbage tokens do not.
                            let mut scratch = Style::default();
                            !j2v_types::apply_declaration_checked(
                                &mut scratch,
                                prop_name,
                                cleaned_val,
                            ) && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "align-items"
                        | "align-self"
                        | "align-content"
                        | "justify-content"
                        | "justify-items"
                        | "justify-self" => {
                            let nk = prop_name
                                .replace(['-', '_'], "")
                                .to_ascii_lowercase();
                            !j2v_types::style_string::is_valid_align_value(&nk, cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_deferred_css_fn(cleaned_val)
                        }
                        "flex-flow" => {
                            !j2v_types::style_string::is_valid_flex_flow_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "place-content" | "place-items" | "place-self" => {
                            let (align_norm, justify_norm) = match prop_name {
                                "place-content" => ("aligncontent", "justifycontent"),
                                "place-items" => ("alignitems", "justifyitems"),
                                _ => ("alignself", "justifyself"),
                            };
                            !j2v_types::style_string::is_valid_place_value(
                                align_norm,
                                justify_norm,
                                cleaned_val,
                            ) && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "grid-template" => {
                            !j2v_types::style_string::is_valid_grid_template_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "grid" => {
                            !j2v_types::style_string::is_valid_grid_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "container" => {
                            !j2v_types::style_string::is_valid_container_value(cleaned_val)
                                && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "overflow-inline"
                        | "overflow-block"
                        | "word-wrap"
                        | "image-rendering"
                        | "empty-cells" => {
                            let mut scratch = Style::default();
                            !j2v_types::apply_declaration_checked(
                                &mut scratch,
                                prop_name,
                                cleaned_val,
                            ) && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        "translate"
                        | "scale"
                        | "rotate"
                        | "transform-box"
                        | "offset"
                        | "offset-path"
                        | "offset-distance"
                        | "offset-rotate"
                        | "offset-anchor"
                        | "offset-position" => {
                            let mut scratch = Style::default();
                            !j2v_types::apply_declaration_checked(
                                &mut scratch,
                                prop_name,
                                cleaned_val,
                            ) && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        // Phase 7: same strict authored-text gate for the
                        // background-origin/position, border-image and
                        // mask longhands (var() deferral stays untouched).
                        "background-origin"
                        | "background-position-x"
                        | "background-position-y"
                        | "border-image"
                        | "border-image-source"
                        | "border-image-slice"
                        | "border-image-width"
                        | "border-image-outset"
                        | "border-image-repeat"
                        | "mask-clip"
                        | "mask-origin"
                        | "mask-mode"
                        | "mask-composite" => {
                            let mut scratch = Style::default();
                            !j2v_types::apply_declaration_checked(
                                &mut scratch,
                                prop_name,
                                cleaned_val,
                            ) && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        // Phase 6: validate authored text with the lean
                        // typed parsers (lightningcss leniently accepts
                        // several invalid forms, e.g. unitless lengths).
                        "font"
                        | "font-stretch"
                        | "font-width"
                        | "font-kerning"
                        | "font-variant"
                        | "font-variant-caps"
                        | "font-variant-ligatures"
                        | "font-variation-settings"
                        | "text-indent"
                        | "text-align-last"
                        | "text-decoration-line"
                        | "text-underline-offset"
                        | "text-underline-position"
                        | "text-decoration-skip-ink"
                        | "text-wrap-mode"
                        | "text-wrap-style"
                        | "white-space-collapse"
                        | "tab-size"
                        | "-webkit-text-fill-color" => {
                            let mut scratch = Style::default();
                            !j2v_types::apply_declaration_checked(
                                &mut scratch,
                                prop_name,
                                cleaned_val,
                            ) && j2v_types::parse_css_wide_keyword(cleaned_val).is_none()
                                && !j2v_types::css_math::contains_var_fn(cleaned_val)
                        }
                        _ => false,
                    };
                    // `transform-origin: <y-kw> <x-kw> <z>` misparses in
                    // lightningcss as an x-offset position; rewrite to the
                    // equivalent percentage form it leaves unparsed (the
                    // lean rescue path then stores the authored Z offset).
                    if !is_invalid && prop_name == "transform-origin" {
                        if let Some(new_val) = transform_origin_z_rewrite(cleaned_val) {
                            out.extend("transform-origin: ".chars());
                            out.extend(new_val.chars());
                            if raw_val.contains("!important") {
                                out.extend(" !important".chars());
                            }
                            i = k;
                            continue;
                        }
                    }
                    if is_invalid {
                        warnings.push(format!(
                            "invalid value for CSS property '{prop_name}' (ignored)"
                        ));
                        i = if k < chars.len() && chars[k] == ';' {
                            k + 1
                        } else {
                            k
                        };
                        last_significant = Some(';');
                        continue;
                    }
                }
            }
        }
        match ch {
            '{' => brace_depth += 1,
            '}' => brace_depth -= 1,
            '(' => paren_depth += 1,
            ')' => {
                if paren_depth > 0 {
                    paren_depth -= 1;
                }
            }
            _ => {}
        }
        out.push(ch);
        if !ch.is_whitespace() {
            last_significant = Some(ch);
        }
        i += 1;
    }
    (out.into_iter().collect(), warnings)
}

pub fn style_from_declaration_str(s: &str) -> (Style, Vec<String>) {
    let mut warnings = Vec::new();
    let mut style = Style::default();
    let (s_clean, strip_warnings) = strip_duplicate_list_item_display(s, true);
    warnings.extend(strip_warnings);
    let s = s_clean.as_str();
    match lightningcss::declaration::DeclarationBlock::parse_string(s, ParserOptions::default()) {
        Ok(block) => {
            let parsed = parse_declaration_block(&block);
            warnings.extend(parsed.warnings);
            style = parsed.normal;
            // Lean parser fills properties lightningcss dropped (e.g.
            // non-standard names); `!important` still wins last.
            if let Ok(lean) = j2v_types::parse_inline_style_str(s) {
                style.fill_missing(&lean);
            }
            style.merge_overlay(&parsed.important);
        }
        Err(e) => {
            warnings.push(format!("CSS parse error: {e:?}"));
            if let Ok(lean) = j2v_types::parse_inline_style_str(s) {
                style = lean;
            }
        }
    }
    (style, warnings)
}

pub fn parse_declaration_block(
    block: &lightningcss::declaration::DeclarationBlock<'_>,
) -> ParsedDeclarationBlock {
    let mut out = ParsedDeclarationBlock::default();
    apply_props(&block.declarations, &mut out.normal, &mut out.warnings);
    expand_shorthands(&mut out.normal);
    apply_props(
        &block.important_declarations,
        &mut out.important,
        &mut out.warnings,
    );
    expand_shorthands(&mut out.important);
    out
}

fn apply_props(props: &[Property<'_>], dst: &mut Style, warnings: &mut Vec<String>) {
    use lightningcss::printer::PrinterOptions;
    for prop in props {
        // Classify first: unknown names and unparseable values get distinct
        // diagnostics instead of one "unmapped" bucket. `Property::Custom`
        // carries unknown (or `--*`) names, `Property::Unparsed` a known
        // property whose value failed typed parsing.
        match prop {
            // `lightningcss` surfaces `content` as a Custom property; let it
            // fall through to the generic arm below, which maps it onto
            // `Style.content` via `apply_declaration_checked`.
            Property::Custom(custom)
                if !custom.name.as_ref().starts_with("--")
                    && !custom.name.as_ref().eq_ignore_ascii_case("content")
                    && !custom.name.as_ref().eq_ignore_ascii_case("all")
                    && !j2v_types::style_string::is_logical_property_name(custom.name.as_ref()) =>
            {
                // A J2V-known property `lightningcss` left unparsed with a
                // CSS-wide keyword value still captures via the typed path.
                let text = prop
                    .to_css_string(false, PrinterOptions::default())
                    .unwrap_or_default();
                if let Some((name, value)) = text.split_once(':') {
                    if apply_declaration_checked(dst, name.trim(), value.trim()) {
                        // Relative-unit math on narrowed properties
                        // (`baseline-shift: calc(10px - 0.5em)`) must
                        // re-resolve in the computed pass against the
                        // node's own font size, not at parse time.
                        if value_has_relative_unit_math(value.trim()) {
                            dst.raw_css_decls
                                .insert(name.trim().to_string(), value.trim().to_string());
                        }
                        continue;
                    }
                }
                warnings.push(format!(
                    "unknown CSS property '{}' (ignored)",
                    custom.name.as_ref()
                ));
                continue;
            }
            Property::Custom(custom) if custom.name.as_ref().starts_with("--") => {
                // Custom properties (`--*`): capture into `custom_properties`
                // for load-time inheritance/resolution in `computed.rs`.
                let text = prop
                    .to_css_string(false, PrinterOptions::default())
                    .unwrap_or_default();
                if let Some((name, value)) = text.split_once(':') {
                    dst.custom_properties
                        .insert(name.trim().to_string(), value.trim().to_string());
                }
                continue;
            }
            Property::Unparsed(unparsed) => {
                let text = prop
                    .to_css_string(false, PrinterOptions::default())
                    .unwrap_or_default();
                if let Some((name, value)) = text.split_once(':') {
                    if j2v_types::css_math::contains_deferred_css_fn(value) {
                        let norm_prop = name
                            .trim()
                            .to_ascii_lowercase()
                            .replace(['-', '_'], "");
                        let needs_strict_check = !j2v_types::css_math::contains_var_fn(value)
                            && matches!(
                                norm_prop.as_str(),
                                "filter"
                                    | "backdropfilter"
                                    | "gridtemplatecolumns"
                                    | "gridtemplaterows"
                            );
                        if !needs_strict_check
                            || apply_declaration_checked(dst, name.trim(), value.trim())
                        {
                            dst.raw_css_decls
                                .insert(name.trim().to_string(), value.trim().to_string());
                            continue;
                        }
                    }
                    // `lightningcss` cannot type `inherit`/`initial`/… for
                    // every property; capture CSS-wide keywords (incl.
                    // `all`) into `css_keywords` instead of warning.
                    if j2v_types::parse_css_wide_keyword(value).is_some() {
                        apply_declaration_checked(dst, name.trim(), value.trim());
                        continue;
                    }
                    // `lightningcss`'s grammar lags for newer typed forms
                    // (e.g. percentage `letter-spacing`); the lean typed
                    // parsers in `j2v-types` are strict for these properties,
                    // so rescue values they accept.
                    // Alignment rescue is single-token only: two-token
                    // safe/unsafe forms that `lightningcss` rejects are
                    // invalid combos, while valid ones arrive typed.
                    let align_norm = name
                        .trim()
                        .to_ascii_lowercase()
                        .replace(['-', '_'], "");
                    let is_align_prop = matches!(
                        align_norm.as_str(),
                        "justifycontent"
                            | "alignitems"
                            | "alignself"
                            | "aligncontent"
                            | "justifyitems"
                            | "justifyself"
                    );
                    let single_token = !value.trim().contains(char::is_whitespace);
                    let is_clip_shape = align_norm == "clippath" && {
                        let vlow = value.trim().to_ascii_lowercase();
                        vlow.starts_with("xywh(")
                            || vlow.starts_with("rect(")
                            || vlow.starts_with("path(")
                    };
                    let is_bg_img = (align_norm == "backgroundimage"
                        || align_norm == "maskimage"
                        || align_norm == "liststyleimage"
                        || align_norm == "mask")
                        && {
                            let vlow = value.trim().to_ascii_lowercase();
                            vlow.starts_with("light-dark(") || vlow.starts_with("image(")
                        };
                    if (is_rescuable_typed_property(name.trim()) || is_clip_shape || is_bg_img)
                        && (!is_align_prop
                            || single_token
                            || j2v_types::style_string::is_valid_align_value(
                                &align_norm,
                                value.trim(),
                            ))
                        && !(align_norm == "clippath"
                            && value.trim().to_ascii_lowercase().starts_with("shape("))
                        && apply_declaration_checked(dst, name.trim(), value.trim())
                    {
                        continue;
                    }
                }
                let name = unparsed.property_id.name();
                warnings.push(format!(
                    "invalid value for CSS property '{}' (ignored)",
                    name
                ));
                continue;
            }
            _ => {}
        }
        let text = prop
            .to_css_string(false, PrinterOptions::default())
            .unwrap_or_else(|_| format!("{prop:?}"));
        if let Some((name, value)) = text.split_once(':') {
            let name = name.trim();
            let value = value.trim();
            // Math containing relative units (`calc(10px + 0.5em)`) must
            // resolve in the computed pass against the node's font size,
            // not here with a root-font fallback. Defer it like `var()`.
            if value_has_relative_unit_math(value) {
                let nk = name.to_ascii_lowercase().replace(['-', '_'], "");
                dst.css_keywords.retain(|k, _| {
                    k.to_ascii_lowercase().replace(['-', '_'], "") != nk
                });
                dst.raw_css_decls
                    .insert(name.to_string(), value.to_string());
            } else if !apply_declaration_checked(dst, name, value) {
                if name.eq_ignore_ascii_case("border-image") && value.is_empty() {
                    // `lightningcss` serializes an all-initial `border-image`
                    // (source `none`, slice 100%, width 1, outset 0, repeat
                    // stretch) as an empty value; restore the initials.
                    let _ = apply_declaration_checked(dst, "border-image", "none");
                } else if j2v_types::css_math::contains_deferred_css_fn(value) {
                    dst.raw_css_decls.insert(name.to_string(), value.to_string());
                } else {
                    warnings.push(format!(
                        "CSS property '{}' is not supported in style strings; use the object form instead",
                        name
                    ));
                    apply_raw_fallback(dst, name, value);
                }
            }
        } else {
            warnings.push(format!("could not serialize property: {prop:?}"));
        }
    }
}

/// True when a deferred-math value contains a relative-unit dimension
/// (`em`, `rem`, viewport units, container units, …) whose resolution
/// depends on computed-style context.
fn value_has_relative_unit_math(value: &str) -> bool {
    if !j2v_types::css_math::contains_deferred_css_fn(value) {
        return false;
    }
    const REL_UNITS: [&str; 19] = [
        "em", "rem", "vw", "vh", "vmin", "vmax", "svw", "svh", "lvw", "lvh", "dvw", "dvh", "ch",
        "ex", "lh", "rlh", "cqw", "cqh", "cqi",
    ];
    let chars: Vec<char> = value.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i].is_ascii_digit()
            || (chars[i] == '.' && chars.get(i + 1).is_some_and(|c| c.is_ascii_digit()))
        {
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                i += 1;
            }
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '%') {
                i += 1;
            }
            if start == i {
                continue;
            }
            let unit: String = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
            if REL_UNITS.contains(&unit.as_str()) {
                return true;
            }
        } else {
            i += 1;
        }
    }
    false
}

/// Properties whose lean typed parsers are strict enough to rescue values
/// `lightningcss` left unparsed (typed length/number properties only;
/// free-form string properties stay rejected).
fn is_rescuable_typed_property(name: &str) -> bool {
    let nk = name.trim().to_ascii_lowercase().replace(['-', '_'], "");
    matches!(
        nk.as_str(),
        "width"
            | "height"
            | "minwidth"
            | "minheight"
            | "maxwidth"
            | "maxheight"
            | "flexbasis"
            | "padding"
            | "paddingtop"
            | "paddingright"
            | "paddingbottom"
            | "paddingleft"
            | "gap"
            | "rowgap"
            | "columngap"
            | "gridgap"
            | "gridrowgap"
            | "gridcolumngap"
            | "letterspacing"
            | "wordspacing"
            | "lineheight"
            | "fontsize"
            | "fontweight"
            | "opacity"
            | "zindex"
            | "borderradius"
            | "bordertopleftradius"
            | "bordertoprightradius"
            | "borderbottomleftradius"
            | "borderbottomrightradius"
            | "borderwidth"
            | "bordertopwidth"
            | "borderrightwidth"
            | "borderbottomwidth"
            | "borderleftwidth"
            | "outlinewidth"
            | "textwrap"
            | "texttransform"
            | "overflow"
            | "filter"
            | "backdropfilter"
            | "gridtemplatecolumns"
            | "gridtemplaterows"
            | "verticalalign"
            | "aspectratio"
            | "gridautocolumns"
            | "gridautorows"
            | "flex"
            | "objectfit"
            | "outlinestyle"
            | "color"
            | "backgroundcolor"
            | "bordercolor"
            | "bordertopcolor"
            | "borderrightcolor"
            | "borderbottomcolor"
            | "borderleftcolor"
            | "outlinecolor"
            | "textdecorationcolor"
            | "textstrokecolor"
            | "boxshadow"
            | "textshadow"
            | "transformorigin"
            | "perspectiveorigin"
            | "objectposition"
            | "clippath"
            | "backgroundsize"
            | "masksize"
            | "maskposition"
            | "maskrepeat"
            | "backgroundrepeat"
            | "backgroundclip"
            | "backgroundblendmode"
            | "backgroundposition"
            | "backgroundorigin"
            | "backgroundpositionx"
            | "backgroundpositiony"
            | "borderimage"
            | "borderimagesource"
            | "borderimageslice"
            | "borderimagewidth"
            | "borderimageoutset"
            | "borderimagerepeat"
            | "maskclip"
            | "maskorigin"
            | "maskmode"
            | "maskcomposite"
            | "mask"
            | "top"
            | "right"
            | "bottom"
            | "left"
            | "justifycontent"
            | "alignitems"
            | "alignself"
            | "aligncontent"
            | "justifyitems"
            | "justifyself"
            | "flexflow"
            | "placecontent"
            | "placeitems"
            | "placeself"
            | "grid"
            | "gridtemplate"
            | "overflowinline"
            | "overflowblock"
            | "container"
            | "wordwrap"
            | "imagerendering"
            | "emptycells"
            | "translate"
            | "scale"
            | "rotate"
            | "transformbox"
            | "offset"
            | "offsetpath"
            | "offsetdistance"
            | "offsetrotate"
            | "offsetanchor"
            | "offsetposition"
            | "font"
            | "fontstretch"
            | "fontwidth"
            | "fontkerning"
            | "fontvariant"
            | "fontvariantcaps"
            | "fontvariantligatures"
            | "fontvariationsettings"
            | "textindent"
            | "textalignlast"
            | "textdecorationline"
            | "textunderlineoffset"
            | "textunderlineposition"
            | "textdecorationskipink"
            | "textwrapmode"
            | "textwrapstyle"
            | "whitespacecollapse"
            | "tabsize"
            | "webkittextfillcolor"
    )
}

fn apply_raw_fallback(style: &mut Style, name: &str, value: &str) {
    match name.to_ascii_lowercase().as_str() {
        "background" => {
            if style.background.is_none() {
                style.background = Some(value.to_string());
            }
        }
        "border" => {
            if style.border.is_none() {
                style.border = Some(value.to_string());
            }
        }
        "outline" => {
            if style.outline.is_none() {
                style.outline = Some(value.to_string());
            }
        }
        "box-shadow" => {
            if style.box_shadow.is_none() {
                style.box_shadow = Some(value.to_string());
            }
        }
        "text-shadow" => {
            if style.text_shadow.is_none() {
                style.text_shadow = Some(value.to_string());
            }
        }
        _ => {}
    }
}

pub fn expand_shorthands(style: &mut Style) {
    if let Some(border) = style.border.clone() {
        let (w, s, c) = split_border_shorthand(&border);
        if style.border_width.is_none() {
            style.border_width = w;
        }
        if style.border_style.is_none() {
            style.border_style = s;
        }
        if style.border_color.is_none() {
            style.border_color = c;
        }
    }
    // Directional borders.
    let apply_dir = |raw: Option<String>,
                         w: &mut Option<j2v_types::values::LengthPercentage>,
                         c: &mut Option<j2v_types::values::Color>,
                         s: &mut Option<j2v_types::style::BorderStyle>| {
        if let Some(r) = raw {
            let (bw, bs, bc) = split_border_shorthand(&r);
            if w.is_none() {
                *w = bw;
            }
            if s.is_none() {
                *s = bs;
            }
            if c.is_none() {
                *c = bc;
            }
        }
    };
    // Borrow dance: clone first.
    let (bt, br, bb, bl) = (
        style.border_top.clone(),
        style.border_right.clone(),
        style.border_bottom.clone(),
        style.border_left.clone(),
    );
    apply_dir(bt, &mut style.border_top_width, &mut style.border_top_color, &mut style.border_top_style);
    apply_dir(br, &mut style.border_right_width, &mut style.border_right_color, &mut style.border_right_style);
    apply_dir(bb, &mut style.border_bottom_width, &mut style.border_bottom_color, &mut style.border_bottom_style);
    apply_dir(bl, &mut style.border_left_width, &mut style.border_left_color, &mut style.border_left_style);

    if let Some(outline) = style.outline.clone() {
        let (w, s, c) = split_border_shorthand(&outline);
        if style.outline_width.is_none() {
            style.outline_width = w;
        }
        if style.outline_style.is_none() {
            style.outline_style = s;
        }
        if style.outline_color.is_none() {
            style.outline_color = c;
        }
    }
}

fn split_border_shorthand(
    raw: &str,
) -> (
    Option<j2v_types::values::LengthPercentage>,
    Option<j2v_types::style::BorderStyle>,
    Option<j2v_types::values::Color>,
) {
    use j2v_types::values::Color;
    let mut width = None;
    let mut bstyle = None;
    let mut color = None;
    for tok in split_tokens(raw) {
        if width.is_none() {
            if let Ok(lp) = j2v_types::values::parse_length_token(&tok) {
                width = Some(lp);
                continue;
            }
            match tok.to_ascii_lowercase().as_str() {
                "thin" => {
                    width = Some(j2v_types::values::LengthPercentage::Points(1.0));
                    continue;
                }
                "medium" => {
                    width = Some(j2v_types::values::LengthPercentage::Points(3.0));
                    continue;
                }
                "thick" => {
                    width = Some(j2v_types::values::LengthPercentage::Points(5.0));
                    continue;
                }
                _ => {}
            }
        }
        if bstyle.is_none() {
            if let Some(st) = j2v_types::style::BorderStyle::from_str_loose(&tok) {
                bstyle = Some(st);
                continue;
            }
        }
        if color.is_none() {
            if let Some(c) = Color::parse(&tok) {
                color = Some(c);
            }
        }
    }
    (width, bstyle, color)
}

fn split_tokens(s: &str) -> Vec<String> {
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

#[cfg(test)]
mod tests {
    use super::{strip_duplicate_list_item_display, style_from_declaration_str};

    #[test]
    fn preserves_runtime_time_vars_and_el_helpers() {
        let (style, warnings) = style_from_declaration_str(
            "transform: translateX(calc(var(--j2v-time) * 100px)); \
             opacity: var(--j2v-progress); \
             width: calc(el('card', 'width') * 0.5); \
             left: el(\"card\", \"right\");",
        );
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        let transform = style.raw_css_decls.get("transform").map(String::as_str).unwrap_or("");
        assert!(transform.contains("var(--j2v-time)"), "transform: {transform}");
        assert!(transform.contains("100px"), "transform: {transform}");
        let opacity = style.raw_css_decls.get("opacity").map(String::as_str).unwrap_or("");
        assert!(opacity.contains("var(--j2v-progress)"), "opacity: {opacity}");
        let width = style.raw_css_decls.get("width").map(String::as_str).unwrap_or("");
        assert!(width.contains("el(") && width.contains("card") && width.contains("width"), "width: {width}");
        let left = style.raw_css_decls.get("left").map(String::as_str).unwrap_or("");
        assert!(left.contains("el(") && left.contains("card") && left.contains("right"), "left: {left}");
        let mut node = j2v_types::node::Node {
            tag: "div".to_string(),
            style: Some(style),
            ..Default::default()
        };
        let ctx = j2v_types::computed::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
        let computed = node.style.as_ref().unwrap();
        assert!(computed.raw_css_decls.contains_key("transform"));
        assert!(computed.raw_css_decls.contains_key("opacity"));
        assert!(computed.raw_css_decls.contains_key("width"));
        assert!(computed.raw_css_decls.contains_key("left"));
    }

    #[test]
    fn strips_duplicate_list_item_display_declarations() {
        let (cleaned, warnings) =
            strip_duplicate_list_item_display(".t { display: list-item list-item; color: red; }", false);
        assert_eq!(warnings.len(), 1);
        assert!(!cleaned.contains("list-item"), "{cleaned}");
        assert!(cleaned.contains("color: red"), "{cleaned}");

        let (kept, warnings) =
            strip_duplicate_list_item_display(".t { display: list-item block; }", false);
        assert!(warnings.is_empty());
        assert!(kept.contains("list-item block"), "{kept}");
    }

    #[test]
    fn preserves_var_in_filter_backdrop_filter_and_grid_template() {
        let (cleaned, warnings) = strip_duplicate_list_item_display(
            ".t { filter: var(--f); backdrop-filter: var(--bf); }",
            false,
        );
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert!(cleaned.contains("filter: var(--f)"), "{cleaned}");
        assert!(cleaned.contains("backdrop-filter: var(--bf)"), "{cleaned}");

        let (style, warnings) = style_from_declaration_str(
            "--f: blur(4px); --bf: brightness(0.8); --cols: 1fr 2fr; \
             filter: var(--f); backdrop-filter: var(--bf); grid-template-columns: var(--cols);",
        );
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(
            style.raw_css_decls.get("filter").map(String::as_str),
            Some("var(--f)")
        );
        assert_eq!(
            style.raw_css_decls.get("backdrop-filter").map(String::as_str),
            Some("var(--bf)")
        );
        assert_eq!(
            style
                .raw_css_decls
                .get("grid-template-columns")
                .map(String::as_str),
            Some("var(--cols)")
        );

        let mut node = j2v_types::node::Node {
            tag: "div".to_string(),
            style: Some(style),
            ..Default::default()
        };
        let ctx = j2v_types::computed::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
        let computed = node.style.as_ref().unwrap();
        assert_eq!(computed.filter.as_deref(), Some("blur(4px)"));
        assert_eq!(computed.backdrop_filter.as_deref(), Some("brightness(.8)"));
        assert_eq!(computed.grid_template_columns.as_deref(), Some("1fr 2fr"));

        // Invalid concrete filter values must still be rejected.
        let (bad_style, bad_warnings) = style_from_declaration_str("filter: blur(-5px);");
        assert_eq!(bad_style.filter, None);
        assert!(!bad_warnings.is_empty());
    }

    #[test]
    fn phase6_properties_survive_stylesheet_path_and_var_defers() {
        // Valid Phase-6 declarations land on typed fields.
        let (style, warnings) = style_from_declaration_str(
            "font-variant-ligatures: no-common-ligatures historical-ligatures; \
             font-variation-settings: \"slnt\" -12, \"wght\" 640; \
             text-underline-offset: 3px; tab-size: 2; \
             -webkit-text-fill-color: rgb(1, 2, 3);",
        );
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        assert_eq!(
            style.font_variant_ligatures.map(|l| l.as_css_str()),
            Some("no-common-ligatures historical-ligatures".to_string())
        );
        assert_eq!(
            style.font_variation_settings.as_deref(),
            Some("\"slnt\" -12, \"wght\" 640")
        );
        assert_eq!(
            style.text_underline_offset,
            Some(j2v_types::style::TextUnderlineOffset::Length(
                j2v_types::LengthPercentage::Points(3.0)
            ))
        );
        assert_eq!(style.tab_size, Some(j2v_types::style::TabSize::Number(2.0)));
        let fill = style.webkit_text_fill_color.expect("fill recorded");
        assert_eq!(
            (
                (fill.r * 255.0).round() as i32,
                (fill.g * 255.0).round() as i32,
                (fill.b * 255.0).round() as i32
            ),
            (1, 2, 3)
        );

        // Invalid authored values are stripped with a warning, not
        // leniently reserialized by the stylesheet parser.
        for bad in [
            ".t { tab-size: -20; color: red; }",
            ".t { text-indent: 10; color: red; }",
            ".t { font-variant-ligatures: common-ligatures no-common-ligatures; color: red; }",
            ".t { font: italic oblique xx-small serif; color: red; }",
        ] {
            let (cleaned, warnings) = strip_duplicate_list_item_display(bad, false);
            assert_eq!(warnings.len(), 1, "{bad}: {warnings:?}");
            assert!(cleaned.contains("color: red"), "{bad}: {cleaned}");
        }

        // var() deferral is never stripped and resolves at computed time,
        // leaving no raw declarations behind.
        let (style, warnings) =
            style_from_declaration_str("--lig: none; font-variant-ligatures: var(--lig);");
        assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
        let mut node = j2v_types::node::Node {
            tag: "div".to_string(),
            style: Some(style),
            ..Default::default()
        };
        let ctx = j2v_types::computed::StyleContext::new(800.0, 600.0, 16.0);
        j2v_types::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
        let computed = node.style.as_ref().unwrap();
        assert_eq!(
            computed.font_variant_ligatures,
            Some(j2v_types::style::FontVariantLigatures::NoneAll)
        );
        assert!(
            computed.raw_css_decls.is_empty(),
            "raw decls consumed: {:?}",
            computed.raw_css_decls
        );
    }

    #[test]
    fn strips_phase1_invalid_declarations_before_lightningcss() {
        for (css, needle) in [
            (".t { flex: 2 3 4; color: red; }", "flex"),
            (".t { flex: -1; color: red; }", "flex"),
            (".t { border-radius: 4 / 5; color: red; }", "border-radius"),
            (".t { aspect-ratio: 16 / -9; color: red; }", "aspect-ratio"),
            (".t { grid-auto-columns: -1px; color: red; }", "grid-auto-columns"),
            (".t { left: 60; color: red; }", "left"),
            (".t { z-index: clamp(10, none, 20); color: red; }", "z-index"),
            (".t { outline-style: hidden; color: red; }", "outline-style"),
            (".t { align-items: safe stretch; color: red; }", "align-items"),
            (
                ".t { text-decoration-thickness: -10; color: red; }",
                "text-decoration-thickness",
            ),
            (
                ".t { text-decoration-thickness: 60002020; color: red; }",
                "text-decoration-thickness",
            ),
        ] {
            let (cleaned, warnings) = strip_duplicate_list_item_display(css, false);
            assert_eq!(warnings.len(), 1, "{css}: {warnings:?}");
            assert!(warnings[0].contains(needle), "{css}: {}", warnings[0]);
            assert!(cleaned.contains("color: red"), "{css}: {cleaned}");
            assert!(!cleaned.contains(needle), "{css}: {cleaned}");
        }
        // Valid forms survive untouched.
        for css in [
            ".t { flex: 1 1 calc(-10em); }",
            ".t { flex: calc(-1) calc(-1) 0; }",
            ".t { border-radius: 1px 2% / 3px; }",
            ".t { aspect-ratio: auto 16 / 9; }",
            ".t { z-index: clamp(none, 30, 33); }",
            ".t { align-items: safe flex-start; }",
            ".t { align-items: unsafe normal; }",
            ".t { justify-items: legacy left; }",
            ".t { outline-style: auto; }",
            ".t { left: 0; }",
            ".t { text-decoration-thickness: -10px; }",
            ".t { text-decoration-thickness: auto; }",
            ".t { text-decoration-thickness: calc(-50em + 13px); }",
        ] {
            let (_cleaned, warnings) = strip_duplicate_list_item_display(css, false);
            assert!(warnings.is_empty(), "{css}: {warnings:?}");
        }
    }

    #[test]
    fn phase1_values_round_trip_through_declaration_parser() {
        let (style, warnings) = style_from_declaration_str(
            "border-radius: 1px 2% 3px 4% / 5px; aspect-ratio: auto; flex: 1 1 calc(-10em);",
        );
        assert!(warnings.is_empty(), "{warnings:?}");
        assert!(style.border_top_left_radius.is_some());
        assert!(style.border_top_left_radius_y.is_some());
        assert!(style.aspect_ratio.is_some());
        assert!(style.flex.is_some());

        let (style, _warnings) = style_from_declaration_str("object-fit: scale-down;");
        assert_eq!(
            style.object_fit.map(|f| format!("{f:?}")),
            Some("ScaleDown".to_string())
        );
        let (style, _warnings) = style_from_declaration_str("outline-style: auto;");
        assert_eq!(
            style.outline_style.map(|s| format!("{s:?}")),
            Some("Auto".to_string())
        );
    }

    #[test]
    fn phase2_values_round_trip_through_declaration_parser() {
        // Z-offset transform-origin survives the lightningcss misparse via
        // the scanner rewrite + lean rescue.
        let (style, warnings) = style_from_declaration_str("transform-origin: bottom right 7px;");
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(style.transform_origin.as_deref(), Some("100% 100% 7px"));

        let (style, _warnings) = style_from_declaration_str("box-shadow: none;");
        assert_eq!(style.box_shadow.as_deref(), Some("none"));
        let (style, _warnings) = style_from_declaration_str("text-shadow: none;");
        assert_eq!(style.text_shadow.as_deref(), Some("none"));

        let (style, _warnings) =
            style_from_declaration_str("clip-path: ellipse(60% closest-side at 50% 50%);");
        assert!(style.clip_path.is_some(), "ellipse with at must survive: {style:?}");

        // Invalid originals are stripped before lightningcss sees them.
        for (css, needle) in [
            (".t { object-position: auto; color: red; }", "object-position"),
            (".t { object-position: left 4px top; color: red; }", "object-position"),
            (".t { transform-origin: bottom 10% right 20%; color: red; }", "transform-origin"),
            (".t { background-size: -1px; color: red; }", "background-size"),
            (".t { clip-path: circle(-10px at 20px 30px); color: red; }", "clip-path"),
            (".t { box-shadow: 1px 1px -1px; color: red; }", "box-shadow"),
            (".t { clip-path: shape(from 0px 0px, line to 10px 10px); color: red; }", "clip-path"),
        ] {
            let (cleaned, warnings) = strip_duplicate_list_item_display(css, false);
            assert_eq!(warnings.len(), 1, "{css}: {warnings:?}");
            assert!(warnings[0].contains(needle), "{css}: {}", warnings[0]);
            assert!(cleaned.contains("color: red"), "{css}: {cleaned}");
        }
    }
}
