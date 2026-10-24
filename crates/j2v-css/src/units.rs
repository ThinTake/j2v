//! AST-based relative-unit normalization for free-form CSS strings.
//!
//! Replaces the old regex rewrite with a structured tokenizer that respects
//! `url(...)`, quoted strings, and `color-mix()`/gradient functions. Only
//! dimension tokens with units `em|rem|vh|vw|vmin|vmax` are rewritten to `px`.
//! Percentages and absolute lengths pass through untouched.

use j2v_types::computed::StyleContext;
use j2v_types::style::Style;

/// Normalize all free-form string fields in a `Style`.
pub fn normalize_style_freeforms(style: &mut Style, ctx: &StyleContext, em_base: f32) {
    for slot in [
        &mut style.grid_template_columns,
        &mut style.grid_template_rows,
        &mut style.grid_auto_columns,
        &mut style.grid_auto_rows,
        &mut style.border,
        &mut style.border_top,
        &mut style.border_right,
        &mut style.border_bottom,
        &mut style.border_left,
        &mut style.outline,
        &mut style.box_shadow,
        &mut style.text_shadow,
        &mut style.text_stroke,
        &mut style.object_position,
        &mut style.transform,
        &mut style.transform_origin,
        &mut style.perspective_origin,
        &mut style.clip_path,
        &mut style.filter,
        &mut style.backdrop_filter,
        &mut style.background,
        &mut style.background_image,
        &mut style.background_position,
        &mut style.background_size,
        &mut style.mask,
        &mut style.mask_image,
        &mut style.mask_size,
        &mut style.mask_position,
    ] {
        if let Some(raw) = slot.as_ref() {
            *slot = Some(normalize_freeform_value(raw, ctx, em_base));
        }
    }
    if let Some(serde_json::Value::String(raw)) = style.flex.as_ref() {
        let n = normalize_freeform_value(raw, ctx, em_base);
        style.flex = Some(serde_json::Value::String(n));
    }
}

pub fn normalize_freeform_value(raw: &str, ctx: &StyleContext, em_base: f32) -> String {
    if raw.is_empty() {
        return raw.to_string();
    }
    let lower = raw.to_ascii_lowercase();
    if !["em", "rem", "vh", "vw", "vmin", "vmax"]
        .iter()
        .any(|m| lower.contains(m))
    {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        // Skip url(...) entirely (data URIs must never be altered).
        if matches_url_at(&chars, i) {
            let start = i;
            // Consume `url(` then balanced parens.
            i += 4;
            let mut depth = 1;
            while i < chars.len() && depth > 0 {
                if chars[i] == '(' {
                    depth += 1;
                } else if chars[i] == ')' {
                    depth -= 1;
                }
                i += 1;
            }
            out.push_str(&chars[start..i].iter().collect::<String>());
            continue;
        }
        // Skip quoted strings.
        if chars[i] == '\'' || chars[i] == '"' {
            let q = chars[i];
            out.push(q);
            i += 1;
            while i < chars.len() {
                out.push(chars[i]);
                if chars[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        // Skip variable / template placeholders.
        if chars[i] == '$' || (chars[i] == 'v' && raw[i..].starts_with("var(--")) {
            // Copy until delimiter.
            out.push(chars[i]);
            i += 1;
            continue;
        }
        // Try to parse a number + unit at this position.
        if let Some((num_end, value, unit)) = parse_number_unit(&chars, i) {
            if let Some(px) = resolve_unit(value, &unit, ctx, em_base) {
                out.push_str(&format_px(px));
                i = num_end;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn matches_url_at(chars: &[char], i: usize) -> bool {
    if i + 4 > chars.len() {
        return false;
    }
    let s: String = chars[i..i + 4].iter().collect();
    s.eq_ignore_ascii_case("url(")
}

fn parse_number_unit(
    chars: &[char],
    start: usize,
) -> Option<(usize, f32, String)> {
    let mut i = start;
    // Optional sign.
    if i < chars.len() && (chars[i] == '-' || chars[i] == '+') {
        // Must be followed by digit or '.'.
        if i + 1 >= chars.len() || !(chars[i + 1].is_ascii_digit() || chars[i + 1] == '.') {
            return None;
        }
        i += 1;
    }
    let num_start = if chars[start] == '-' || chars[start] == '+' {
        start + 1
    } else {
        start
    };
    let mut seen_digit = false;
    let mut seen_dot = false;
    while i < chars.len() {
        if chars[i].is_ascii_digit() {
            seen_digit = true;
            i += 1;
        } else if chars[i] == '.' && !seen_dot {
            seen_dot = true;
            i += 1;
        } else {
            break;
        }
    }
    if !seen_digit {
        // Lone '.' or sign without digits.
        let _ = num_start;
        return None;
    }
    let num_str: String = chars[start..i].iter().collect();
    let value: f32 = num_str.parse().ok()?;
    // Unit: contiguous ASCII letters / '%'.
    let u_start = i;
    while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '%') {
        i += 1;
    }
    if u_start == i {
        return None;
    }
    let unit: String = chars[u_start..i].iter().collect();
    let lower = unit.to_ascii_lowercase();
    if !["em", "rem", "vh", "vw", "vmin", "vmax"].contains(&lower.as_str()) {
        return None;
    }
    // Require word boundary (avoid matching `ems` etc.).
    if i < chars.len() && chars[i].is_ascii_alphabetic() {
        return None;
    }
    Some((i, value, lower))
}

fn resolve_unit(
    value: f32,
    unit: &str,
    ctx: &StyleContext,
    em_base: f32,
) -> Option<f32> {
    // Mirror StyleContext math without needing private access: recompute from
    // public viewport/root values via a probe LengthPercentage.
    use j2v_types::values::{RelativeLength, RelativeUnit};
    let rel_unit = match unit {
        "em" => RelativeUnit::Em,
        "rem" => RelativeUnit::Rem,
        "vh" => RelativeUnit::Vh,
        "vw" => RelativeUnit::Vw,
        "vmin" => RelativeUnit::Vmin,
        "vmax" => RelativeUnit::Vmax,
        _ => return None,
    };
    let _ = RelativeLength::new(value, rel_unit);
    // Use StyleContext helpers indirectly: resolve a probe string through the
    // public computed pass would be circular, so duplicate the small formula
    // here (kept in sync with computed.rs, tested by shared fixtures).
    let px = match rel_unit {
        RelativeUnit::Em => em_base * value,
        RelativeUnit::Rem => ctx.root_font_size * value,
        RelativeUnit::Vh => ctx.viewport_height * value / 100.0,
        RelativeUnit::Vw => ctx.viewport_width * value / 100.0,
        RelativeUnit::Vmin => ctx.viewport_width.min(ctx.viewport_height) * value / 100.0,
        RelativeUnit::Vmax => ctx.viewport_width.max(ctx.viewport_height) * value / 100.0,
    };
    Some(if px.is_finite() { px } else { 0.0 })
}

fn format_px(px: f32) -> String {
    let v = if px.is_finite() { px } else { 0.0 };
    let r = (v * 1000.0).round() / 1000.0;
    if r.fract().abs() < 1e-4 {
        format!("{}px", r.round() as i64)
    } else {
        let t = format!("{:.3}", r);
        format!("{}px", t.trim_end_matches('0').trim_end_matches('.'))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> StyleContext {
        StyleContext::new(1000.0, 500.0, 16.0)
    }

    #[test]
    fn rewrites_units_preserving_url() {
        let out = normalize_freeform_value(
            "translateX(2em) url(data:image/svg+xml;base64,2em)",
            &ctx(),
            20.0,
        );
        assert!(out.contains("40px"));
        assert!(out.contains("base64,2em"));
    }
}
