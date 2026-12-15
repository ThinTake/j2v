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
            } else if rest_len >= 14
                && chars[i..i + 14]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("text-transform")
            {
                Some(("text-transform", 14))
            } else if rest_len >= 15
                && chars[i..i + 15]
                    .iter()
                    .collect::<String>()
                    .eq_ignore_ascii_case("backdrop-filter")
            {
                Some(("backdrop-filter", 15))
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
                        _ => false,
                    };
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
                    let is_bg_img = align_norm == "backgroundimage" && {
                        let vlow = value.trim().to_ascii_lowercase();
                        vlow.starts_with("light-dark(") || vlow.starts_with("image(")
                    };
                    if (is_rescuable_typed_property(name.trim()) || is_clip_shape || is_bg_img)
                        && (!is_align_prop || single_token)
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
                if j2v_types::css_math::contains_deferred_css_fn(value) {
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
            | "justifycontent"
            | "alignitems"
            | "alignself"
            | "aligncontent"
            | "justifyitems"
            | "justifyself"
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
}
