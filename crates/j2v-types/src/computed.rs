//! Computed-style pass for CSS relative units.
//!
//! Lengths are parsed with their units intact (`em`, `rem`, viewport units,
//! etc.). This module resolves them to pixels once, at the resolved-project
//! boundary, so layout and rendering only ever see `Points`/`Percent`.

use std::sync::OnceLock;

use regex::Regex;

use crate::animation::PropertyAnimation;
use crate::node::Node;
use crate::style::{
    default_font_size_for_tag, Perspective, Style, DEFAULT_TEXT_FONT_SIZE,
};
use crate::values::{
    parse_length_token, BoxEdges, LengthPercentage, LengthPercentageAuto, RelativeLength,
    RelativeUnit,
};

/// Root font size used when `meta.rootFontSize` is absent.
pub const DEFAULT_ROOT_FONT_SIZE: f32 = 16.0;

/// Viewport and root-font context used to resolve relative units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StyleContext {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub root_font_size: f32,
}

impl StyleContext {
    pub fn new(viewport_width: f32, viewport_height: f32, root_font_size: f32) -> Self {
        let root_font_size = if root_font_size.is_finite() && root_font_size > 0.0 {
            root_font_size
        } else {
            DEFAULT_ROOT_FONT_SIZE
        };
        Self {
            viewport_width,
            viewport_height,
            root_font_size,
        }
    }

    fn viewport_base(&self, unit: RelativeUnit) -> f32 {
        match unit {
            RelativeUnit::Vh => self.viewport_height,
            RelativeUnit::Vw => self.viewport_width,
            RelativeUnit::Vmin => self.viewport_width.min(self.viewport_height),
            RelativeUnit::Vmax => self.viewport_width.max(self.viewport_height),
            RelativeUnit::Em | RelativeUnit::Rem => 0.0,
        }
    }

    /// Resolves a relative length against an `em` base. `rem` also ignores the
    /// `em` base and uses the root font size.
    fn resolve_relative(&self, rel: RelativeLength, em_base: f32) -> f32 {
        let value = match rel.unit {
            RelativeUnit::Em => em_base * rel.value,
            RelativeUnit::Rem => self.root_font_size * rel.value,
            RelativeUnit::Vh
            | RelativeUnit::Vw
            | RelativeUnit::Vmin
            | RelativeUnit::Vmax => self.viewport_base(rel.unit) * rel.value / 100.0,
        };
        if value.is_finite() {
            value
        } else {
            0.0
        }
    }

    fn resolve_length(&self, length: LengthPercentage, em_base: f32) -> LengthPercentage {
        match length {
            LengthPercentage::Relative(rel) => {
                LengthPercentage::Points(self.resolve_relative(rel, em_base))
            }
            other => other,
        }
    }

    fn resolve_length_auto(
        &self,
        length: LengthPercentageAuto,
        em_base: f32,
    ) -> LengthPercentageAuto {
        match length {
            LengthPercentageAuto::Relative(rel) => {
                LengthPercentageAuto::Points(self.resolve_relative(rel, em_base))
            }
            other => other,
        }
    }

    /// Resolves a `fontSize`. Percentages and `em` are relative to the parent
    /// font size; `rem` is relative to the root.
    fn resolve_font_size(&self, length: LengthPercentage, parent_font_size: f32) -> f32 {
        let value = match length {
            LengthPercentage::Points(px) => px,
            LengthPercentage::Percent(pct) => parent_font_size * pct,
            LengthPercentage::Relative(rel) => match rel.unit {
                RelativeUnit::Em => parent_font_size * rel.value,
                RelativeUnit::Rem => self.root_font_size * rel.value,
                RelativeUnit::Vh
                | RelativeUnit::Vw
                | RelativeUnit::Vmin
                | RelativeUnit::Vmax => {
                    self.viewport_base(rel.unit) * rel.value / 100.0
                }
            },
        };
        if value.is_finite() {
            value.max(0.0)
        } else {
            0.0
        }
    }

    /// `lineHeight` is passed to Skia as a multiplier, so relative units are
    /// converted to the equivalent multiplier rather than to pixels.
    fn resolve_line_height(
        &self,
        length: LengthPercentage,
        own_font_size: f32,
    ) -> LengthPercentage {
        let multiplier = match length {
            LengthPercentage::Points(value) => return LengthPercentage::Points(value),
            LengthPercentage::Percent(pct) => pct,
            LengthPercentage::Relative(rel) => match rel.unit {
                RelativeUnit::Em => rel.value,
                RelativeUnit::Rem => {
                    if own_font_size > 0.0 {
                        self.root_font_size * rel.value / own_font_size
                    } else {
                        0.0
                    }
                }
                RelativeUnit::Vh
                | RelativeUnit::Vw
                | RelativeUnit::Vmin
                | RelativeUnit::Vmax => {
                    if own_font_size > 0.0 {
                        self.viewport_base(rel.unit) * rel.value / 100.0 / own_font_size
                    } else {
                        0.0
                    }
                }
            },
        };
        LengthPercentage::Points(multiplier)
    }
}

/// Resolves relative units for a tree of nodes in place.
pub fn compute_node_styles(nodes: &mut [Node], ctx: &StyleContext) {
    for node in nodes {
        compute_one_node(node, ctx, ctx.root_font_size);
    }
}

fn compute_one_node(node: &mut Node, ctx: &StyleContext, parent_font_size: f32) {
    let own_font_size = match node.style.as_ref().and_then(|s| s.font_size) {
        Some(font_size) => ctx.resolve_font_size(font_size, parent_font_size),
        None => default_font_size_for_node(node, parent_font_size),
    };

    if let Some(style) = node.style.as_mut() {
        if style.font_size.is_some() {
            style.font_size = Some(LengthPercentage::Points(own_font_size));
        }
        resolve_style_lengths(style, ctx, own_font_size);
    }

    resolve_animation_lengths(&mut node.animations, ctx, own_font_size, parent_font_size);

    for child in &mut node.children {
        compute_one_node(child, ctx, own_font_size);
    }
}

/// The effective font size used for `em` when no explicit `fontSize` exists.
///
/// Tag-based text defaults (`h1` = 72px, `p` = 24px, generic = 20px) are what
/// the renderer actually paints, so they must also be the `em` base. Container
/// nodes without text inherit the parent size. Table internals inherit the
/// table's computed size, which itself defaults to the generic 20px.
fn default_font_size_for_node(node: &Node, parent_font_size: f32) -> f32 {
    let tag = node.tag.to_ascii_lowercase();

    if tag == "table" {
        return DEFAULT_TEXT_FONT_SIZE;
    }
    if is_table_internal_tag(&tag) {
        return parent_font_size;
    }
    if is_default_text_tag(&tag)
        || (node.content.is_some() && !is_non_text_tag(&tag))
    {
        return default_font_size_for_tag(&tag);
    }
    parent_font_size
}

fn is_default_text_tag(tag: &str) -> bool {
    matches!(
        tag,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span"
    )
}

fn is_table_internal_tag(tag: &str) -> bool {
    matches!(
        tag,
        "thead" | "tbody" | "tfoot" | "tr" | "td" | "th" | "caption" | "colgroup" | "col"
    )
}

/// Tags whose `content` is not painted as ordinary text, matching the renderer.
fn is_non_text_tag(tag: &str) -> bool {
    matches!(
        tag,
        "chart"
            | "rich-code"
            | "lottie"
            | "skottie"
            | "kpi"
            | "qrcode"
            | "video"
            | "img"
            | "image"
            | "svg"
            | "shape"
            | "camera"
            | "narrator"
            | "progress"
            | "counter"
            | "ticker"
            | "callout"
            | "cursor"
            | "compare"
            | "waveform"
            | "captions"
            | "table"
            | "math"
            | "typst"
            | "3d"
            | "particles"
            | "terminal"
    )
}

fn map_lp<F>(slot: &mut Option<LengthPercentage>, f: F)
where
    F: Fn(LengthPercentage) -> LengthPercentage,
{
    if let Some(value) = slot.as_ref() {
        *slot = Some(f(*value));
    }
}

fn map_lpa<F>(slot: &mut Option<LengthPercentageAuto>, f: F)
where
    F: Fn(LengthPercentageAuto) -> LengthPercentageAuto,
{
    if let Some(value) = slot.as_ref() {
        *slot = Some(f(*value));
    }
}

fn resolve_edges(edges: &mut BoxEdges, ctx: &StyleContext, em_base: f32) {
    edges.top = ctx.resolve_length(edges.top, em_base);
    edges.right = ctx.resolve_length(edges.right, em_base);
    edges.bottom = ctx.resolve_length(edges.bottom, em_base);
    edges.left = ctx.resolve_length(edges.left, em_base);
}

fn resolve_style_lengths(style: &mut Style, ctx: &StyleContext, own_font_size: f32) {
    // Layout lengths that may legitimately remain percentages for Taffy.
    map_lpa(&mut style.flex_basis, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.width, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.height, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.min_width, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.min_height, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.max_width, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.max_height, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_top, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_right, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_bottom, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.margin_left, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.top, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.right, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.bottom, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.left, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.x, |v| ctx.resolve_length_auto(v, own_font_size));
    map_lpa(&mut style.y, |v| ctx.resolve_length_auto(v, own_font_size));

    if let Some(edges) = style.padding.as_mut() {
        resolve_edges(edges, ctx, own_font_size);
    }
    for slot in [
        &mut style.padding_top,
        &mut style.padding_right,
        &mut style.padding_bottom,
        &mut style.padding_left,
        &mut style.gap,
        &mut style.row_gap,
        &mut style.column_gap,
        &mut style.grid_gap,
        &mut style.grid_row_gap,
        &mut style.grid_column_gap,
        &mut style.letter_spacing,
        &mut style.word_spacing,
        &mut style.border_radius,
        &mut style.border_top_left_radius,
        &mut style.border_top_right_radius,
        &mut style.border_bottom_left_radius,
        &mut style.border_bottom_right_radius,
        &mut style.border_width,
        &mut style.border_top_width,
        &mut style.border_right_width,
        &mut style.border_bottom_width,
        &mut style.border_left_width,
        &mut style.outline_width,
        &mut style.outline_offset,
        &mut style.text_stroke_width,
        &mut style.text_decoration_thickness,
        &mut style.baseline_shift,
        &mut style.border_spacing,
    ] {
        map_lp(slot, |v| ctx.resolve_length(v, own_font_size));
    }

    // `fontSize` was handled before this function ran.
    if let Some(line_height) = style.line_height {
        style.line_height = Some(ctx.resolve_line_height(line_height, own_font_size));
    }

    if let Some(Perspective::Length(raw)) = style.perspective.as_ref() {
        if let Ok(length) = parse_length_token(raw) {
            let resolved = match length {
                LengthPercentage::Points(px) => Some(px),
                LengthPercentage::Percent(pct) => {
                    Some(ctx.viewport_width.min(ctx.viewport_height) * pct)
                }
                LengthPercentage::Relative(rel) => {
                    Some(ctx.resolve_relative(rel, own_font_size))
                }
            };
            if let Some(px) = resolved {
                style.perspective = Some(Perspective::Number(px));
            }
        }
    }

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
            *slot = Some(normalize_relative_units(raw, ctx, own_font_size));
        }
    }

    // `flex` is a JSON value that may be a string shorthand.
    if let Some(serde_json::Value::String(raw)) = style.flex.as_ref() {
        let normalized = normalize_relative_units(raw, ctx, own_font_size);
        style.flex = Some(serde_json::Value::String(normalized));
    }
}

fn animation_property_key(prop: &str) -> String {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop);
    stripped.to_lowercase().replace(['-', '_'], "")
}

fn is_typed_length_property(key: &str) -> bool {
    matches!(
        key,
        "flexbasis"
            | "width"
            | "height"
            | "minwidth"
            | "minheight"
            | "maxwidth"
            | "maxheight"
            | "padding"
            | "paddingtop"
            | "paddingright"
            | "paddingbottom"
            | "paddingleft"
            | "margin"
            | "margintop"
            | "marginright"
            | "marginbottom"
            | "marginleft"
            | "gap"
            | "rowgap"
            | "columngap"
            | "gridgap"
            | "gridrowgap"
            | "gridcolumngap"
            | "top"
            | "right"
            | "bottom"
            | "left"
            | "x"
            | "y"
            | "fontsize"
            | "lineheight"
            | "letterspacing"
            | "wordspacing"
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
            | "outlineoffset"
            | "textstrokewidth"
            | "textdecorationthickness"
            | "baselineshift"
            | "borderspacing"
            | "perspective"
    )
}

fn is_string_length_property(key: &str) -> bool {
    matches!(
        key,
        "flex"
            | "gridtemplatecolumns"
            | "gridtemplaterows"
            | "gridautocolumns"
            | "gridautorows"
            | "border"
            | "bordertop"
            | "borderright"
            | "borderbottom"
            | "borderleft"
            | "outline"
            | "boxshadow"
            | "textshadow"
            | "textstroke"
            | "objectposition"
            | "transform"
            | "transformorigin"
            | "perspectiveorigin"
            | "clippath"
            | "filter"
            | "backdropfilter"
            | "background"
            | "backgroundimage"
            | "backgroundposition"
            | "backgroundsize"
            | "mask"
            | "maskimage"
            | "masksize"
            | "maskposition"
    )
}

fn resolve_animation_lengths(
    animations: &mut [PropertyAnimation],
    ctx: &StyleContext,
    own_font_size: f32,
    parent_font_size: f32,
) {
    for animation in animations {
        for (prop, keyframe) in animation.properties.iter_mut() {
            let key = animation_property_key(prop);
            if let Some(from) = keyframe.from.as_ref() {
                if let Some(normalized) =
                    normalize_animation_value(&key, from, ctx, own_font_size, parent_font_size)
                {
                    keyframe.from = Some(normalized);
                }
            }
            if let Some(normalized) = normalize_animation_value(
                &key,
                &keyframe.to,
                ctx,
                own_font_size,
                parent_font_size,
            ) {
                keyframe.to = normalized;
            }
        }
    }
}

fn normalize_animation_value(
    key: &str,
    value: &serde_json::Value,
    ctx: &StyleContext,
    own_font_size: f32,
    parent_font_size: f32,
) -> Option<serde_json::Value> {
    let raw = value.as_str()?;
    if key == "fontsize" {
        let length = parse_length_token(raw).ok()?;
        let px = ctx.resolve_font_size(length, parent_font_size);
        return Some(serde_json::Value::String(format_px(px)));
    }
    if key == "lineheight" {
        let length = parse_length_token(raw).ok()?;
        let resolved = ctx.resolve_line_height(length, own_font_size);
        return Some(serde_json::Value::String(format_number(resolved.to_px())));
    }
    if is_typed_length_property(key) {
        let length = parse_length_token(raw).ok()?;
        let resolved = ctx.resolve_length(length, own_font_size);
        return match resolved {
            LengthPercentage::Points(px) => {
                Some(serde_json::Value::String(format_px(px)))
            }
            LengthPercentage::Percent(pct) => Some(serde_json::Value::String(format!(
                "{}%",
                pct * 100.0
            ))),
            LengthPercentage::Relative(_) => None,
        };
    }
    if is_string_length_property(key) {
        return Some(serde_json::Value::String(normalize_relative_units(
            raw,
            ctx,
            own_font_size,
        )));
    }
    None
}

fn relative_unit_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?i)-?(?:\d+(?:\.\d*)?|\.\d+)(?:rem|vmin|vmax|em|vh|vw)\b").unwrap()
    })
}

/// Rewrites relative-unit tokens inside a free-form CSS string. Percentages
/// and absolute lengths are left untouched. Strings containing `url(...)` are
/// skipped so data URIs can never be altered.
fn normalize_relative_units(raw: &str, ctx: &StyleContext, em_base: f32) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("url(") {
        return raw.to_string();
    }
    const UNIT_MARKERS: [&str; 6] = ["em", "rem", "vh", "vw", "vmin", "vmax"];
    if !UNIT_MARKERS.iter().any(|marker| lower.contains(marker)) {
        return raw.to_string();
    }
    relative_unit_regex()
        .replace_all(raw, |caps: &regex::Captures<'_>| {
            let token = caps.get(0).map(|m| m.as_str()).unwrap_or("");
            match parse_length_token(token) {
                Ok(LengthPercentage::Relative(rel)) => {
                    format_px(ctx.resolve_relative(rel, em_base))
                }
                _ => token.to_string(),
            }
        })
        .into_owned()
}

fn format_number(value: f32) -> String {
    let value = if value.is_finite() { value } else { 0.0 };
    let rounded = (value * 1000.0).round() / 1000.0;
    if (rounded.fract()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let text = format!("{:.3}", rounded);
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn format_px(value: f32) -> String {
    format!("{}px", format_number(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::Style;

    fn ctx() -> StyleContext {
        StyleContext::new(1000.0, 500.0, 16.0)
    }

    fn node(style: Style) -> Node {
        Node {
            tag: "div".to_string(),
            style: Some(style),
            ..Default::default()
        }
    }

    #[test]
    fn resolves_em_and_rem() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem))),
            padding: Some(BoxEdges {
                top: LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Em)),
                right: LengthPercentage::Points(0.0),
                bottom: LengthPercentage::Points(0.0),
                left: LengthPercentage::Points(0.0),
            }),
            ..Default::default()
        })];
        nodes[0].children.push(Node {
            tag: "p".to_string(),
            style: Some(Style {
                padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                    0.5,
                    RelativeUnit::Em,
                ))),
                ..Default::default()
            }),
            ..Default::default()
        });

        compute_node_styles(&mut nodes, &ctx());

        let root = &nodes[0];
        assert_eq!(root.style.as_ref().unwrap().font_size, Some(LengthPercentage::Points(32.0)));
        assert_eq!(
            root.style.as_ref().unwrap().padding.unwrap().top,
            LengthPercentage::Points(32.0)
        );
        assert_eq!(
            nodes[0].children[0].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(12.0)),
            "p without fontSize uses its 24px tag default, so 0.5em is 12px"
        );
    }

    #[test]
    fn uses_tag_default_font_size_for_em() {
        let mut heading = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        heading.tag = "h1".to_string();

        let mut paragraph = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        paragraph.tag = "p".to_string();
        paragraph.content = Some("Paragraph".to_string());

        let mut generic_text = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        generic_text.content = Some("Generic text".to_string());

        let container = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });

        let mut nodes = vec![heading, paragraph, generic_text, container];
        compute_node_styles(&mut nodes, &ctx());

        assert_eq!(
            nodes[0].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(72.0)),
            "h1 should use the 72px tag default"
        );
        assert_eq!(
            nodes[1].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(24.0)),
            "p should use the 24px tag default"
        );
        assert_eq!(
            nodes[2].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(20.0)),
            "generic text should use the 20px default"
        );
        assert_eq!(
            nodes[3].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(16.0)),
            "a container without text should inherit the root size"
        );
    }

    #[test]
    fn table_cells_inherit_the_table_font_size_for_em() {
        let mut table = node(Style {
            font_size: Some(LengthPercentage::Points(26.0)),
            ..Default::default()
        });
        table.tag = "table".to_string();

        let mut cell = node(Style {
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(
                1.0,
                RelativeUnit::Em,
            ))),
            ..Default::default()
        });
        cell.tag = "td".to_string();
        table.children.push(cell);

        let mut nodes = vec![table];
        compute_node_styles(&mut nodes, &ctx());

        assert_eq!(
            nodes[0].children[0].style.as_ref().unwrap().padding_top,
            Some(LengthPercentage::Points(26.0)),
            "td should inherit the table's computed font size"
        );
    }

    #[test]
    fn resolves_viewport_units() {
        let mut nodes = vec![node(Style {
            width: Some(LengthPercentageAuto::Relative(RelativeLength::new(50.0, RelativeUnit::Vw))),
            height: Some(LengthPercentageAuto::Relative(RelativeLength::new(50.0, RelativeUnit::Vh))),
            min_width: Some(LengthPercentageAuto::Relative(RelativeLength::new(10.0, RelativeUnit::Vmin))),
            max_width: Some(LengthPercentageAuto::Relative(RelativeLength::new(10.0, RelativeUnit::Vmax))),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.width, Some(LengthPercentageAuto::Points(500.0)));
        assert_eq!(style.height, Some(LengthPercentageAuto::Points(250.0)));
        assert_eq!(style.min_width, Some(LengthPercentageAuto::Points(50.0)));
        assert_eq!(style.max_width, Some(LengthPercentageAuto::Points(100.0)));
    }

    #[test]
    fn resolves_font_size_percentage_and_line_height() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Em))),
            line_height: Some(LengthPercentage::Relative(RelativeLength::new(1.5, RelativeUnit::Em))),
            ..Default::default()
        })];
        nodes[0].children.push(Node {
            tag: "p".to_string(),
            style: Some(Style {
                font_size: Some(LengthPercentage::Percent(0.5)),
                ..Default::default()
            }),
            ..Default::default()
        });
        compute_node_styles(&mut nodes, &ctx());
        assert_eq!(
            nodes[0].style.as_ref().unwrap().line_height,
            Some(LengthPercentage::Points(1.5))
        );
        assert_eq!(
            nodes[0].children[0].style.as_ref().unwrap().font_size,
            Some(LengthPercentage::Points(16.0))
        );
    }

    #[test]
    fn normalizes_free_form_length_strings() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Points(20.0)),
            grid_template_columns: Some("2em 1fr".to_string()),
            border: Some("0.1em solid #fff".to_string()),
            transform: Some("translateX(2em) translateY(10vmin) translateZ(10vmax)".to_string()),
            box_shadow: Some("0 0.5em 1em #000".to_string()),
            background_image: Some("url(data:image/svg+xml;base64,2em)".to_string()),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let style = nodes[0].style.as_ref().unwrap();
        assert_eq!(style.grid_template_columns.as_deref(), Some("40px 1fr"));
        assert_eq!(style.border.as_deref(), Some("2px solid #fff"));
        assert_eq!(
            style.transform.as_deref(),
            Some("translateX(40px) translateY(50px) translateZ(100px)")
        );
        assert_eq!(style.box_shadow.as_deref(), Some("0 10px 20px #000"));
        assert_eq!(
            style.background_image.as_deref(),
            Some("url(data:image/svg+xml;base64,2em)")
        );
    }

    #[test]
    fn normalizes_animation_keyframes() {
        use crate::animation::KeyframeProperty;
        use std::collections::HashMap;

        let mut properties = HashMap::new();
        properties.insert(
            "width".to_string(),
            KeyframeProperty {
                from: Some(serde_json::json!("2em")),
                to: serde_json::json!("50%"),
            },
        );
        properties.insert(
            "transform".to_string(),
            KeyframeProperty {
                from: Some(serde_json::json!("translateX(1em)")),
                to: serde_json::json!("translateX(100px)"),
            },
        );
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Points(20.0)),
            ..Default::default()
        })];
        nodes[0].animations.push(PropertyAnimation {
            trigger: "0s".to_string(),
            duration: "1s".to_string(),
            easing: None,
            properties,
        });
        compute_node_styles(&mut nodes, &ctx());
        let anim = &nodes[0].animations[0];
        assert_eq!(anim.properties["width"].from, Some(serde_json::json!("40px")));
        assert_eq!(anim.properties["width"].to, serde_json::json!("50%"));
        assert_eq!(
            anim.properties["transform"].from,
            Some(serde_json::json!("translateX(20px)"))
        );
    }

    #[test]
    fn pass_is_idempotent() {
        let mut nodes = vec![node(Style {
            font_size: Some(LengthPercentage::Relative(RelativeLength::new(2.0, RelativeUnit::Rem))),
            padding_top: Some(LengthPercentage::Relative(RelativeLength::new(1.0, RelativeUnit::Em))),
            ..Default::default()
        })];
        compute_node_styles(&mut nodes, &ctx());
        let once = nodes[0].style.clone();
        compute_node_styles(&mut nodes, &ctx());
        assert_eq!(nodes[0].style, once);
    }
}
