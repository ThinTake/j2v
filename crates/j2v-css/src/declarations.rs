//! Declaration mapping: lightningcss `Property` → `j2v_types::Style`.

use j2v_types::{apply_declaration, style::Style};
use lightningcss::properties::Property;
use lightningcss::stylesheet::ParserOptions;

pub fn style_from_declaration_str(s: &str) -> (Style, Vec<String>) {
    let mut warnings = Vec::new();
    let mut style = Style::default();
    match lightningcss::declaration::DeclarationBlock::parse_string(s, ParserOptions::default()) {
        Ok(block) => {
            let (st, mut w) = style_from_block(&block);
            warnings.append(&mut w);
            merge_style(&mut style, st);
            if let Ok(lean) = j2v_types::parse_inline_style_str(s) {
                merge_fill(&mut style, lean);
            }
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

fn merge_style(dst: &mut Style, src: Style) {
    let src_val = serde_json::to_value(&src).unwrap_or_default();
    let dst_val = serde_json::to_value(&*dst).unwrap_or_default();
    if let (Some(s), Some(d)) = (src_val.as_object(), dst_val.as_object()) {
        let mut merged = d.clone();
        for (k, v) in s {
            merged.insert(k.clone(), v.clone());
        }
        if let Ok(st) = serde_json::from_value::<Style>(serde_json::Value::Object(merged)) {
            *dst = st;
        }
    }
}

fn merge_fill(dst: &mut Style, src: Style) {
    let src_val = serde_json::to_value(&src).unwrap_or_default();
    let dst_val = serde_json::to_value(&*dst).unwrap_or_default();
    if let (Some(s), Some(d)) = (src_val.as_object(), dst_val.as_object()) {
        let mut merged = d.clone();
        for (k, v) in s {
            if !merged.contains_key(k) {
                merged.insert(k.clone(), v.clone());
            }
        }
        if let Ok(st) = serde_json::from_value::<Style>(serde_json::Value::Object(merged)) {
            *dst = st;
        }
    }
}

pub fn merge_overlay(dst: &mut Style, src: &Style) {
    let mut tmp = dst.clone();
    merge_style(&mut tmp, src.clone());
    *dst = tmp;
}

pub fn merge_fill_missing(dst: &mut Style, src: &Style) {
    let mut tmp = dst.clone();
    merge_fill(&mut tmp, src.clone());
    *dst = tmp;
}

fn style_from_block(
    block: &lightningcss::declaration::DeclarationBlock,
) -> (Style, Vec<String>) {
    use lightningcss::printer::PrinterOptions;
    let mut style = Style::default();
    let mut warnings = Vec::new();
    let all: Vec<_> = block
        .declarations
        .iter()
        .chain(block.important_declarations.iter())
        .collect();
    for prop in all {
        // Classify first: unknown names and unparseable values get distinct
        // diagnostics instead of one "unmapped" bucket. `Property::Custom`
        // carries unknown (or `--*`) names, `Property::Unparsed` a known
        // property whose value failed typed parsing.
        match prop {
            Property::Custom(custom) if !custom.name.as_ref().starts_with("--") => {
                warnings.push(format!(
                    "unknown CSS property '{}' (ignored)",
                    custom.name.as_ref()
                ));
                continue;
            }
            Property::Custom(_) => {
                // Custom properties (`--*`) are valid CSS but not J2V
                // styles; ignore quietly.
                continue;
            }
            Property::Unparsed(unparsed) => {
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
            let before = serde_json::to_value(&style).unwrap_or_default();
            apply_declaration(&mut style, name.trim(), value.trim());
            let after = serde_json::to_value(&style).unwrap_or_default();
            if before == after {
                warnings.push(format!(
                    "CSS property '{}' is not supported in style strings; use the object form instead",
                    name.trim()
                ));
                apply_raw_fallback(&mut style, name.trim(), value.trim());
            }
        } else {
            warnings.push(format!("could not serialize property: {prop:?}"));
        }
    }
    expand_shorthands(&mut style);
    (style, warnings)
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
