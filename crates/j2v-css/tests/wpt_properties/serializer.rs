//! Test-only CSSOM serializer for the WPT per-property harness.
//!
//! Canonical CSSOM formatting lives here (and only here) so production
//! `Style` serde output is never bent to satisfy browser computed-value
//! strings. Covers every property in
//! `j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES`: explicit typed
//! arms for lengths / colors / enums / numbers / strings, logical
//! properties mapped to their physical LTR counterparts, plus a generic
//! serde fallback so a newly added `Style` field still serializes
//! instead of silently returning `None`.

use j2v_types::style::{BorderStyle, GridPlacementValue, GridTemplateAreasValue, Perspective};
use j2v_types::values::{BoxEdges, Color, LengthPercentage, LengthPercentageAuto};
use j2v_types::Style;
use serde::Serialize;

fn fmt_num(v: f32) -> String {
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

fn fmt_lp(v: &LengthPercentage) -> String {
    match v {
        LengthPercentage::Points(p) => format!("{}px", fmt_num(*p)),
        LengthPercentage::Percent(p) => format!("{}%", fmt_num(p * 100.0)),
        LengthPercentage::Relative(rel) => rel.to_string(),
        LengthPercentage::Calc(calc) => calc.to_css_string(),
    }
}

fn fmt_lpa(v: &LengthPercentageAuto) -> String {
    match v {
        LengthPercentageAuto::Auto => "auto".to_string(),
        LengthPercentageAuto::Points(p) => format!("{}px", fmt_num(*p)),
        LengthPercentageAuto::Percent(p) => format!("{}%", fmt_num(p * 100.0)),
        LengthPercentageAuto::Relative(rel) => rel.to_string(),
        LengthPercentageAuto::Calc(calc) => calc.to_css_string(),
    }
}

fn fmt_color(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
    if (c.a - 1.0).abs() < 0.001 {
        format!("rgb({r}, {g}, {b})")
    } else {
        format!("rgba({r}, {g}, {b}, {})", fmt_num(c.a))
    }
}

fn camel_to_kebab(s: &str) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        match ch {
            '_' | ' ' => out.push('-'),
            'A'..='Z' => {
                if i > 0 && !out.ends_with('-') {
                    out.push('-');
                }
                out.push(ch.to_ascii_lowercase());
            }
            _ => out.push(ch.to_ascii_lowercase()),
        }
    }
    out
}

fn enum_css<T: Serialize>(v: &T) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => camel_to_kebab(&s),
        Ok(other) => value_to_css(&other).unwrap_or_default(),
        Err(_) => String::new(),
    }
}

fn opt_lp(v: &Option<LengthPercentage>) -> Option<String> {
    v.as_ref().map(fmt_lp)
}

fn opt_lpa(v: &Option<LengthPercentageAuto>) -> Option<String> {
    v.as_ref().map(fmt_lpa)
}

fn opt_color(v: &Option<Color>) -> Option<String> {
    v.as_ref().map(|c| fmt_color(*c))
}

fn opt_str(v: &Option<String>) -> Option<String> {
    v.clone()
}

fn opt_enum<T: Serialize>(v: &Option<T>) -> Option<String> {
    v.as_ref().map(enum_css)
}

fn value_to_css(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        serde_json::Value::Array(items) => {
            let parts: Vec<String> = items.iter().filter_map(value_to_css).collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join(" "))
            }
        }
        serde_json::Value::Object(_) => Some(v.to_string()),
        serde_json::Value::Null => None,
    }
}

/// CSSOM shorthand serialization collapses equal box values
/// (all-equal -> 1, vertical/horizontal pairs -> 2, left==right -> 3).
fn collapse_box([top, right, bottom, left]: [String; 4]) -> String {
    if top == right && right == bottom && bottom == left {
        top
    } else if top == bottom && right == left {
        format!("{top} {right}")
    } else if right == left {
        format!("{top} {right} {bottom}")
    } else {
        format!("{top} {right} {bottom} {left}")
    }
}

fn collapse_pair(a: String, b: String) -> String {
    if a == b {
        a
    } else {
        format!("{a} {b}")
    }
}

fn box_edges_css(e: &BoxEdges) -> String {
    collapse_box([
        fmt_lp(&e.top),
        fmt_lp(&e.right),
        fmt_lp(&e.bottom),
        fmt_lp(&e.left),
    ])
}

fn join_present(parts: Vec<Option<String>>) -> Option<String> {
    let present: Vec<String> = parts.into_iter().flatten().collect();
    if present.is_empty() {
        None
    } else {
        Some(present.join(" "))
    }
}

fn synth_border(
    raw: &Option<String>,
    w: &Option<LengthPercentage>,
    s: &Option<BorderStyle>,
    c: &Option<Color>,
) -> Option<String> {
    if let Some(r) = raw {
        return Some(r.clone());
    }
    join_present(vec![opt_lp(w), opt_enum(s), opt_color(c)])
}

fn padding_shorthand(style: &Style) -> Option<String> {
    if let Some(e) = style.padding.as_ref() {
        return Some(box_edges_css(e));
    }
    let sides = [
        opt_lp(&style.padding_top),
        opt_lp(&style.padding_right),
        opt_lp(&style.padding_bottom),
        opt_lp(&style.padding_left),
    ];
    if sides.iter().all(|s| s.is_some()) {
        return Some(collapse_box([
            sides[0].clone().unwrap(),
            sides[1].clone().unwrap(),
            sides[2].clone().unwrap(),
            sides[3].clone().unwrap(),
        ]));
    }
    join_present(sides.into_iter().collect())
}

fn margin_shorthand(style: &Style) -> Option<String> {
    if let Some(m) = style.margin.as_ref() {
        return Some(fmt_lpa(m));
    }
    let sides = [
        opt_lpa(&style.margin_top),
        opt_lpa(&style.margin_right),
        opt_lpa(&style.margin_bottom),
        opt_lpa(&style.margin_left),
    ];
    if sides.iter().all(|s| s.is_some()) {
        return Some(collapse_box([
            sides[0].clone().unwrap(),
            sides[1].clone().unwrap(),
            sides[2].clone().unwrap(),
            sides[3].clone().unwrap(),
        ]));
    }
    join_present(sides.into_iter().collect())
}

fn gap_shorthand(style: &Style) -> Option<String> {
    if let Some(g) = style.gap.as_ref() {
        return Some(fmt_lp(g));
    }
    match (opt_lp(&style.row_gap), opt_lp(&style.column_gap)) {
        (Some(r), Some(c)) => Some(collapse_pair(r, c)),
        (Some(r), None) => Some(r),
        (None, Some(c)) => Some(c),
        (None, None) => None,
    }
}

/// Normalized key matching `j2v_types::style_string::norm_key` semantics:
/// lowercase with `-`/`_` stripped and the `-webkit-` prefix folded away
/// for the text-stroke family.
fn norm_key(name: &str) -> String {
    let raw = name.trim().to_ascii_lowercase().replace(['-', '_'], "");
    match raw.as_str() {
        "webkittextstroke" => "textstroke".to_string(),
        "webkittextstrokewidth" => "textstrokewidth".to_string(),
        "webkittextstrokecolor" => "textstrokecolor".to_string(),
        _ => raw,
    }
}

fn kebab_to_camel_local(s: &str) -> String {
    let stripped = s.trim().trim_start_matches('-');
    let mut out = String::with_capacity(stripped.len());
    let mut capitalize_next = false;
    for c in stripped.chars() {
        if c == '-' || c == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            out.extend(c.to_uppercase());
            capitalize_next = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Logical longhands resolve to their physical LTR counterpart
/// (inline-start = left, block-start = top). Returns `None` when the
/// physical field is unset, so raw-decl / keyword fallbacks can still fire.
fn logical_direct(style: &Style, p: &str) -> Option<String> {
    let physical = match p {
        "inline-size" => "width",
        "min-inline-size" => "min-width",
        "max-inline-size" => "max-width",
        "block-size" => "height",
        "min-block-size" => "min-height",
        "max-block-size" => "max-height",
        "margin-inline-start" => "margin-left",
        "margin-inline-end" => "margin-right",
        "margin-block-start" => "margin-top",
        "margin-block-end" => "margin-bottom",
        "padding-inline-start" => "padding-left",
        "padding-inline-end" => "padding-right",
        "padding-block-start" => "padding-top",
        "padding-block-end" => "padding-bottom",
        "inset-inline-start" => "left",
        "inset-inline-end" => "right",
        "inset-block-start" => "top",
        "inset-block-end" => "bottom",
        "border-inline-start" => "border-left",
        "border-inline-end" => "border-right",
        "border-block-start" => "border-top",
        "border-block-end" => "border-bottom",
        "border-inline-start-width" => "border-left-width",
        "border-inline-end-width" => "border-right-width",
        "border-block-start-width" => "border-top-width",
        "border-block-end-width" => "border-bottom-width",
        "border-inline-start-style" => "border-left-style",
        "border-inline-end-style" => "border-right-style",
        "border-block-start-style" => "border-top-style",
        "border-block-end-style" => "border-bottom-style",
        "border-inline-start-color" => "border-left-color",
        "border-inline-end-color" => "border-right-color",
        "border-block-start-color" => "border-top-color",
        "border-block-end-color" => "border-bottom-color",
        "border-start-start-radius" => "border-top-left-radius",
        "border-start-end-radius" => "border-top-right-radius",
        "border-end-start-radius" => "border-bottom-left-radius",
        "border-end-end-radius" => "border-bottom-right-radius",
        _ => return None,
    };
    format_computed_property(style, physical)
}

fn logical_axis(style: &Style, p: &str) -> Option<String> {
    let pair = |a: &str, b: &str| match (
        format_computed_property(style, a),
        format_computed_property(style, b),
    ) {
        (Some(x), Some(y)) => Some(collapse_pair(x, y)),
        (Some(x), None) => Some(x),
        (None, Some(y)) => Some(y),
        (None, None) => None,
    };
    match p {
        "margin-inline" => pair("margin-left", "margin-right"),
        "margin-block" => pair("margin-top", "margin-bottom"),
        "padding-inline" => pair("padding-left", "padding-right"),
        "padding-block" => pair("padding-top", "padding-bottom"),
        "inset-inline" => pair("left", "right"),
        "inset-block" => pair("top", "bottom"),
        "border-inline-width" => pair("border-left-width", "border-right-width"),
        "border-block-width" => pair("border-top-width", "border-bottom-width"),
        "border-inline-style" => pair("border-left-style", "border-right-style"),
        "border-block-style" => pair("border-top-style", "border-bottom-style"),
        "border-inline-color" => pair("border-left-color", "border-right-color"),
        "border-block-color" => pair("border-top-color", "border-bottom-color"),
        "border-inline" => pair("border-left", "border-right"),
        "border-block" => pair("border-top", "border-bottom"),
        "inset" => {
            let sides = [
                format_computed_property(style, "top"),
                format_computed_property(style, "right"),
                format_computed_property(style, "bottom"),
                format_computed_property(style, "left"),
            ];
            if sides.iter().all(|s| s.is_some()) {
                Some(collapse_box([
                    sides[0].clone().unwrap(),
                    sides[1].clone().unwrap(),
                    sides[2].clone().unwrap(),
                    sides[3].clone().unwrap(),
                ]))
            } else {
                join_present(sides.into_iter().collect())
            }
        }
        _ => None,
    }
}

/// Expands a serialized `flex` shorthand to its canonical computed
/// `<grow> <shrink> <basis>` form (CSSOM serializes the longhands).
/// Unparseable shapes are returned unchanged.
fn flex_css(raw: &str) -> String {
    let t = raw.trim();
    match t {
        "none" => return "0 0 auto".to_string(),
        "auto" => return "1 1 auto".to_string(),
        "initial" => return "0 1 auto".to_string(),
        _ => {}
    }
    let tokens = top_level_tokens(&normalize_css(t));
    if tokens.is_empty() || tokens.len() > 3 {
        return raw.to_string();
    }
    let is_number = |tok: &str| {
        !tok.is_empty() && parse_number_unit(tok).is_some_and(|(_, unit)| unit.is_empty())
    };
    let is_basis = |tok: &str| {
        !is_number(tok)
            && (tok.ends_with('%')
                || parse_number_unit(tok).is_some_and(|(_, unit)| !unit.is_empty())
                || matches!(
                    tok,
                    "auto" | "content" | "min-content" | "max-content" | "fit-content"
                )
                || tok.starts_with("fit-content(")
                || tok.starts_with("calc(")
                || tok.starts_with("minmax("))
    };
    let mut grow: Option<String> = None;
    let mut shrink: Option<String> = None;
    let mut basis: Option<String> = None;
    for tok in &tokens {
        if is_number(tok) && basis.is_none() && (grow.is_none() || shrink.is_none()) {
            if grow.is_none() {
                grow = Some(tok.clone());
            } else {
                shrink = Some(tok.clone());
            }
        } else if is_basis(tok) && basis.is_none() {
            basis = Some(tok.clone());
        } else {
            return raw.to_string();
        }
    }
    match (grow, shrink, basis) {
        (Some(g), Some(s), Some(b)) => format!("{g} {s} {b}"),
        (Some(g), Some(s), None) => format!("{g} {s} 0%"),
        (Some(g), None, Some(b)) => format!("{g} 1 {b}"),
        (Some(g), None, None) => format!("{g} 1 0%"),
        (None, None, Some(b)) => format!("1 1 {b}"),
        _ => raw.to_string(),
    }
}

/// Serializes `style`'s computed value for kebab-case property `prop`
/// the way CSSOM (`getComputedStyle`) would. `None` means the property
/// has no recorded value on this style.
pub fn format_computed_property(style: &Style, prop: &str) -> Option<String> {
    let p = prop.trim().to_ascii_lowercase();

    if let Some(v) = logical_direct(style, &p) {
        return Some(v);
    }
    if let Some(v) = logical_axis(style, &p) {
        return Some(v);
    }

    let direct: Option<String> = match p.as_str() {
        // Enums (kebab-case via serde renames).
        "display" => opt_enum(&style.display),
        "flex-direction" => opt_enum(&style.flex_direction),
        "flex-wrap" => opt_enum(&style.flex_wrap),
        "justify-content" => opt_enum(&style.justify_content),
        "align-items" => opt_enum(&style.align_items),
        "align-self" => opt_enum(&style.align_self),
        "align-content" => opt_enum(&style.align_content),
        "grid-auto-flow" => opt_enum(&style.grid_auto_flow),
        "justify-items" => opt_enum(&style.justify_items),
        "justify-self" => opt_enum(&style.justify_self),
        "box-sizing" => opt_enum(&style.box_sizing),
        "position" => opt_enum(&style.position),
        "visibility" => opt_enum(&style.visibility),
        "font-style" => opt_enum(&style.font_style),
        "text-align" => opt_enum(&style.text_align),
        "direction" => opt_enum(&style.direction),
        "text-decoration" => opt_enum(&style.text_decoration),
        "overflow" => opt_enum(&style.overflow),
        "overflow-x" => opt_enum(&style.overflow_x),
        "overflow-y" => opt_enum(&style.overflow_y),
        "border-style" => opt_enum(&style.border_style),
        "border-top-style" => opt_enum(&style.border_top_style),
        "border-right-style" => opt_enum(&style.border_right_style),
        "border-bottom-style" => opt_enum(&style.border_bottom_style),
        "border-left-style" => opt_enum(&style.border_left_style),
        "outline-style" => opt_enum(&style.outline_style),
        "object-fit" => opt_enum(&style.object_fit),
        "background-clip" => opt_enum(&style.background_clip),
        "mix-blend-mode" => opt_enum(&style.mix_blend_mode),
        "background-blend-mode" => opt_enum(&style.background_blend_mode),
        "isolation" => opt_enum(&style.isolation),
        "font-variant-numeric" => opt_enum(&style.font_variant_numeric),
        "text-transform" => opt_enum(&style.text_transform),
        "white-space" => opt_enum(&style.white_space),
        "text-wrap" => opt_enum(&style.text_wrap),
        "text-overflow" => opt_enum(&style.text_overflow),
        "word-break" => opt_enum(&style.word_break),
        "overflow-wrap" => opt_enum(&style.overflow_wrap),
        "text-decoration-style" => opt_enum(&style.text_decoration_style),
        "vertical-align" => opt_enum(&style.vertical_align),
        "border-collapse" => opt_enum(&style.border_collapse),
        "table-layout" => opt_enum(&style.table_layout),
        "caption-side" => opt_enum(&style.caption_side),
        "backface-visibility" => opt_enum(&style.backface_visibility),
        "transform-style" => opt_enum(&style.transform_style),
        "background-repeat" => opt_enum(&style.background_repeat),
        "mask-repeat" => opt_enum(&style.mask_repeat),
        "mask-type" => opt_enum(&style.mask_type),
        // Lengths with `auto`.
        "flex-basis" => opt_lpa(&style.flex_basis),
        "width" => opt_lpa(&style.width),
        "height" => opt_lpa(&style.height),
        "min-width" => opt_lpa(&style.min_width),
        "min-height" => opt_lpa(&style.min_height),
        "max-width" => opt_lpa(&style.max_width),
        "max-height" => opt_lpa(&style.max_height),
        "margin-top" => opt_lpa(&style.margin_top),
        "margin-right" => opt_lpa(&style.margin_right),
        "margin-bottom" => opt_lpa(&style.margin_bottom),
        "margin-left" => opt_lpa(&style.margin_left),
        "top" => opt_lpa(&style.top),
        "right" => opt_lpa(&style.right),
        "bottom" => opt_lpa(&style.bottom),
        "left" => opt_lpa(&style.left),
        "x" => opt_lpa(&style.x),
        "y" => opt_lpa(&style.y),
        // Plain lengths.
        "font-size" => opt_lp(&style.font_size),
        "line-height" => opt_lp(&style.line_height),
        "letter-spacing" => opt_lp(&style.letter_spacing),
        "word-spacing" => opt_lp(&style.word_spacing),
        "padding-top" => opt_lp(&style.padding_top),
        "padding-right" => opt_lp(&style.padding_right),
        "padding-bottom" => opt_lp(&style.padding_bottom),
        "padding-left" => opt_lp(&style.padding_left),
        "row-gap" => opt_lp(&style.row_gap),
        "column-gap" => opt_lp(&style.column_gap),
        "grid-gap" => opt_lp(&style.grid_gap),
        "grid-row-gap" => opt_lp(&style.grid_row_gap),
        "grid-column-gap" => opt_lp(&style.grid_column_gap),
        "border-radius" => opt_lp(&style.border_radius),
        "border-top-left-radius" => opt_lp(&style.border_top_left_radius),
        "border-top-right-radius" => opt_lp(&style.border_top_right_radius),
        "border-bottom-left-radius" => opt_lp(&style.border_bottom_left_radius),
        "border-bottom-right-radius" => opt_lp(&style.border_bottom_right_radius),
        "border-width" => opt_lp(&style.border_width),
        "border-top-width" => opt_lp(&style.border_top_width),
        "border-right-width" => opt_lp(&style.border_right_width),
        "border-bottom-width" => opt_lp(&style.border_bottom_width),
        "border-left-width" => opt_lp(&style.border_left_width),
        "outline-width" => opt_lp(&style.outline_width),
        "outline-offset" => opt_lp(&style.outline_offset),
        "text-stroke-width" => opt_lp(&style.text_stroke_width),
        "-webkit-text-stroke-width" => opt_lp(&style.text_stroke_width),
        "text-decoration-thickness" => opt_lp(&style.text_decoration_thickness),
        "baseline-shift" => opt_lp(&style.baseline_shift),
        "border-spacing" => opt_lp(&style.border_spacing),
        // Colors.
        "color" => opt_color(&style.color),
        "background-color" => opt_color(&style.background_color),
        "border-color" => opt_color(&style.border_color),
        "border-top-color" => opt_color(&style.border_top_color),
        "border-right-color" => opt_color(&style.border_right_color),
        "border-bottom-color" => opt_color(&style.border_bottom_color),
        "border-left-color" => opt_color(&style.border_left_color),
        "outline-color" => opt_color(&style.outline_color),
        "text-stroke-color" => opt_color(&style.text_stroke_color),
        "-webkit-text-stroke-color" => opt_color(&style.text_stroke_color),
        "text-decoration-color" => opt_color(&style.text_decoration_color),
        // Numbers.
        "flex-grow" => style.flex_grow.map(fmt_num),
        "flex-shrink" => style.flex_shrink.map(fmt_num),
        "opacity" => style.opacity.map(fmt_num),
        "aspect-ratio" => style.aspect_ratio.map(fmt_num),
        "order" => style.order.map(|v| v.to_string()),
        "z-index" => style.z_index.map(|v| v.to_string()),
        "line-clamp" => style.line_clamp.map(|v| v.to_string()),
        "max-lines" => style.max_lines.map(|v| v.to_string()),
        // Strings.
        "font-family" => opt_str(&style.font_family),
        "content" => opt_str(&style.content),
        "background" => opt_str(&style.background),
        "box-shadow" => opt_str(&style.box_shadow),
        "transform" => opt_str(&style.transform),
        "object-position" => opt_str(&style.object_position),
        "backdrop-filter" => opt_str(&style.backdrop_filter),
        "filter" => opt_str(&style.filter),
        "text-shadow" => opt_str(&style.text_shadow),
        "font-feature-settings" => opt_str(&style.font_feature_settings),
        "grid-template-columns" => opt_str(&style.grid_template_columns),
        "grid-template-rows" => opt_str(&style.grid_template_rows),
        "grid-column" => opt_str(&style.grid_column),
        "grid-row" => opt_str(&style.grid_row),
        "grid-auto-columns" => opt_str(&style.grid_auto_columns),
        "grid-auto-rows" => opt_str(&style.grid_auto_rows),
        "grid-area" => opt_str(&style.grid_area),
        "container-type" => opt_str(&style.container_type),
        "container-name" => opt_str(&style.container_name),
        "transform-origin" => opt_str(&style.transform_origin),
        "perspective-origin" => opt_str(&style.perspective_origin),
        "background-image" => opt_str(&style.background_image),
        "background-size" => opt_str(&style.background_size),
        "background-position" => opt_str(&style.background_position),
        "clip-path" => opt_str(&style.clip_path),
        "mask" => opt_str(&style.mask),
        "mask-image" => opt_str(&style.mask_image),
        "mask-size" => opt_str(&style.mask_size),
        "mask-position" => opt_str(&style.mask_position),
        "animation" => opt_str(&style.animation),
        "animation-name" => opt_str(&style.animation_name),
        "animation-duration" => opt_str(&style.animation_duration),
        "animation-timing-function" => opt_str(&style.animation_timing_function),
        "animation-delay" => opt_str(&style.animation_delay),
        "animation-iteration-count" => opt_str(&style.animation_iteration_count),
        "animation-direction" => opt_str(&style.animation_direction),
        "animation-fill-mode" => opt_str(&style.animation_fill_mode),
        "animation-play-state" => opt_str(&style.animation_play_state),
        "animation-composition" => opt_str(&style.animation_composition),
        "text-stroke" => opt_str(&style.text_stroke),
        "-webkit-text-stroke" => opt_str(&style.text_stroke),
        // Shorthands synthesized from component fields.
        "border" => synth_border(
            &style.border,
            &style.border_width,
            &style.border_style,
            &style.border_color,
        ),
        "border-top" => synth_border(
            &style.border_top,
            &style.border_top_width,
            &style.border_top_style,
            &style.border_top_color,
        ),
        "border-right" => synth_border(
            &style.border_right,
            &style.border_right_width,
            &style.border_right_style,
            &style.border_right_color,
        ),
        "border-bottom" => synth_border(
            &style.border_bottom,
            &style.border_bottom_width,
            &style.border_bottom_style,
            &style.border_bottom_color,
        ),
        "border-left" => synth_border(
            &style.border_left,
            &style.border_left_width,
            &style.border_left_style,
            &style.border_left_color,
        ),
        "outline" => synth_border(
            &style.outline,
            &style.outline_width,
            &style.outline_style,
            &style.outline_color,
        ),
        "padding" => padding_shorthand(style),
        "margin" => margin_shorthand(style),
        "gap" => gap_shorthand(style),
        // Special typed fields.
        "font-weight" => style.font_weight.map(|w| w.to_u16().to_string()),
        "perspective" => style.perspective.as_ref().map(|persp| match persp {
            Perspective::Number(n) => format!("{}px", fmt_num(*n)),
            Perspective::Length(s) => {
                let t = s.trim();
                match t.parse::<f32>() {
                    Ok(n) => format!("{}px", fmt_num(n)),
                    Err(_) => t.to_string(),
                }
            }
        }),
        "flex" => match style.flex.as_ref() {
            Some(v) => value_to_css(v).map(|s| flex_css(&s)),
            None => None,
        },
        "grid-column-start" => style.grid_column_start.as_ref().map(grid_placement_css),
        "grid-column-end" => style.grid_column_end.as_ref().map(grid_placement_css),
        "grid-row-start" => style.grid_row_start.as_ref().map(grid_placement_css),
        "grid-row-end" => style.grid_row_end.as_ref().map(grid_placement_css),
        "grid-template-areas" => match style.grid_template_areas.as_ref() {
            Some(GridTemplateAreasValue::Single(s)) => Some(s.clone()),
            Some(GridTemplateAreasValue::Multiple(rows)) => Some(rows.join(" ")),
            None => None,
        },
        _ => None,
    };
    if direct.is_some() {
        return direct;
    }

    // Deferred raw declarations (`var()`/math/logical before compute).
    let nk = norm_key(&p);
    for (k, v) in &style.raw_css_decls {
        if norm_key(k) == nk {
            return Some(v.trim().to_string());
        }
    }
    // CSS-wide keywords recorded instead of a typed value.
    for (k, v) in &style.css_keywords {
        if norm_key(k) == nk {
            return Some(v.as_str().to_string());
        }
    }
    // Generic fallback: any typed field the explicit arms missed still
    // serializes from its serde (camelCase) key rather than vanishing.
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(style) {
        if let Some(v) = map.get(&kebab_to_camel_local(&p)) {
            return value_to_css(v);
        }
        if let Some(v) = map.get(p.as_str()) {
            return value_to_css(v);
        }
    }
    None
}

fn grid_placement_css(v: &GridPlacementValue) -> String {
    match v {
        GridPlacementValue::Index(i) => i.to_string(),
        GridPlacementValue::Custom(s) => s.clone(),
    }
}

// ---------------------------------------------------------------------------
// Tolerant value comparator
// ---------------------------------------------------------------------------

fn normalize_css(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_space = false;
    for c in s.trim().chars() {
        if c.is_whitespace() {
            if !out.is_empty() && !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(c.to_ascii_lowercase());
            last_space = false;
        }
    }
    out.replace(", ", ",")
        .replace("( ", "(")
        .replace(" )", ")")
        .replace(" / ", "/")
        .replace(" /", "/")
        .replace("/ ", "/")
}

fn top_level_tokens(s: &str) -> Vec<String> {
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

fn colors_equivalent(a: &str, b: &str) -> bool {
    let (Some(ca), Some(cb)) = (Color::parse(a), Color::parse(b)) else {
        return false;
    };
    let tol = 1.5 / 255.0;
    (ca.r - cb.r).abs() <= tol
        && (ca.g - cb.g).abs() <= tol
        && (ca.b - cb.b).abs() <= tol
        && (ca.a - cb.a).abs() <= tol
}

fn parse_number_unit(token: &str) -> Option<(f64, String)> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    let mut split_at = t.len();
    for (i, c) in t.char_indices() {
        if c.is_ascii_alphabetic() || c == '%' {
            split_at = i;
            break;
        }
    }
    let (num_str, unit) = t.split_at(split_at);
    let value: f64 = num_str.trim().parse().ok()?;
    if !value.is_finite() {
        return None;
    }
    Some((value, unit.trim().to_ascii_lowercase()))
}

fn parse_ratio_or_number(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Some((a, b)) = t.split_once('/') {
        if a.contains('(') || b.contains('(') {
            return None;
        }
        let den: f64 = b.trim().parse().ok()?;
        if den == 0.0 {
            return None;
        }
        let num: f64 = a.trim().parse().ok()?;
        let v = num / den;
        return if v.is_finite() { Some(v) } else { None };
    }
    let v: f64 = t.parse().ok()?;
    if v.is_finite() {
        Some(v)
    } else {
        None
    }
}

fn unit_tolerance(unit: &str) -> f64 {
    match unit {
        "" => 0.01,
        _ => 0.05,
    }
}

fn font_weight_number(token: &str) -> Option<f64> {
    match token {
        "normal" => Some(400.0),
        "bold" => Some(700.0),
        _ => None,
    }
}

fn split_function(token: &str) -> Option<(&str, &str)> {
    let open = token.find('(')?;
    if !token.ends_with(')') {
        return None;
    }
    Some((&token[..open], &token[open + 1..token.len() - 1]))
}

fn split_top_level_commas(s: &str) -> Vec<String> {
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
                depth -= 1;
                cur.push(ch);
            }
            ',' if depth == 0 => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn is_zero_token(token: &str) -> bool {
    parse_number_unit(token).is_some_and(|(v, _)| v == 0.0)
}

fn angle_to_deg(value: f64, unit: &str) -> Option<f64> {
    match unit {
        "deg" => Some(value),
        "grad" => Some(value * 0.9),
        "rad" => Some(value * 180.0 / std::f64::consts::PI),
        "turn" => Some(value * 360.0),
        _ => None,
    }
}

/// Corner directions are unordered (`to left bottom` == `to bottom left`).
fn gradient_direction_equivalent(a: &str, b: &str) -> bool {
    let is_dir = |t: &str| matches!(t, "top" | "bottom" | "left" | "right");
    let ta: Vec<&str> = a.split(' ').collect();
    let tb: Vec<&str> = b.split(' ').collect();
    ta.len() == tb.len()
        && ta.len() >= 2
        && ta[0] == "to"
        && tb[0] == "to"
        && ta[1..].iter().all(|t| is_dir(t))
        && tb[1..].iter().all(|t| is_dir(t))
        && ta[1..].iter().collect::<std::collections::HashSet<_>>()
            == tb[1..].iter().collect::<std::collections::HashSet<_>>()
}

fn tokens_equivalent(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if colors_equivalent(a, b) {
        return true;
    }
    // Font-weight keywords vs the numeric CSSOM serialization.
    if let Some(wa) = font_weight_number(a) {
        if let Ok(wb) = b.parse::<f64>() {
            return (wa - wb).abs() <= 0.01;
        }
    }
    if let Some(wb) = font_weight_number(b) {
        if let Ok(wa) = a.parse::<f64>() {
            return (wa - wb).abs() <= 0.01;
        }
    }
    // Functional notation (`rgb(...)`, `translate(...)`, `calc(...)`):
    // same name, comma-separated arguments compared recursively with
    // the same tolerances. Only functions whose CSS grammar omits a
    // trailing zero second argument (`translate`, `skew`) may drop it.
    if let (Some((name_a, args_a)), Some((name_b, args_b))) = (split_function(a), split_function(b))
    {
        if name_a != name_b {
            return false;
        }
        let mut parts_a = split_top_level_commas(args_a);
        let mut parts_b = split_top_level_commas(args_b);
        let allows_trailing_zero_omission = matches!(name_a, "translate" | "skew");
        if allows_trailing_zero_omission {
            while parts_a.len() > parts_b.len()
                && parts_a.last().is_some_and(|t| is_zero_token(t.trim()))
            {
                parts_a.pop();
            }
            while parts_b.len() > parts_a.len()
                && parts_b.last().is_some_and(|t| is_zero_token(t.trim()))
            {
                parts_b.pop();
            }
        }
        if parts_a.len() != parts_b.len() {
            return false;
        }
        return parts_a
            .iter()
            .zip(&parts_b)
            .all(|(x, y)| css_values_equivalent(x, y));
    }
    // Ratios (`16/9`) vs unitless numbers, or ratio vs ratio.
    if (a.contains('/') || b.contains('/')) && !a.contains('(') && !b.contains('(') {
        if let (Some(va), Some(vb)) = (parse_ratio_or_number(a), parse_ratio_or_number(b)) {
            return (va - vb).abs() <= 0.01;
        }
    }
    // Numeric tokens: units must match exactly (never px vs %, px vs
    // em), except angle units which canonicalize to degrees and zero
    // lengths (`0` == `0px`, never `0%`).
    if let (Some((va, ua)), Some((vb, ub))) = (parse_number_unit(a), parse_number_unit(b)) {
        if ua != ub {
            // Zero lengths are equivalent across length units (`0` == `0px`),
            // but percentages (`0%`) are a distinct CSS type.
            let len_units = [
                "", "px", "em", "rem", "vw", "vh", "vmin", "vmax", "cm", "mm", "in", "pt", "pc",
                "ch", "ex", "svw", "svh", "lvw", "lvh", "dvw", "dvh",
            ];
            if va == 0.0
                && vb == 0.0
                && len_units.contains(&ua.as_str())
                && len_units.contains(&ub.as_str())
            {
                return true;
            }
            return match (angle_to_deg(va, &ua), angle_to_deg(vb, &ub)) {
                (Some(da), Some(db)) => (da - db).abs() <= 0.05,
                _ => false,
            };
        }
        return (va - vb).abs() <= unit_tolerance(&ua);
    }
    false
}

/// Compares an actual CSSOM-serialized value against an expected WPT
/// value: case-insensitive, whitespace-normalized, with tight numeric
/// tolerances (`±0.05` for `px`/`deg`/other dimensioned units, `±0.01`
/// for unitless floats and ratios, `±1.5/255` per RGB channel) and no
/// cross-unit confusion.
pub fn css_values_equivalent(actual: &str, expected: &str) -> bool {
    let na = normalize_css(actual);
    let nb = normalize_css(expected);
    if na == nb {
        return true;
    }
    if colors_equivalent(&na, &nb) {
        return true;
    }
    // Whole-value unitless numbers / ratios (e.g. `16 / 9` vs `1.7778`).
    if let (Some(va), Some(vb)) = (parse_ratio_or_number(&na), parse_ratio_or_number(&nb)) {
        if !na.contains('(') && !nb.contains('(') {
            return (va - vb).abs() <= 0.01;
        }
    }
    if gradient_direction_equivalent(&na, &nb) {
        return true;
    }
    let ta = top_level_tokens(&na);
    let tb = top_level_tokens(&nb);
    if ta.len() != tb.len() {
        return false;
    }
    ta.iter()
        .zip(tb.iter())
        .all(|(x, y)| tokens_equivalent(x, y))
}
