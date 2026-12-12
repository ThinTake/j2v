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
                if let Some(s) = v.as_str() {
                    if crate::css_math::contains_deferred_css_fn(s) {
                        raw_decls.insert(key, s.trim().to_string());
                        continue;
                    }
                }
                clean_map.insert(key, v);
            }
            let mut style: Style =
                serde_json::from_value(serde_json::Value::Object(clean_map)).map_err(D::Error::custom)?;
            style.custom_properties.extend(custom_props);
            style.raw_css_decls.extend(raw_decls);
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
    name.trim().to_lowercase().replace(['-', '_'], "")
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
    fn skips_reactive_placeholders() {
        let s = parse_inline_style_str("color: ={{ myColor }}; width: 100px").unwrap();
        assert_eq!(s.color, None);
        assert_eq!(s.width, Some(LengthPercentageAuto::Points(100.0)));
    }
}
