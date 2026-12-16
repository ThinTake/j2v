use std::collections::HashMap;
use taffy::prelude as tf;
use kurbo::{Point, Rect, Size, Vec2};


use j2v_layout::{convert_style_with_calc, CalcTaffyTree, ParentLayoutContext};
use j2v_timeline::types::ResolvedNode;
use crate::fonts::FontRegistry;
use crate::text::{
    create_inline_paragraph, create_paragraph, inline_block_placeholder_rects, InlineRunItem,
    TextRenderParams,
};

#[derive(Clone)]
pub enum DynamicMeasure {
    RichCode(Box<ResolvedNode>),
    Counter(Box<ResolvedNode>),
    Progress(Box<ResolvedNode>),
    Ticker(Box<ResolvedNode>),
    Waveform(Box<ResolvedNode>),
    Captions(Box<ResolvedNode>),
    Svg(Box<ResolvedNode>),
    Shape(Box<ResolvedNode>),
}

/// Cross-node inline run measured as one shared `SkParagraph` (Phase 9B).
/// Pure `Send + Sync` data: the paragraph itself exists only inside the
/// measure callback (and, at paint time, in the thread-local text cache).
#[derive(Clone)]
pub struct InlineRunData {
    pub items: Vec<InlineRunItem>,
    pub text_align: skia_safe::textlayout::TextAlign,
    pub direction: Option<j2v_types::style::Direction>,
}

#[derive(Clone)]
pub struct LayoutMeasureContext {
    pub text: Option<String>,
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: u16,
    pub font_style: Option<j2v_types::style::FontStyle>,
    pub text_align: skia_safe::textlayout::TextAlign,
    pub line_height: Option<f32>,
    pub letter_spacing: Option<f32>,
    pub word_spacing: Option<f32>,
    pub direction: Option<j2v_types::style::Direction>,
    pub text_decoration: Option<j2v_types::style::TextDecoration>,
    pub font_variant_numeric: Option<j2v_types::style::FontVariantNumeric>,
    pub font_stretch: Option<f32>,
    pub font_kerning: Option<j2v_types::style::FontKerning>,
    pub font_variant_caps: Option<j2v_types::style::FontVariantCaps>,
    pub font_variant_ligatures: Option<j2v_types::style::FontVariantLigatures>,
    pub font_variation_settings: Option<String>,
    pub text_indent: Option<j2v_types::style::TextIndent>,
    pub text_align_last: Option<j2v_types::style::TextAlignLast>,
    pub tab_size: Option<j2v_types::style::TabSize>,
    pub text_decoration_line: Option<j2v_types::style::TextDecorationLine>,
    pub text_underline_offset: Option<f32>,
    pub text_underline_position: Option<j2v_types::style::TextUnderlinePosition>,
    pub text_decoration_skip_ink: Option<j2v_types::style::TextDecorationSkipInk>,
    pub font_feature_settings: Option<String>,
    pub text_transform: Option<j2v_types::style::TextTransform>,
    pub white_space: Option<j2v_types::style::WhiteSpace>,
    pub text_wrap: Option<j2v_types::style::TextWrap>,
    pub text_overflow: Option<j2v_types::style::TextOverflow>,
    pub line_clamp: Option<usize>,
    pub baseline_shift: Option<f32>,
    pub word_break: Option<j2v_types::style::WordBreak>,
    pub overflow_wrap: Option<j2v_types::style::OverflowWrap>,
    pub intrinsic_size: Option<(f32, f32)>,
    /// Inline Formatting Context run (Phase 9B): the container is a single
    /// Taffy leaf measured by shaping one shared paragraph for all items.
    pub inline_run: Option<InlineRunData>,
    /// `<table>` subtree: taffy knows nothing about CSS table layout, so the
    /// measure callback runs the real table algorithm to get the box size.
    pub table_node: Option<Box<ResolvedNode>>,
    /// Content-driven leaf (rich-code, counter, progress, ...). The measure
    /// callback dispatches to `auto_size` so these nodes get a natural size
    /// when the author omits width/height instead of collapsing to zero.
    pub dynamic_node: Option<DynamicMeasure>,
}

impl LayoutMeasureContext {
    /// Non-text leaf: either a tag with a known intrinsic size, or a `<table>`
    /// whose size comes from the CSS table algorithm.
    fn leaf(intrinsic_size: Option<(f32, f32)>, table_node: Option<Box<ResolvedNode>>) -> Self {
        Self {
            text: None,
            font_family: "Google Sans".to_string(),
            font_size: 20.0,
            font_weight: 400,
            font_style: None,
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: None,
            letter_spacing: None,
            word_spacing: None,
            direction: None,
            text_decoration: None,
            font_variant_numeric: None,
            font_stretch: None,
            font_kerning: None,
            font_variant_caps: None,
            font_variant_ligatures: None,
            font_variation_settings: None,
            text_indent: None,
            text_align_last: None,
            tab_size: None,
            text_decoration_line: None,
            text_underline_offset: None,
            text_underline_position: None,
            text_decoration_skip_ink: None,
            font_feature_settings: None,
            text_transform: None,
            white_space: None,
            text_wrap: None,
            text_overflow: None,
            line_clamp: None,
            baseline_shift: None,
            word_break: None,
            overflow_wrap: None,
            intrinsic_size,
            table_node,
            dynamic_node: None,
            inline_run: None,
        }
    }

    /// IFC leaf: one Taffy box whose size comes from the shared paragraph.
    fn inline_run(
        items: Vec<InlineRunItem>,
        text_align: skia_safe::textlayout::TextAlign,
        direction: Option<j2v_types::style::Direction>,
    ) -> Self {
        Self {
            text: None,
            font_family: "Google Sans".to_string(),
            font_size: 20.0,
            font_weight: 400,
            font_style: None,
            text_align,
            line_height: None,
            letter_spacing: None,
            word_spacing: None,
            direction,
            text_decoration: None,
            font_variant_numeric: None,
            font_stretch: None,
            font_kerning: None,
            font_variant_caps: None,
            font_variant_ligatures: None,
            font_variation_settings: None,
            text_indent: None,
            text_align_last: None,
            tab_size: None,
            text_decoration_line: None,
            text_underline_offset: None,
            text_underline_position: None,
            text_decoration_skip_ink: None,
            font_feature_settings: None,
            text_transform: None,
            white_space: None,
            text_wrap: None,
            text_overflow: None,
            line_clamp: None,
            baseline_shift: None,
            word_break: None,
            overflow_wrap: None,
            intrinsic_size: None,
            table_node: None,
            dynamic_node: None,
            inline_run: Some(InlineRunData {
                items,
                text_align,
                direction,
            }),
        }
    }

    /// Content-driven leaf measured by `auto_size` during layout.
    fn dynamic(dynamic_node: DynamicMeasure) -> Self {
        Self {
            text: None,
            font_family: "Google Sans".to_string(),
            font_size: 20.0,
            font_weight: 400,
            font_style: None,
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: None,
            letter_spacing: None,
            word_spacing: None,
            direction: None,
            text_decoration: None,
            font_variant_numeric: None,
            font_stretch: None,
            font_kerning: None,
            font_variant_caps: None,
            font_variant_ligatures: None,
            font_variation_settings: None,
            text_indent: None,
            text_align_last: None,
            tab_size: None,
            text_decoration_line: None,
            text_underline_offset: None,
            text_underline_position: None,
            text_decoration_skip_ink: None,
            font_feature_settings: None,
            text_transform: None,
            white_space: None,
            text_wrap: None,
            text_overflow: None,
            line_clamp: None,
            baseline_shift: None,
            word_break: None,
            overflow_wrap: None,
            intrinsic_size: None,
            table_node: None,
            dynamic_node: Some(dynamic_node),
            inline_run: None,
        }
    }
}

use std::sync::{Arc, Mutex};

pub fn get_node_key(node: &ResolvedNode) -> String {
    node.id
        .clone()
        .or_else(|| node.node.id.clone())
        .unwrap_or_else(|| format!("{}_{:p}", node.tag, node))
}

/// HTML tags that are inline-level by default (UA stylesheet).
/// HTML Phase 2: unified 29-tag list (25 promoted inline tags + the
/// pre-existing `span`/`strong`/`em`/`label`); Phase 4 adds `output`.
pub const INLINE_TAGS: &[&str] = &[
    "span", "strong", "b", "em", "i", "u", "s", "code", "kbd", "samp", "mark", "small", "sub",
    "sup", "a", "abbr", "cite", "dfn", "var", "q", "time", "data", "bdi", "bdo", "del", "ins",
    "br", "wbr", "label", "output",
];

fn is_inline_level_child(child: &ResolvedNode) -> bool {
    let style = child.node.style.as_ref();
    // Out-of-flow children never join the inline run.
    if matches!(
        style.and_then(|s| s.position),
        Some(j2v_types::style::Position::Absolute) | Some(j2v_types::style::Position::Fixed)
    ) {
        return false;
    }
    match style.and_then(|s| s.display) {
        Some(j2v_types::style::Display::Inline)
        | Some(j2v_types::style::Display::InlineBlock) => true,
        Some(_) => false,
        None => INLINE_TAGS
            .iter()
            .any(|tag| child.tag.eq_ignore_ascii_case(tag)),
    }
}

/// Phase 9B: a container establishes an Inline Formatting Context when it is
/// not a flex/grid (or boxless/none) container, has children, and every
/// non-`display: none` child is inline-level. Callers additionally require
/// the container's own `content` to be empty — own text keeps the legacy
/// single-node path.
pub fn is_inline_formatting_container(
    resolved: &ResolvedNode,
    style: Option<&j2v_types::style::Style>,
) -> bool {
    // HTML Phase 3: closed <details>/<dialog> never form an IFC (hidden
    // children must not leak into a shared paragraph).
    let tag_lower = resolved.tag.to_ascii_lowercase();
    if tag_lower == "dialog" && !crate::form_controls::is_open(&resolved.node.attrs) {
        return false;
    }
    if tag_lower == "details" && !crate::form_controls::is_open(&resolved.node.attrs) {
        return false;
    }
    if resolved.children.is_empty() {
        return false;
    }
    if let Some(s) = style {
        if matches!(
            s.display,
            Some(j2v_types::style::Display::Flex)
                | Some(j2v_types::style::Display::Grid)
                | Some(j2v_types::style::Display::None)
                | Some(j2v_types::style::Display::Contents)
        ) {
            return false;
        }
    }
    let mut any_inline = false;
    for child in &resolved.children {
        if child.node.style.as_ref().and_then(|s| s.display)
            == Some(j2v_types::style::Display::None)
        {
            continue;
        }
        if !is_inline_level_child(child) {
            return false;
        }
        any_inline = true;
    }
    any_inline
}

pub fn text_align_of(style: &j2v_types::style::Style) -> skia_safe::textlayout::TextAlign {
    match style.text_align {
        Some(j2v_types::style::TextAlign::Center) => skia_safe::textlayout::TextAlign::Center,
        Some(j2v_types::style::TextAlign::Right) => skia_safe::textlayout::TextAlign::Right,
        Some(j2v_types::style::TextAlign::Justify) => skia_safe::textlayout::TextAlign::Justify,
        _ => skia_safe::textlayout::TextAlign::Left,
    }
}

/// Layout-time record of one IFC container, consumed by the post-pass in
/// `compute_scene_layout_impl` that resolves `InlineBlock` placeholder
/// rects once Taffy has finalized the container box.
pub struct InlineContainerRecord {
    pub container_key: String,
    pub style: j2v_types::style::Style,
    pub items: Vec<InlineRunItem>,
}

fn length_auto_px(value: &j2v_types::values::LengthPercentageAuto, basis: f32) -> f32 {
    match value {
        j2v_types::values::LengthPercentageAuto::Points(p) => *p,
        j2v_types::values::LengthPercentageAuto::Percent(p) => {
            if basis.is_finite() {
                p * basis
            } else {
                0.0
            }
        }
        j2v_types::values::LengthPercentageAuto::Calc(c) => {
            c.evaluate(if basis.is_finite() { basis } else { 0.0 })
        }
        // Relative lengths are resolved by the computed-style pass; an
        // unresolved one reaching layout contributes nothing.
        j2v_types::values::LengthPercentageAuto::Auto
        | j2v_types::values::LengthPercentageAuto::Relative(_) => 0.0,
    }
}

fn inline_node_text(node: &ResolvedNode) -> Option<String> {
    let tag = node.tag.to_ascii_lowercase();
    let raw = node.node.content.clone().or_else(|| {
        if matches!(
            tag.as_str(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span" | "label"
        ) || INLINE_TAGS.contains(&tag.as_str())
        {
            node.node
                .attrs
                .get("text")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| {
                    // HTML Phase 4: `<output>` shows `attrs.value` in IFC runs.
                    if tag == "output" {
                        crate::form_controls::attr_string_value(&node.node.attrs, "value")
                    } else {
                        None
                    }
                })
        } else {
            None
        }
    })?;
    if raw.is_empty() {
        return None;
    }
    Some(crate::text::decode_html_entities(&raw))
}

/// Concatenates all descendant inline text (for auto-sizing an
/// `inline-block` whose content is nested spans rather than own text).
fn collect_inline_text(node: &ResolvedNode, out: &mut String) {
    if let Some(text) = inline_node_text(node) {
        out.push_str(&text);
    }
    for child in &node.children {
        collect_inline_text(child, out);
    }
}

type JStyle = j2v_types::style::Style;

fn points_font_size(style: Option<&JStyle>) -> Option<f32> {
    style.and_then(|s| s.font_size.clone()).and_then(|lp| match lp {
        j2v_types::values::LengthPercentage::Points(p) => Some(p),
        _ => None,
    })
}

fn inline_text_span(
    node: &ResolvedNode,
    style: Option<&JStyle>,
    parent_style: &JStyle,
    text: String,
) -> InlineRunItem {
    let tag_lower = node.tag.to_ascii_lowercase();
    let font_size = points_font_size(style)
        .or_else(|| points_font_size(Some(parent_style)))
        .unwrap_or_else(|| j2v_types::style::default_font_size_for_tag(&tag_lower));
    let font_weight = style
        .and_then(|s| s.font_weight)
        .or(parent_style.font_weight)
        .map(|w| w.to_u16())
        .unwrap_or_else(|| j2v_types::style::default_font_weight_for_tag(&tag_lower));
    let white = skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0);
    // UA fallbacks (Phase 2) for styles that bypassed the computed pass;
    // in the real pipeline the computed pass already materialized these.
    let ua = j2v_types::style::ua_text_defaults_for_node(
        &tag_lower,
        tag_lower == "abbr" && node.node.attrs.contains_key("title"),
    );
    let baseline_shift = style
        .and_then(|s| s.baseline_shift_px())
        .or_else(|| {
            if tag_lower == "sub" {
                Some(-0.33 * font_size)
            } else if tag_lower == "sup" {
                Some(0.33 * font_size)
            } else {
                None
            }
        })
        .or_else(|| parent_style.baseline_shift_px());
    InlineRunItem::TextSpan {
        text,
        font_family: style
            .and_then(|s| s.font_family.clone())
            .or_else(|| parent_style.font_family.clone())
            .or_else(|| ua.font_family.map(str::to_string))
            .unwrap_or_else(|| "Google Sans".to_string()),
        font_size,
        font_weight,
        font_style: style
            .and_then(|s| s.font_style)
            .or(parent_style.font_style)
            .or(ua.font_style),
        color: style
            .and_then(|s| s.color)
            .or(parent_style.color)
            .or(ua.color)
            .map(|c| skia_safe::Color4f::new(c.r, c.g, c.b, c.a))
            .unwrap_or(white),
        background_color: style
            .and_then(|s| s.background_color)
            .or(ua.background_color)
            .map(|c| skia_safe::Color4f::new(c.r, c.g, c.b, c.a)),
        text_decoration: style
            .and_then(|s| s.text_decoration)
            .or(parent_style.text_decoration),
        letter_spacing: style
            .and_then(|s| s.letter_spacing_px())
            .or_else(|| parent_style.letter_spacing_px()),
        word_spacing: style
            .and_then(|s| s.word_spacing_px())
            .or_else(|| parent_style.word_spacing_px()),
        baseline_shift,
        text_decoration_line: style
            .and_then(|s| s.text_decoration_line)
            .or(parent_style.text_decoration_line)
            .or(ua.text_decoration_line),
        text_decoration_style: style
            .and_then(|s| s.text_decoration_style)
            .or(parent_style.text_decoration_style)
            .or(ua.text_decoration_style),
        webkit_text_fill_color: style
            .and_then(|s| s.webkit_text_fill_color)
            .or(parent_style.webkit_text_fill_color)
            .map(|c| skia_safe::Color4f::new(c.r, c.g, c.b, c.a)),
        font_stretch: style
            .and_then(|s| s.font_stretch.as_ref())
            .and_then(|f| f.percent_value())
            .or_else(|| {
                parent_style
                    .font_stretch
                    .as_ref()
                    .and_then(|f| f.percent_value())
            }),
        font_variation_settings: style
            .and_then(|s| s.font_variation_settings.clone())
            .or_else(|| parent_style.font_variation_settings.clone()),
    }
}

/// Measures an `inline-block` child for its placeholder slot. Explicit
/// `width`/`height` win; an auto size shrink-wraps the child's inline text
/// on one line. The baseline offset is the text ascent when the child has
/// text, else the box height (CSS: an empty inline-block's baseline is its
/// bottom margin edge).
fn measure_inline_block(
    node: &ResolvedNode,
    style: Option<&JStyle>,
    parent_style: &JStyle,
    font_registry: &FontRegistry,
    available_width: f32,
) -> (f32, f32, f32) {
    let mut width = style
        .and_then(|s| s.width.clone())
        .map(|v| length_auto_px(&v, available_width))
        .unwrap_or(0.0);
    // Percent/calc heights would need the container height, unknown here;
    // resolve against 0 (points/calc-px still work).
    let mut height = style
        .and_then(|s| s.height.clone())
        .map(|v| length_auto_px(&v, 0.0))
        .unwrap_or(0.0);

    let mut own_text = String::new();
    collect_inline_text(node, &mut own_text);
    let mut baseline_offset = height;
    if !own_text.trim().is_empty() && (width <= 0.0 || height <= 0.0) {
        let span = inline_text_span(node, style, parent_style, own_text);
        if let InlineRunItem::TextSpan {
            text,
            font_family,
            font_size,
            font_weight,
            font_style,
            color,
            ..
        } = &span
        {
            let params = TextRenderParams {
                text,
                font_family,
                font_size: *font_size,
                font_weight: *font_weight,
                font_style: *font_style,
                color: *color,
                ..Default::default()
            };
            let measure_w = if available_width.is_finite() && available_width > 0.0 {
                available_width.max(1.0)
            } else {
                100_000.0
            };
            let para = create_paragraph(&params, font_registry, measure_w);
            if width <= 0.0 {
                width = para.max_intrinsic_width().ceil();
            }
            if height <= 0.0 {
                height = para.height().ceil();
            }
            baseline_offset = para
                .get_line_metrics()
                .first()
                .map(|lm| lm.ascent as f32)
                .unwrap_or(height);
        }
    }
    (width.max(0.0), height.max(0.0), baseline_offset.max(0.0))
}

/// Typographic quotes for a `<q>` at the given nesting depth (Phase 2):
/// outer curly double, nested single.
pub fn q_quotes_for_depth(depth: usize) -> (&'static str, &'static str) {
    if depth == 0 {
        ("\u{201C}", "\u{201D}")
    } else {
        ("\u{2018}", "\u{2019}")
    }
}

/// Whether a `<bdo>` resolves to RTL: explicit `attrs.dir` wins, then the
/// computed `direction`, else LTR.
pub fn bdo_is_rtl(node: &ResolvedNode, style: Option<&JStyle>) -> bool {
    if let Some(dir) = node.node.attrs.get("dir").and_then(|v| v.as_str()) {
        if dir.trim().eq_ignore_ascii_case("rtl") {
            return true;
        }
        if dir.trim().eq_ignore_ascii_case("ltr") {
            return false;
        }
    }
    matches!(
        style.and_then(|s| s.direction),
        Some(j2v_types::style::Direction::Rtl)
    )
}

fn subtree_has_inline_text(node: &ResolvedNode) -> bool {
    if inline_node_text(node).is_some() {
        return true;
    }
    let tag = node.tag.to_ascii_lowercase();
    if tag == "br" || tag == "wbr" {
        return true;
    }
    // Author `::before`/`::after` synthesis is tagged in attrs by j2v-css.
    node.children.iter().any(subtree_has_inline_text)
}

fn has_pseudo_child(node: &ResolvedNode) -> bool {
    node.children
        .iter()
        .any(|c| c.node.attrs.contains_key("_pseudo"))
}

/// Effective parent style for nested inline children: the parent's style
/// overlaid with this node's own declarations (layout-time data only).
/// The computed pass materializes inherited metrics, but non-inherited
/// inline properties (decoration, background, baseline shift) must flow
/// down the ancestor chain here (e.g. `<a><b>bold link</b></a>`).
fn overlay_inline_style(parent: &JStyle, style: &JStyle, tag: &str) -> JStyle {
    let mut merged = parent.clone();
    if style.font_size.is_some() {
        merged.font_size = style.font_size.clone();
    }
    if style.font_weight.is_some() {
        merged.font_weight = style.font_weight;
    }
    if style.font_style.is_some() {
        merged.font_style = style.font_style;
    }
    if style.font_family.is_some() {
        merged.font_family = style.font_family.clone();
    }
    if style.color.is_some() {
        merged.color = style.color;
    }
    if style.background_color.is_some() {
        merged.background_color = style.background_color;
    }
    if style.text_decoration.is_some() {
        merged.text_decoration = style.text_decoration;
    }
    if style.text_decoration_line.is_some() {
        merged.text_decoration_line = style.text_decoration_line;
    }
    if style.text_decoration_style.is_some() {
        merged.text_decoration_style = style.text_decoration_style;
    }
    if style.letter_spacing.is_some() {
        merged.letter_spacing = style.letter_spacing.clone();
    }
    if style.word_spacing.is_some() {
        merged.word_spacing = style.word_spacing.clone();
    }
    if style.baseline_shift.is_some() {
        merged.baseline_shift = style.baseline_shift.clone();
    }
    if style.webkit_text_fill_color.is_some() {
        merged.webkit_text_fill_color = style.webkit_text_fill_color;
    }
    if style.font_stretch.is_some() {
        merged.font_stretch = style.font_stretch.clone();
    }
    if style.font_variation_settings.is_some() {
        merged.font_variation_settings = style.font_variation_settings.clone();
    }
    // Tag-implied sub/sup shift when the style bypassed the computed pass.
    if style.baseline_shift.is_none() && merged.baseline_shift.is_none() {
        let fs = points_font_size(Some(&merged))
            .unwrap_or_else(|| j2v_types::style::default_font_size_for_tag(tag));
        if tag == "sub" {
            merged.baseline_shift =
                Some(j2v_types::values::LengthPercentage::Points(-0.33 * fs));
        } else if tag == "sup" {
            merged.baseline_shift =
                Some(j2v_types::values::LengthPercentage::Points(0.33 * fs));
        }
    }
    merged
}

fn push_inline_items(
    node: &ResolvedNode,
    parent_style: &JStyle,
    font_registry: &FontRegistry,
    available_width: f32,
    q_depth: usize,
    out: &mut Vec<InlineRunItem>,
) {
    let style = node.node.style.as_ref();
    if style.and_then(|s| s.display) == Some(j2v_types::style::Display::None) {
        return;
    }
    if style.and_then(|s| s.display) == Some(j2v_types::style::Display::InlineBlock) {
        let (width, height, mut baseline_offset) =
            measure_inline_block(node, style, parent_style, font_registry, available_width);
        if let Some(shift) = style.and_then(|s| s.baseline_shift_px()) {
            // Placeholder baseline sits on the line baseline; the painted
            // text baseline is `top + ascent`, so offset = ascent + shift
            // raises (sup, +) or lowers (sub, -) it by the shift.
            baseline_offset = (baseline_offset + shift).max(0.0);
        }
        out.push(InlineRunItem::InlineBlock {
            node_key: get_node_key(node),
            width,
            height,
            baseline_offset,
        });
        return;
    }
    let tag_lower = node.tag.to_ascii_lowercase();
    // HTML Phase 2 void breaks: hard break / soft break opportunity.
    if tag_lower == "br" {
        out.push(inline_text_span(node, style, parent_style, "\n".to_string()));
        return;
    }
    if tag_lower == "wbr" {
        out.push(inline_text_span(
            node,
            style,
            parent_style,
            "\u{200B}".to_string(),
        ));
        return;
    }

    let merged_owned: Option<JStyle> = match style {
        Some(s) if !node.children.is_empty() => {
            Some(overlay_inline_style(parent_style, s, &tag_lower))
        }
        _ => None,
    };
    let fallback: &JStyle = merged_owned.as_ref().or(style).unwrap_or(parent_style);

    // Wrapper controls (Phase 2): <q> quotes, <bdo> bidi override,
    // <bdi> bidi isolate. Skipped for textless subtrees; <q> also yields
    // to author-supplied ::before/::after pseudo content.
    let mut close_control: Option<&'static str> = None;
    let mut child_q_depth = q_depth;
    let has_text = subtree_has_inline_text(node);
    match tag_lower.as_str() {
        "q" if has_text && !has_pseudo_child(node) => {
            let (open, close) = q_quotes_for_depth(q_depth);
            out.push(inline_text_span(node, style, parent_style, open.to_string()));
            close_control = Some(close);
            child_q_depth = q_depth + 1;
        }
        "bdo" if has_text => {
            let open = if bdo_is_rtl(node, style) {
                "\u{202E}"
            } else {
                "\u{202D}"
            };
            out.push(inline_text_span(node, style, parent_style, open.to_string()));
            close_control = Some("\u{202C}");
        }
        "bdi" if has_text => {
            out.push(inline_text_span(
                node,
                style,
                parent_style,
                "\u{2068}".to_string(),
            ));
            close_control = Some("\u{2069}");
        }
        _ => {}
    }

    if let Some(text) = inline_node_text(node) {
        let span = inline_text_span(node, style, parent_style, text);
        let shift = match &span {
            InlineRunItem::TextSpan {
                baseline_shift: Some(v),
                ..
            } if v.abs() > 0.01 => Some(*v),
            _ => None,
        };
        // Skia ignores TextStyle baseline shift: slot shifted leaf runs
        // through a baseline-aligned placeholder (painted at its rect by
        // the generic children pass), like rich-content <sub>/<sup>.
        // shortcut: wrapper tags (q/bdo/bdi) keep the carried shift
        // unapplied; upgrade when rich-content placeholders cover them.
        if let Some(shift) = shift {
            if node.children.is_empty() && !matches!(tag_lower.as_str(), "q" | "bdo" | "bdi") {
                let (width, height, baseline_offset) = measure_inline_block(
                    node,
                    style,
                    parent_style,
                    font_registry,
                    available_width,
                );
                out.push(InlineRunItem::InlineBlock {
                    node_key: get_node_key(node),
                    width,
                    height,
                    // offset = ascent + shift (see inline-block arm above).
                    baseline_offset: (baseline_offset + shift).max(0.0),
                });
            } else {
                out.push(span);
            }
        } else {
            out.push(span);
        }
    }
    for child in &node.children {
        push_inline_items(
            child,
            fallback,
            font_registry,
            available_width,
            child_q_depth,
            out,
        );
    }
    if let Some(close) = close_control {
        out.push(inline_text_span(
            node,
            style,
            parent_style,
            close.to_string(),
        ));
    }
}

/// Lowers an IFC container's inline children into one run of
/// [`InlineRunItem`]s. `available_width` is the container's definite content
/// width when known (`f32::INFINITY` otherwise) and only feeds percentage
/// inline-block sizes and auto text measurement. Child style animations are
/// not re-evaluated here — the run is built from the resolved (computed)
/// styles; upgrade by threading animated styles through when needed.
pub fn build_inline_run_items(
    container: &ResolvedNode,
    container_style: &JStyle,
    font_registry: &FontRegistry,
    available_width: f32,
) -> Vec<InlineRunItem> {
    let mut out = Vec::new();
    for child in &container.children {
        push_inline_items(
            child,
            container_style,
            font_registry,
            available_width,
            0,
            &mut out,
        );
    }
    out
}

#[derive(Debug, Clone)]
pub struct ComputedSceneLayout {
    pub root_bounds: Rect,
    pub node_bounds: HashMap<String, Rect>,
    pub abs_node_bounds: HashMap<String, Rect>,
    /// Phase 9B: IFC container key -> resolved inline run items (plain
    /// `Send + Sync` data; the shaped `SkParagraph` is rebuilt from these
    /// at paint time inside the text cache, never stored here).
    pub inline_runs: HashMap<String, Vec<InlineRunItem>>,
    /// Phase 9B: `inline-block` child key -> absolute placeholder rect.
    /// Mirrored into `abs_node_bounds` (same key/rect) and `node_bounds`
    /// (container-relative) so generic bounds walks keep working.
    pub inline_block_bounds: HashMap<String, Rect>,
}

/// Internal layout cache key for project-level overlays (null-byte prefixed to prevent any scene ID collision).
pub const OVERLAYS_LAYOUT_KEY: &str = "\0__j2v_overlays_layer__\0";

/// Thread-safe memoization cache for computed scene layouts.
/// Since scene AST node trees and project canvas dimensions are static,
/// layout computation (Taffy flexbox/grid + HarfBuzz text measurement) is computed
/// only once per unique scene ID and reused across all subsequent frames.
#[derive(Clone, Default)]
pub struct SceneLayoutCache {
    layouts: Arc<Mutex<HashMap<String, Arc<ComputedSceneLayout>>>>,
}

impl SceneLayoutCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_or_compute(
        &self,
        scene_id: &str,
        scene_nodes: &[&ResolvedNode],
        width: f32,
        height: f32,
        font_registry: &FontRegistry,
    ) -> Arc<ComputedSceneLayout> {
        let key = format!("{}:{:.1}x{:.1}:g{}", scene_id, width, height, font_registry.generation());
        if let Ok(map) = self.layouts.lock() {
            if let Some(cached) = map.get(&key) {
                return Arc::clone(cached);
            }
        }

        let computed = Arc::new(compute_scene_layout(scene_nodes, width, height, font_registry));
        if let Ok(mut map) = self.layouts.lock() {
            map.insert(key, Arc::clone(&computed));
        }
        computed
    }

    /// Computes the scene layout at `local_time`.
    ///
    /// Property animations can change layout-affecting values (`width`,
    /// `height`, `top`, `left`, padding, font-size, ...). Those must be
    /// evaluated before Taffy runs, otherwise painted nodes are positioned and
    /// sized from the static scene tree while their styles animate, which makes
    /// layout animations appear frozen in the rendered frames.
    ///
    /// Layouts for scenes without layout-affecting animations remain cached
    /// exactly as before. Animated layouts are computed per frame because their
    /// result depends on time.
    pub fn get_or_compute_at(
        &self,
        scene_id: &str,
        scene_nodes: &[&ResolvedNode],
        width: f32,
        height: f32,
        font_registry: &FontRegistry,
        local_time: f64,
        fps: u32,
    ) -> Arc<ComputedSceneLayout> {
        if scene_nodes
            .iter()
            .any(|node| node_has_layout_animations(node))
        {
            Arc::new(compute_scene_layout_at(
                scene_nodes,
                width,
                height,
                font_registry,
                local_time,
                fps,
            ))
        } else {
            self.get_or_compute(scene_id, scene_nodes, width, height, font_registry)
        }
    }

    /// Pre-warms layout computation for all scenes in a project.
    /// Guarantees that every frame—including scene cuts and transitions—is a 100% cache hit.
    pub fn prewarm_project(
        &self,
        project: &j2v_timeline::types::ResolvedProject,
        font_registry: &FontRegistry,
    ) {
        let w = project.width as f32;
        let h = project.height as f32;
        for scene in &project.scenes {
            let scene_nodes: Vec<&_> = scene.nodes.iter().collect();
            self.get_or_compute(&scene.id, &scene_nodes, w, h, font_registry);
        }
        if !project.overlays.is_empty() {
            let overlay_nodes: Vec<&_> = project.overlays.iter().collect();
            self.get_or_compute(OVERLAYS_LAYOUT_KEY, &overlay_nodes, w, h, font_registry);
        }
    }

    pub fn clear(&self) {
        if let Ok(mut map) = self.layouts.lock() {
            map.clear();
        }
    }
}

/// Normalizes an animation property key the same way the animation engine
/// does (`style.width`, `style-width` and `width` all target `width`).
fn normalized_animation_property(prop: &str) -> String {
    prop.strip_prefix("style.")
        .or_else(|| prop.strip_prefix("attrs."))
        .or_else(|| prop.strip_prefix("attr."))
        .unwrap_or(prop)
        .to_lowercase()
        .replace(['-', '_'], "")
}

/// Returns true when animating `prop` can change the box model / text metrics.
/// Purely visual properties (colour, shadows, transforms, ...) keep using the
/// cached static layout.
fn is_layout_affecting_property(prop: &str) -> bool {
    let prop = normalized_animation_property(prop);
    !matches!(
        prop.as_str(),
        // Paint-only colour / background / border decorations.
        "color"
            | "background"
            | "backgroundcolor"
            | "backgroundimage"
            | "backgroundsize"
            | "backgroundposition"
            | "backgroundrepeat"
            | "backgroundblendmode"
            | "backgroundclip"
            | "bordercolor"
            | "bordertopcolor"
            | "borderrightcolor"
            | "borderbottomcolor"
            | "borderleftcolor"
            | "borderstyle"
            | "bordertopstyle"
            | "borderrightstyle"
            | "borderbottomstyle"
            | "borderleftstyle"
            | "borderradius"
            | "bordertopleftradius"
            | "bordertoprightradius"
            | "borderbottomleftradius"
            | "borderbottomrightradius"
            | "boxshadow"
            | "outline"
            | "outlinewidth"
            | "outlinecolor"
            | "outlinestyle"
            | "outlineoffset"
            // Compositing / effects.
            | "opacity"
            | "transform"
            | "transformorigin"
            | "filter"
            | "backdropfilter"
            | "mixblendmode"
            | "isolation"
            | "clippath"
            | "mask"
            | "maskimage"
            | "masksize"
            | "maskposition"
            | "maskrepeat"
            | "masktype"
            | "perspective"
            | "perspectiveorigin"
            | "backfacevisibility"
            | "transformstyle"
            // Text decoration is painted inside the already-measured line box.
            | "textdecoration"
            | "textdecorationstyle"
            | "textdecorationcolor"
            | "textdecorationthickness"
            | "textstroke"
            | "textstrokewidth"
            | "textstrokecolor"
            | "textshadow"
            // Paint-order / visibility / overflow clipping.
            | "zindex"
            | "visibility"
            | "overflow"
            | "objectfit"
            | "objectposition"
            | "mathstate"
            | "mathtransition"
    )
}

fn node_has_layout_animations(node: &ResolvedNode) -> bool {
    let animated = node
        .node
        .animations
        .iter()
        .any(|anim| anim.properties.keys().any(|prop| is_layout_affecting_property(prop)));

    // Pre-baked frame scripts (`={{ ... }}` / `onFrame`) participate in
    // layout exactly when they touch the box model/text metrics — or when
    // they rewrite `content` (which changes intrinsic text measurement).
    // Paint-only dynamics (transform, opacity, colors) keep the cached
    // static layout.
    let baked_dynamic = node
        .node
        .baked_frames
        .as_ref()
        .map(|b| b.affects_layout || b.frames.iter().any(|f| f.content.is_some()))
        .unwrap_or(false);

    animated
        || baked_dynamic
        || node
            .children
            .iter()
            .any(|child| node_has_layout_animations(child))
}

pub fn compute_scene_layout(
    scene_nodes: &[&ResolvedNode],
    width: f32,
    height: f32,
    font_registry: &FontRegistry,
) -> ComputedSceneLayout {
    compute_scene_layout_impl(scene_nodes, width, height, font_registry, None)
}

/// Computes the layout with property animations evaluated at `local_time`.
pub fn compute_scene_layout_at(
    scene_nodes: &[&ResolvedNode],
    width: f32,
    height: f32,
    font_registry: &FontRegistry,
    local_time: f64,
    fps: u32,
) -> ComputedSceneLayout {
    compute_scene_layout_impl(
        scene_nodes,
        width,
        height,
        font_registry,
        Some((local_time, fps)),
    )
}

fn compute_scene_layout_impl(
    scene_nodes: &[&ResolvedNode],
    width: f32,
    height: f32,
    font_registry: &FontRegistry,
    animated_at: Option<(f64, u32)>,
) -> ComputedSceneLayout {
    let mut node_id_to_key = HashMap::new();

    let font_collection = font_registry.collection.clone();
    // Retained for IFC item building / post-pass shaping below (the measure
    // closure above owns `font_collection`).
    let font_collection_post = font_collection.clone();

    // The tree owns its `CalcArena`: converted styles mint calc handles
    // against it while nodes are built below, and layout resolves them
    // against containing-block bases. Tree and arena are strictly local to
    // this function — the cache only stores final `Rect`s.
    let mut tree = CalcTaffyTree::new(
        move |known_dims: tf::Size<Option<f32>>,
              available_space: tf::Size<tf::AvailableSpace>,
              _id: tf::NodeId,
              ctx: Option<&mut LayoutMeasureContext>,
              _style: &tf::Style|
         -> tf::Size<f32> {
            if let Some(context) = ctx {
                if let Some(text) = &context.text {
                    let max_w = match known_dims.width {

                        Some(w) => w,
                        None => match available_space.width {
                            tf::AvailableSpace::Definite(w) => w,
                            tf::AvailableSpace::MinContent => 0.0,
                            tf::AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    };

                    let params = TextRenderParams {
                        text,
                        font_family: &context.font_family,
                        font_size: context.font_size,
                        font_weight: context.font_weight,
                        font_style: context.font_style,
                        color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
                        text_align: context.text_align,
                        line_height: context.line_height,
                        letter_spacing: context.letter_spacing,
                        word_spacing: context.word_spacing,
                        typing_progress: None,
                        direction: context.direction,
                        text_decoration: context.text_decoration,
                        text_decoration_style: None,
                        text_decoration_color: None,
                        text_decoration_thickness: None,
                        foreground_shader: None,
                        stroke_paint: None,
                        text_shadow: None,
                        font_variant_numeric: context.font_variant_numeric,
                        font_stretch: context.font_stretch,
                        font_kerning: context.font_kerning,
                        font_variant_caps: context.font_variant_caps,
                        font_variant_ligatures: context.font_variant_ligatures,
                        font_variation_settings: context.font_variation_settings.as_deref(),
                        text_indent_px: context.text_indent.as_ref().map(|ti| {
                            ti.length.to_points(if max_w.is_finite() { max_w } else { 0.0 })
                        }),
                        text_indent_hanging: context
                            .text_indent
                            .as_ref()
                            .is_some_and(|ti| ti.hanging),
                        text_indent_each_line: context
                            .text_indent
                            .as_ref()
                            .is_some_and(|ti| ti.each_line),
                        text_align_last: context.text_align_last,
                        tab_size: context.tab_size.as_ref().map(|t| match t {
                            j2v_types::style::TabSize::Number(n) => (false, *n),
                            j2v_types::style::TabSize::Length(lp) => {
                                (true, lp.to_points(context.font_size))
                            }
                        }),
                        text_decoration_line: context.text_decoration_line,
                        text_underline_offset: context.text_underline_offset,
                        text_underline_position: context.text_underline_position,
                        text_decoration_skip_ink: context.text_decoration_skip_ink,
                        webkit_text_fill_color: None,
                        font_feature_settings: context.font_feature_settings.as_deref(),
                        text_transform: context.text_transform,
                        white_space: context.white_space,
                        text_wrap: context.text_wrap,
                        text_overflow: context.text_overflow,
                        line_clamp: context.line_clamp,
                        baseline_shift: context.baseline_shift,
                        word_break: context.word_break,
                        overflow_wrap: context.overflow_wrap,
                        word_highlight: None,
                        // Layout measuring only shapes text; annotations are
                        // paint-time and draw fully without a clock.
                        annotation_clock: None,
                        annotation_default: None,
                    };

                    let dummy_reg = FontRegistry::from_collection(font_collection.clone());

                    let para = create_paragraph(&params, &dummy_reg, if max_w.is_infinite() { 100_000.0 } else { max_w.max(1.0) });

                    let measured_w = match known_dims.width {
                        Some(w) => w,
                        None => if max_w.is_infinite() {
                            para.max_intrinsic_width().ceil()
                        } else {
                            para.longest_line().max(para.min_intrinsic_width()).ceil()
                        },
                    };

                    let measured_h = match known_dims.height {
                        Some(h) => h,
                        None => para.height().ceil(),
                    };

                    return tf::Size {
                        width: measured_w,
                        height: measured_h,
                    };
                }

                if let Some(run) = &context.inline_run {
                    let max_w = match known_dims.width {
                        Some(w) => w,
                        None => match available_space.width {
                            tf::AvailableSpace::Definite(w) => w,
                            tf::AvailableSpace::MinContent => 0.0,
                            tf::AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    };
                    let dummy_reg = FontRegistry::from_collection(font_collection.clone());
                    let para = create_inline_paragraph(
                        &run.items,
                        &dummy_reg,
                        max_w,
                        run.text_align,
                        run.direction,
                    );
                    let measured_w = match known_dims.width {
                        Some(w) => w,
                        None => {
                            if max_w.is_infinite() {
                                para.max_intrinsic_width().ceil()
                            } else {
                                para.longest_line()
                                    .max(para.min_intrinsic_width())
                                    .ceil()
                            }
                        }
                    };
                    let measured_h = match known_dims.height {
                        Some(h) => h,
                        None => para.height().ceil(),
                    };
                    return tf::Size {
                        width: measured_w,
                        height: measured_h,
                    };
                }

                if let Some(ref dynamic) = context.dynamic_node {
                    let dummy_reg = FontRegistry::from_collection(font_collection.clone());
                    let avail_w = match available_space.width {
                        tf::AvailableSpace::Definite(w) => Some(w),
                        tf::AvailableSpace::MinContent => None,
                        tf::AvailableSpace::MaxContent => None,
                    };
                    let avail_h = match available_space.height {
                        tf::AvailableSpace::Definite(w) => Some(w),
                        tf::AvailableSpace::MinContent => None,
                        tf::AvailableSpace::MaxContent => None,
                    };
                    let (w, h) = match dynamic {
                        DynamicMeasure::RichCode(n) => crate::auto_size::measure_rich_code(
                            n,
                            known_dims.width,
                            known_dims.height,
                            avail_w,
                            avail_h,
                        ),
                        DynamicMeasure::Counter(n) => crate::auto_size::measure_counter(
                            n,
                            known_dims.width,
                            known_dims.height,
                            &dummy_reg,
                        ),
                        DynamicMeasure::Progress(n) => crate::auto_size::measure_progress(
                            n,
                            known_dims.width,
                            known_dims.height,
                            avail_w,
                            avail_h,
                        ),
                        DynamicMeasure::Ticker(n) => crate::auto_size::measure_ticker(
                            n,
                            known_dims.width,
                            known_dims.height,
                            avail_w,
                        ),
                        DynamicMeasure::Waveform(_) => crate::auto_size::measure_waveform(
                            known_dims.width,
                            known_dims.height,
                            avail_w,
                        ),
                        DynamicMeasure::Captions(n) => crate::auto_size::measure_captions(
                            n,
                            known_dims.width,
                            known_dims.height,
                            avail_w,
                        ),
                        DynamicMeasure::Svg(n) => crate::auto_size::measure_svg(
                            n,
                            known_dims.width,
                            known_dims.height,
                            avail_w,
                            avail_h,
                        ),
                        DynamicMeasure::Shape(_) => crate::auto_size::measure_shape(
                            known_dims.width,
                            known_dims.height,
                        ),
                    };
                    return tf::Size { width: w, height: h };
                }

                if let Some((w, h)) = context.intrinsic_size {
                    let measured_w = match known_dims.width {
                        Some(w) => w,
                        None => match available_space.width {
                            tf::AvailableSpace::Definite(avail) => avail.min(w),
                            _ => w,
                        },
                    };
                    let measured_h = match known_dims.height {
                        Some(h) => h,
                        None => match available_space.height {
                            tf::AvailableSpace::Definite(avail) => avail.min(h),
                            _ => h,
                        },
                    };
                    return tf::Size {
                        width: measured_w,
                        height: measured_h,
                    };
                }

                // CSS table layout: the box is whatever the table algorithm
                // computes for the width the parent offers.
                if let Some(ref table) = context.table_node {
                    let dummy_reg = FontRegistry::from_collection(font_collection.clone());
                    let style = table.node.style.clone();
                    let width_hint = match known_dims.width {
                        Some(w) => w,
                        None => match available_space.width {
                            tf::AvailableSpace::Definite(w) => w,
                            tf::AvailableSpace::MinContent => 0.0,
                            tf::AvailableSpace::MaxContent => f32::INFINITY,
                        },
                    };
                    let (mut w, h) = crate::table_node::measure_table(table, style.as_ref(), width_hint, &dummy_reg);
                    if let Some(known) = known_dims.width {
                        w = known;
                    }
                    if !w.is_finite() || w <= 0.0 {
                        w = 0.0;
                    }
                    return tf::Size {
                        width: w,
                        height: known_dims.height.unwrap_or(h),
                    };
                }
            }

            tf::Size::ZERO
        },
    );

    let mut root_children = Vec::new();

    let root_ctx = ParentLayoutContext {
        is_flex_column: true,
        has_definite_height: true,
    };

    // `position: fixed` descendants bypass their tree parent and attach to
    // the viewport root below, so their insets/`%` sizes resolve against the
    // canvas instead of an offset parent (`display: contents` wrappers
    // splice their children into the returned lists).
    let mut fixed_nodes: Vec<tf::NodeId> = Vec::new();
    let mut inline_records: Vec<InlineContainerRecord> = Vec::new();
    for node in scene_nodes {
        let child_tfs = build_taffy_node(
            &mut tree,
            node,
            &mut node_id_to_key,
            animated_at,
            Some(root_ctx),
            &mut fixed_nodes,
            &font_collection_post,
            &mut inline_records,
        );
        root_children.extend(child_tfs);
    }
    root_children.extend(fixed_nodes);

    let root_style = tf::Style {
        size: tf::Size {
            width: tf::Dimension::length(width),
            height: tf::Dimension::length(height),
        },
        display: tf::Display::Flex,
        flex_direction: tf::FlexDirection::Column,
        justify_content: tf::JustifyContent::CENTER,
        align_items: tf::AlignItems::CENTER,
        ..Default::default()
    };

    let root_node = tree.new_with_children(root_style, None, &root_children);

    tree.compute_layout(
        root_node,
        tf::Size {
            width: tf::AvailableSpace::Definite(width),
            height: tf::AvailableSpace::Definite(height),
        },
    );

    let mut node_bounds = HashMap::new();
    let mut abs_node_bounds = HashMap::new();
    flatten_taffy_bounds(
        &tree,
        root_node,
        Vec2::new(0.0, 0.0),
        &node_id_to_key,
        &mut node_bounds,
        &mut abs_node_bounds,
    );

    // Phase 9B post-pass: Taffy has finalized every IFC container box, so
    // re-shape each run at its final content width and store the resolved
    // `inline-block` placeholder rects (mirrored into the generic bounds
    // maps). Only plain-data runs are kept on `ComputedSceneLayout` — the
    // shaped paragraph used here is dropped when this loop ends.
    let mut inline_runs: HashMap<String, Vec<InlineRunItem>> = HashMap::new();
    let mut inline_block_bounds: HashMap<String, Rect> = HashMap::new();
    for record in &inline_records {
        let Some(container_abs) = abs_node_bounds.get(&record.container_key).copied() else {
            continue;
        };
        let padding = crate::painter::resolve_padding_px(
            Some(&record.style),
            container_abs.width() as f32,
            container_abs.height() as f32,
        );
        let borders = crate::borders::resolve_borders(Some(&record.style));
        let border_w = |side: crate::borders::BorderSide| {
            if side.is_visible() {
                side.width.max(0.0)
            } else {
                0.0
            }
        };
        let left = border_w(borders.left) + padding[3];
        let top = border_w(borders.top) + padding[0];
        let right = border_w(borders.right) + padding[1];
        let content_w = ((container_abs.width() as f32) - left - right).max(1.0);

        let dummy_reg = FontRegistry::from_collection(font_collection_post.clone());
        let paragraph = create_inline_paragraph(
            &record.items,
            &dummy_reg,
            content_w,
            text_align_of(&record.style),
            record.style.direction,
        );
        inline_runs.insert(record.container_key.clone(), record.items.clone());
        for (child_key, rect) in inline_block_placeholder_rects(&paragraph, &record.items) {
            let rel = Rect::new(
                f64::from(left) + f64::from(rect.left()),
                f64::from(top) + f64::from(rect.top()),
                f64::from(left) + f64::from(rect.right()),
                f64::from(top) + f64::from(rect.bottom()),
            );
            let abs_rect = Rect::new(
                container_abs.x0 + rel.x0,
                container_abs.y0 + rel.y0,
                container_abs.x0 + rel.x1,
                container_abs.y0 + rel.y1,
            );
            node_bounds.insert(child_key.clone(), rel);
            abs_node_bounds.insert(child_key.clone(), abs_rect);
            inline_block_bounds.insert(child_key, abs_rect);
        }
    }

    ComputedSceneLayout {
        root_bounds: Rect::from_origin_size(Point::new(0.0, 0.0), Size::new(width as f64, height as f64)),
        node_bounds,
        abs_node_bounds,
        inline_runs,
        inline_block_bounds,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AreaLineBounds {
    pub col_start: i16,
    pub col_end: i16,
    pub row_start: i16,
    pub row_end: i16,
}

pub fn parse_template_areas(areas_val: &j2v_types::style::GridTemplateAreasValue) -> HashMap<String, AreaLineBounds> {
    let rows = areas_val.to_rows();
    let mut area_spans: HashMap<String, (i16, i16, i16, i16)> = HashMap::new();

    for (r_idx, row_str) in rows.iter().enumerate() {
        let r = (r_idx + 1) as i16;
        let tokens: Vec<&str> = row_str.split_whitespace().collect();
        for (c_idx, &token) in tokens.iter().enumerate() {
            let c = (c_idx + 1) as i16;
            if token == "." {
                continue;
            }
            let entry = area_spans.entry(token.to_string()).or_insert((r, r, c, c));
            entry.0 = entry.0.min(r);
            entry.1 = entry.1.max(r);
            entry.2 = entry.2.min(c);
            entry.3 = entry.3.max(c);
        }
    }

    let mut map = HashMap::new();
    for (name, (min_r, max_r, min_c, max_c)) in area_spans {
        map.insert(name, AreaLineBounds {
            row_start: min_r,
            row_end: max_r + 1,
            col_start: min_c,
            col_end: max_c + 1,
        });
    }
    map
}

fn effective_child_order(
    resolved: &ResolvedNode,
    animated_at: Option<(f64, u32)>,
) -> i32 {
    let base = resolved.node.style.as_ref().and_then(|s| s.order).unwrap_or(0);
    if let Some((scene_local_time, fps)) = animated_at {
        if !resolved.node.animations.is_empty() {
            let node_local_time = scene_local_time - resolved.resolved_start;
            let mut style = resolved.node.style.clone().unwrap_or_default();
            let mut attrs = resolved.node.attrs.clone();
            j2v_animation::interpolate::evaluate_property_animations(
                &mut style,
                &mut attrs,
                &resolved.node.animations,
                node_local_time,
                fps,
            );
            return style.order.unwrap_or(base);
        }
    }
    base
}

/// Builds one scene node, returning the Taffy ids to splice into its
/// parent's child list: normally a single id, empty for `position: fixed`
/// subtrees (collected in `fixed_nodes`, attached to the viewport root by
/// the caller), and the flattened grandchildren for `display: contents`
/// wrappers (which create no box of their own).
fn build_taffy_node<F>(
    tree: &mut CalcTaffyTree<LayoutMeasureContext, F>,
    resolved: &ResolvedNode,
    id_map: &mut HashMap<tf::NodeId, String>,
    animated_at: Option<(f64, u32)>,
    parent_ctx: Option<ParentLayoutContext>,
    fixed_nodes: &mut Vec<tf::NodeId>,
    font_collection: &skia_safe::textlayout::FontCollection,
    inline_records: &mut Vec<InlineContainerRecord>,
) -> Vec<tf::NodeId>
where
    F: FnMut(
        tf::Size<Option<f32>>,
        tf::Size<tf::AvailableSpace>,
        tf::NodeId,
        Option<&mut LayoutMeasureContext>,
        &tf::Style,
    ) -> tf::Size<f32>,
{
    build_taffy_node_inner(
        tree,
        resolved,
        id_map,
        animated_at,
        None,
        parent_ctx,
        false,
        None,
        fixed_nodes,
        font_collection,
        inline_records,
    )
}

fn build_taffy_node_inner<F>(
    tree: &mut CalcTaffyTree<LayoutMeasureContext, F>,
    resolved: &ResolvedNode,
    id_map: &mut HashMap<tf::NodeId, String>,
    animated_at: Option<(f64, u32)>,
    area_override: Option<AreaLineBounds>,
    parent_ctx: Option<ParentLayoutContext>,
    force_absolute: bool,
    legend_straddle_offset: Option<f32>,
    fixed_nodes: &mut Vec<tf::NodeId>,
    font_collection: &skia_safe::textlayout::FontCollection,
    inline_records: &mut Vec<InlineContainerRecord>,
) -> Vec<tf::NodeId> {
    let node = &resolved.node;
    let mut style = node.style.clone().unwrap_or_default();
    let mut content = node.content.clone();
    if content.is_none()
        && (matches!(
            node.tag.to_ascii_lowercase().as_str(),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span" | "label"
        ) || INLINE_TAGS
            .iter()
            .any(|t| t.eq_ignore_ascii_case(&node.tag)))
    {
        // `attrs.text` authoring fallback: measure it so it participates in
        // layout instead of collapsing to a zero-height box.
        content = node
            .attrs
            .get("text")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .or_else(|| {
                // HTML Phase 4: `<output>` measures `attrs.value` as its text.
                if node.tag.eq_ignore_ascii_case("output") {
                    crate::form_controls::attr_string_value(&node.attrs, "value")
                } else {
                    None
                }
            });
    }
    let mut animated_attrs: Option<HashMap<String, serde_json::Value>> = None;

    // Apply property animations before converting to a Taffy style so that
    // width/height/top/left/font-size/... changes participate in layout.
    if let Some((scene_local_time, fps)) = animated_at {
        if !node.animations.is_empty() {
            // Paint-time animations use the node's own clock (time since the
            // node became active), not the scene clock. Evaluate layout with
            // the same clock so bounds and painted styles stay in sync.
            let node_local_time = scene_local_time - resolved.resolved_start;
            let mut attrs = node.attrs.clone();
            if let Some(animated_content) =
                j2v_animation::interpolate::evaluate_property_animations(
                    &mut style,
                    &mut attrs,
                    &node.animations,
                    node_local_time,
                    fps,
                )
            {
                content = Some(animated_content);
            }
            animated_attrs = Some(attrs);
        }
        // Pre-baked frame scripts (`={{ ... }}` / `onFrame`): O(1) lookup by
        // node progress — zero scripting in the layout path. Content rewrites
        // feed intrinsic text measurement; layout-affecting style patches
        // flow into `convert_style` below.
        if let Some(baked) = node.baked_frames.as_ref() {
            let lifespan = (resolved.resolved_end - resolved.resolved_start).max(0.001);
            let progress =
                ((scene_local_time - resolved.resolved_start) / lifespan).clamp(0.0, 1.0);
            if let Some(ov) = baked.for_progress(progress) {
                let mut attrs = animated_attrs.take().unwrap_or_else(|| node.attrs.clone());
                j2v_types::apply_frame_override(&mut style, &mut attrs, &mut content, ov);
                animated_attrs = Some(attrs);
            }
        }
    }

    // HTML Phase 3: closed `<details>` without a `<summary>` child
    // synthesizes a default "Details" label (measured as own text below).
    let effective_attrs: &HashMap<String, serde_json::Value> =
        animated_attrs.as_ref().unwrap_or(&node.attrs);
    let tag_is = |t: &str| node.tag.eq_ignore_ascii_case(t);
    if tag_is("details")
        && content.is_none()
        && !crate::form_controls::is_open(effective_attrs)
        && !resolved
            .children
            .iter()
            .any(|c| c.tag.eq_ignore_ascii_case("summary"))
    {
        content = Some("\u{25B8} Details".to_string());
    }

    let mut tf_style = convert_style_with_calc(&style, parent_ctx, tree.calc_arena_mut());

    // HTML Phase 1: `<hr>` UA layout defaults (100% × 1px, 8px block
    // margins) when the author left the box unstyled.
    if node.tag.eq_ignore_ascii_case("hr") {
        j2v_layout::apply_hr_ua_defaults(&mut tf_style, &style);
    }

    // HTML Phase 3: closed `<dialog>` behaves like `display: none`.
    if tag_is("dialog") && !crate::form_controls::is_open(effective_attrs) {
        tf_style.display = tf::Display::None;
    }

    // HTML Phase 4: `<input type="hidden">` behaves like `display: none`.
    if tag_is("input") && crate::form_controls::input_type(effective_attrs) == "hidden" {
        tf_style.display = tf::Display::None;
    }

    // HTML Phase 3: first `<legend>` child straddles the fieldset's top
    // border edge via a negative top margin (offset = padding-top +
    // border-top, plus half the legend's line height).
    if tag_is("legend") {
        if let Some(offset) = legend_straddle_offset {
            let font_size = points_font_size(Some(&style)).unwrap_or(16.0);
            tf_style.margin.top =
                tf::LengthPercentageAuto::length(-(offset + font_size * 0.6));
        }
    }

    // 9A: judged on the evaluated (post-animation) style. `contents`
    // splices children into the parent below; `fixed` subtrees are hoisted
    // onto the viewport root by the caller.
    let is_contents = style.display == Some(j2v_types::style::Display::Contents);
    let is_fixed = style.position == Some(j2v_types::style::Position::Fixed);
    if is_fixed {
        tf_style.position = tf::Position::Absolute;
    }

    if let Some(bounds) = area_override {
        tf_style.grid_column = tf::Line {
            start: tf::line(bounds.col_start),
            end: tf::line(bounds.col_end),
        };
        tf_style.grid_row = tf::Line {
            start: tf::line(bounds.row_start),
            end: tf::line(bounds.row_end),
        };
    }

    if force_absolute {
        // `<compare>` children overlay each other full-bleed (the painter
        // clips each layer to its side of the divider), so they must not
        // participate in the parent's in-flow layout: two 1040px children
        // would otherwise sum to a 2080px intrinsic width inside a flex row.
        // Pinned to all four edges, they fill the compare box exactly.
        tf_style.position = tf::Position::Absolute;
        tf_style.inset = tf::Rect {
            left: tf::LengthPercentageAuto::length(0.0),
            right: tf::LengthPercentageAuto::length(0.0),
            top: tf::LengthPercentageAuto::length(0.0),
            bottom: tf::LengthPercentageAuto::length(0.0),
        };
    }

    if node.tag.eq_ignore_ascii_case("camera")
        || node.tag.eq_ignore_ascii_case("particles")
        || node.tag.eq_ignore_ascii_case("callout")
        || node.tag.eq_ignore_ascii_case("cursor")
        || node.tag.eq_ignore_ascii_case("compare")
        || node.tag.eq_ignore_ascii_case("shader")
    {
        if tf_style.size.width.is_auto() {
            tf_style.size.width = tf::Dimension::percent(1.0);
        }
        if tf_style.size.height.is_auto() {
            tf_style.size.height = tf::Dimension::percent(1.0);
        }
    }

    let tag_lower = node.tag.to_lowercase();

    // Measurement helpers for special nodes receive the whole node. Feed them
    // the animated snapshot when there is one, so an animated table/math node
    // does not fall back to its static intrinsic size. Pre-baked frame
    // scripts count as animation here (content/attrs already carry the baked
    // override from above).
    let has_baked = node
        .baked_frames
        .as_ref()
        .map(|b| !b.is_empty())
        .unwrap_or(false);
    let animated_node = if animated_at.is_some()
        && (!node.animations.is_empty() || has_baked)
        && matches!(
            tag_lower.as_str(),
            "table" | "math" | "typst" | "3d" | "terminal" | "rich-code" | "counter"
                | "progress" | "ticker" | "waveform" | "captions" | "svg" | "shape" | "icon"
                | "shader"
        )
    {
        let mut snapshot = resolved.clone();
        snapshot.node.style = Some(style.clone());
        snapshot.node.content = content.clone();
        if let Some(ref a) = animated_attrs {
            snapshot.node.attrs = a.clone();
        }
        Some(snapshot)
    } else {
        None
    };
    let measured_node = animated_node.as_ref().unwrap_or(resolved);

    // HTML table internals are positioned by the table algorithm in
    // `table_node`, never by taffy (which would flatten them into flex items).
    if node.tag.eq_ignore_ascii_case("table") {
        // Leaf: the measure callback above runs the CSS table algorithm.
        let tf_node = tree.new_leaf_with_context(
            tf_style,
            Some(LayoutMeasureContext::leaf(None, Some(Box::new(measured_node.clone())))),
        );
        id_map.insert(tf_node, get_node_key(resolved));
        if is_fixed {
            fixed_nodes.push(tf_node);
            return Vec::new();
        }
        return vec![tf_node];
    }
    if crate::table_node::is_table_internal_tag(&tag_lower) {
        tf_style.display = tf::Display::None;
    }

    // HTML Phase 4: `<option>`/`<optgroup>` are data carriers consumed by
    // `<select>`; standalone they get no visible box.
    if matches!(tag_lower.as_str(), "option" | "optgroup") {
        tf_style.display = tf::Display::None;
    }

    let is_text_tag = matches!(
        tag_lower.as_str(),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span" | "label"
    ) || INLINE_TAGS.iter().any(|t| t.eq_ignore_ascii_case(&tag_lower))
        || (content.is_some()
        && !matches!(
            tag_lower.as_str(),
            "chart" | "rich-code" | "lottie" | "skottie" | "kpi" | "qrcode"
                | "video" | "img" | "image" | "svg" | "shape" | "camera" | "narrator"
                | "progress" | "counter" | "ticker" | "math" | "typst"
                | "3d" | "particles" | "terminal" | "icon"
                | "callout" | "cursor" | "compare" | "waveform" | "captions"
                | "diagram" | "flow" | "meter"
                | "input" | "textarea" | "select" | "option" | "optgroup"
        ));

    // HTML Phase 2: a standalone `<br>` (not inside an IFC paragraph, where
    // it lowers to "\n") occupies exactly one empty line.
    // shortcut: raw line-height values > 3 are read as px (the
    // `resolve_line_height` convention); upgrade to the computed px basis.
    let br_standalone_height = if tag_lower == "br" && content.is_none() {
        let font_size = points_font_size(Some(&style))
            .unwrap_or_else(|| j2v_types::style::default_font_size_for_tag("br"));
        let height = match style.line_height_val() {
            Some(v) if v > 0.0 && v <= 3.0 => v * font_size,
            Some(v) if v > 3.0 => v,
            _ => 1.2 * font_size,
        };
        Some(height.max(0.0))
    } else {
        None
    };

    let mut context = if let Some(height) = br_standalone_height {
        Some(LayoutMeasureContext::leaf(Some((0.0, height)), None))
    } else if is_text_tag {
        let default_size = j2v_types::style::default_font_size_for_tag(&tag_lower);

        let font_size = style
            .font_size.clone()
            .map(|s| match s {
                j2v_types::values::LengthPercentage::Points(p) => p,
                _ => default_size,
            })
            .unwrap_or(default_size);

        let default_weight = j2v_types::style::default_font_weight_for_tag(&tag_lower);


        let font_weight = style.font_weight.map(|w| w.to_u16()).unwrap_or(default_weight);
        let font_family = style.font_family.clone().unwrap_or_else(|| "Google Sans".to_string());

        let text_align = match style.text_align {
            Some(j2v_types::style::TextAlign::Center) => skia_safe::textlayout::TextAlign::Center,
            Some(j2v_types::style::TextAlign::Right) => skia_safe::textlayout::TextAlign::Right,
            Some(j2v_types::style::TextAlign::Justify) => skia_safe::textlayout::TextAlign::Justify,
            _ => skia_safe::textlayout::TextAlign::Left,
        };

        Some(LayoutMeasureContext {
            text: content.clone(),
            font_family,
            font_size,
            font_weight,
            font_style: style.font_style,
            text_align,
            line_height: style.line_height_val(),
            letter_spacing: style.letter_spacing_px(),
            word_spacing: style.word_spacing_px(),
            direction: style.direction,
            text_decoration: style.text_decoration,
            font_variant_numeric: style.font_variant_numeric,
            font_stretch: style
                .font_stretch
                .as_ref()
                .and_then(|f| f.percent_value()),
            font_kerning: style.font_kerning,
            font_variant_caps: style.font_variant_caps,
            font_variant_ligatures: style.font_variant_ligatures,
            font_variation_settings: style.font_variation_settings.clone(),
            text_indent: style.text_indent.clone(),
            text_align_last: style.text_align_last,
            tab_size: style.tab_size.clone(),
            text_decoration_line: style.text_decoration_line,
            text_underline_offset: style.text_underline_offset_px(font_size),
            text_underline_position: style.text_underline_position,
            text_decoration_skip_ink: style.text_decoration_skip_ink,
            font_feature_settings: style.font_feature_settings.clone(),
            text_transform: style.text_transform,
            white_space: style.white_space,
            text_wrap: style.text_wrap,
            text_overflow: style.text_overflow,
            line_clamp: style.line_clamp.or(style.max_lines),
            baseline_shift: style.baseline_shift_px(),
            word_break: style.word_break,
            overflow_wrap: style.overflow_wrap,
            intrinsic_size: None,
            table_node: None,
            dynamic_node: None,
            inline_run: None,
        })
    } else if tag_lower == "math" || tag_lower == "typst" {
        let (w, h) = crate::math_node::measure_math_node(measured_node);
        Some(LayoutMeasureContext::leaf(Some((w, h)), None))
    } else if tag_lower == "3d" {
        let (w, h) = crate::three_d_node::measure_three_d_node(measured_node);
        Some(LayoutMeasureContext::leaf(Some((w, h)), None))
    } else if tag_lower == "terminal" {
        let (w, h) = crate::terminal_node::measure_terminal_node(measured_node);
        Some(LayoutMeasureContext::leaf(Some((w, h)), None))
    } else if tag_lower == "shader" {
        let (w, h) = crate::shader_node::measure_shader_node(measured_node);
        Some(LayoutMeasureContext::leaf(Some((w, h)), None))
    } else if tag_lower == "rich-code" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::RichCode(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "counter" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Counter(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "meter" {
        // HTML Phase 3: default intrinsic 120x16 gauge size.
        Some(LayoutMeasureContext::leaf(Some((120.0, 16.0)), None))
    } else if tag_lower == "input" {
        // HTML Phase 4: intrinsic size dispatches on `attrs.type`.
        Some(LayoutMeasureContext::leaf(
            Some(crate::form_controls::input_intrinsic_size(effective_attrs)),
            None,
        ))
    } else if tag_lower == "textarea" {
        // HTML Phase 4: `rows`/`cols` adjust the default 220x80 size; an
        // author `width`/`height` in style wins through the Taffy style.
        let (w, h) = crate::form_controls::textarea_intrinsic_size(effective_attrs);
        Some(LayoutMeasureContext::leaf(Some((w, h)), None))
    } else if tag_lower == "select" {
        // HTML Phase 4: default dropdown intrinsic size.
        Some(LayoutMeasureContext::leaf(Some((180.0, 32.0)), None))
    } else if matches!(tag_lower.as_str(), "option" | "optgroup") {
        // HTML Phase 4: data carriers only — zero-size standalone.
        Some(LayoutMeasureContext::leaf(Some((0.0, 0.0)), None))
    } else if tag_lower == "progress" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Progress(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "ticker" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Ticker(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "waveform" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Waveform(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "captions" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Captions(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "svg" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Svg(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "shape" {
        Some(LayoutMeasureContext::dynamic(DynamicMeasure::Shape(
            Box::new(measured_node.clone()),
        )))
    } else if tag_lower == "icon" {
        let (w, h) = crate::auto_size::icon_natural_size(measured_node);
        Some(LayoutMeasureContext::leaf(Some((w, h)), None))
    } else {
        let intrinsic_size = crate::table_node::intrinsic_size_for_tag(&tag_lower);

        intrinsic_size.map(|sz| LayoutMeasureContext::leaf(Some(sz), None))
    };

    // Phase 9B: a pure-inline container becomes ONE Taffy leaf measured by
    // a shared `SkParagraph` (see the measure callback + post-pass). Its
    // children get no Taffy boxes: text spans paint inside the paragraph
    // and `inline-block` children at their placeholder rects.
    let own_content_empty = content.as_ref().map_or(true, |c| c.is_empty());
    let mut ifc_items: Option<Vec<InlineRunItem>> = None;
    if !is_contents
        && own_content_empty
        && is_inline_formatting_container(resolved, Some(&style))
    {
        let available_width = style
            .width
            .as_ref()
            .map(|v| length_auto_px(v, 0.0))
            .filter(|w| *w > 0.0)
            .unwrap_or(f32::INFINITY);
        let dummy_reg = FontRegistry::from_collection(font_collection.clone());
        let items = build_inline_run_items(resolved, &style, &dummy_reg, available_width);
        if !items.is_empty() {
            ifc_items = Some(items);
        }
    }
    if let Some(items) = &ifc_items {
        inline_records.push(InlineContainerRecord {
            container_key: get_node_key(resolved),
            style: style.clone(),
            items: items.clone(),
        });
        context = Some(LayoutMeasureContext::inline_run(
            items.clone(),
            text_align_of(&style),
            style.direction,
        ));
    }

    let mut child_ids: Option<Vec<tf::NodeId>> = None;
    if ifc_items.is_none() && !resolved.children.is_empty() {
        let area_map = style.grid_template_areas.as_ref().map(parse_template_areas);
        if let Some(ref map) = area_map {
            if tf_style.grid_template_columns.is_empty() {
                let max_col = map.values().map(|b| b.col_end - 1).max().unwrap_or(1);
                tf_style.grid_template_columns =
                    (0..max_col as usize).map(|_| tf::GridTemplateComponent::Single(tf::fr(1.0f32))).collect();
            }
            if tf_style.grid_template_rows.is_empty() {
                let max_row = map.values().map(|b| b.row_end - 1).max().unwrap_or(1);
                tf_style.grid_template_rows =
                    (0..max_row as usize).map(|_| tf::GridTemplateComponent::Single(tf::fr(1.0f32))).collect();
            }
        }

        let mut ordered_children: Vec<&ResolvedNode> = resolved.children.iter().collect();
        let has_custom_order = ordered_children.iter().any(|c| {
            c.node.style.as_ref().and_then(|s| s.order).is_some() || !c.node.animations.is_empty()
        });
        if has_custom_order {
            ordered_children.sort_by_key(|c| effective_child_order(c, animated_at));
        }

        // HTML Phase 3: closed `<details>` lays out only its `<summary>`
        // child (hidden children get no Taffy box, hence no bounds).
        if tag_lower == "details" && !crate::form_controls::is_open(effective_attrs) {
            ordered_children.retain(|c| c.tag.eq_ignore_ascii_case("summary"));
        }

        // HTML Phase 4: `<option>`/`<optgroup>` children of `<select>` are
        // data carriers consumed by the painter — no Taffy boxes for them.
        if tag_lower == "select" {
            ordered_children.clear();
        }

        let is_flex = matches!(
            style.display,
            Some(j2v_types::style::Display::Flex) | Some(j2v_types::style::Display::Block) | None
        );
        let is_col = match style.flex_direction {
            Some(j2v_types::style::FlexDirection::Column) | Some(j2v_types::style::FlexDirection::ColumnReverse) => true,
            None => !matches!(style.display, Some(j2v_types::style::Display::Flex)),
            _ => false,
        };
        let is_flex_column = is_flex && is_col;

        let has_definite_height = match style.height {
            Some(j2v_types::values::LengthPercentageAuto::Points(p)) if p >= 0.0 => true,
            Some(j2v_types::values::LengthPercentageAuto::Percent(_)) => {
                parent_ctx.map(|ctx| ctx.has_definite_height).unwrap_or(false)
            }
            _ => false,
        };

        let child_parent_ctx = Some(ParentLayoutContext {
            is_flex_column,
            has_definite_height,
        });

        let mut ids = Vec::with_capacity(ordered_children.len());
        // `<compare>` paints its two children as overlapping full-bleed
        // layers, so they are taken out of flow here to match: their
        // intrinsic sizes must not add up inside the compare box.
        let children_overlay = tag_lower == "compare";
        // HTML Phase 3: fieldset -> first-child legend straddle offset
        // (padding-top + top border width; UA fallbacks 10px / 1px).
        let legend_offset = if tag_lower == "fieldset" {
            let pad_top = style
                .padding_top
                .as_ref()
                .map(|lp| lp.to_px())
                .or_else(|| style.padding.as_ref().map(|p| p.top.to_px()))
                .unwrap_or(10.0);
            let border_top = crate::borders::resolve_borders(Some(&style)).top.width;
            Some(pad_top + if border_top > 0.0 { border_top } else { 1.0 })
        } else {
            None
        };
        for c in ordered_children {
            let child_area = c.node.style.as_ref().and_then(|s| s.grid_area.as_deref())
                .or_else(|| c.node.style.as_ref().and_then(|s| s.grid_column.as_deref()));
            let child_override = child_area.and_then(|name| area_map.as_ref().and_then(|m| m.get(name).copied()));
            let is_first_child = resolved
                .children
                .first()
                .is_some_and(|first| std::ptr::eq(first, c));
            let child_straddle = if is_first_child
                && c.tag.eq_ignore_ascii_case("legend")
            {
                legend_offset
            } else {
                None
            };
            ids.extend(build_taffy_node_inner(
                tree,
                c,
                id_map,
                animated_at,
                child_override,
                child_parent_ctx,
                children_overlay,
                child_straddle,
                fixed_nodes,
                font_collection,
                inline_records,
            ));
        }
        // Empty after filtering (e.g. synthesized <details> label): fall
        // back to the leaf measure context instead of a childless box.
        child_ids = if ids.is_empty() { None } else { Some(ids) };
    }

    if is_contents {
        // No box of our own: the parent adopts these ids directly.
        // shortcut: own text content on a contents wrapper is dropped (it
        // generates no box); put text in a child node. Upgrade if needed.
        return child_ids.unwrap_or_default();
    }

    let tf_node = if let Some(ids) = child_ids {
        tree.new_with_children(tf_style, None, &ids)
    } else if let Some(ctx) = context {
        tree.new_leaf_with_context(tf_style, Some(ctx))
    } else {
        tree.new_leaf(tf_style)
    };

    let key = get_node_key(resolved);
    id_map.insert(tf_node, key);

    if is_fixed {
        fixed_nodes.push(tf_node);
        return Vec::new();
    }
    vec![tf_node]
}

fn flatten_taffy_bounds<F>(
    tree: &CalcTaffyTree<LayoutMeasureContext, F>,
    node_id: tf::NodeId,
    parent_offset: Vec2,
    id_map: &HashMap<tf::NodeId, String>,
    rel_bounds: &mut HashMap<String, Rect>,
    abs_bounds: &mut HashMap<String, Rect>,
) {
    if let Some(tf_style) = tree.style(node_id) {
        if tf_style.display == tf::Display::None {
            return;
        }
    }

    if let Some(layout) = tree.layout(node_id) {
        let local_rect = Rect::from_origin_size(
            Point::new(layout.location.x as f64, layout.location.y as f64),
            Size::new(layout.size.width as f64, layout.size.height as f64),
        );

        let abs_origin = parent_offset + Vec2::new(layout.location.x as f64, layout.location.y as f64);
        let abs_rect = Rect::from_origin_size(
            Point::new(abs_origin.x, abs_origin.y),
            Size::new(layout.size.width as f64, layout.size.height as f64),
        );

        if let Some(key) = id_map.get(&node_id) {
            rel_bounds.insert(key.clone(), local_rect);
            abs_bounds.insert(key.clone(), abs_rect);
        }

        for &child in tree.children(node_id) {
            flatten_taffy_bounds(tree, child, abs_origin, id_map, rel_bounds, abs_bounds);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::style::Style;
    use j2v_types::values::{LengthPercentageAuto, MixedLengthCalc};

    fn div_resolved(id: &str, style: Style, children: Vec<ResolvedNode>) -> ResolvedNode {
        ResolvedNode {
            id: Some(id.to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "div".to_string(),
                id: Some(id.to_string()),
                style: Some(style),
                ..Default::default()
            },
            children,
            resolved_attr_times: Default::default(),
        }
    }

    #[test]
    fn test_calc_width_inside_1000px_container_is_952() {
        // Full chain: raw CSS `calc(100% - 48px)` -> computed `Calc` ->
        // converter `CalcHandle` -> calc-aware layout at basis 1000.
        let font_reg = FontRegistry::new();
        let mut style = Style::default();
        style.raw_css_decls.insert("width".to_string(), "calc(100% - 48px)".to_string());
        style.height = Some(LengthPercentageAuto::Points(50.0));
        let mut node = j2v_types::Node {
            tag: "div".to_string(),
            id: Some("child".to_string()),
            style: Some(style),
            ..Default::default()
        };
        let ctx = j2v_types::computed::StyleContext::new(1000.0, 600.0, 16.0);
        j2v_types::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
        let child = ResolvedNode {
            id: Some("child".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let layout = compute_scene_layout(&[&child], 1000.0, 600.0, &font_reg);
        let bounds = layout.abs_node_bounds.get("child").expect("child laid out");
        assert_eq!(bounds.width(), 952.0);
    }

    #[test]
    fn test_logical_inline_size_var_mixed_calc_resolves_through_calc_arena() {
        // `inline-size: calc(100% - var(--gutter))` -> physical `width` Calc
        // -> Taffy CalcHandle via CalcArena -> 952px at basis 1000.
        let font_reg = FontRegistry::new();
        let style = j2v_types::parse_inline_style_str(
            "--gutter: 48px; inline-size: calc(100% - var(--gutter)); height: 50px",
        )
        .expect("inline style parses");
        let mut node = j2v_types::Node {
            tag: "div".to_string(),
            id: Some("child".to_string()),
            style: Some(style),
            ..Default::default()
        };
        let ctx = j2v_types::computed::StyleContext::new(1000.0, 600.0, 16.0);
        j2v_types::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
        let child = ResolvedNode {
            id: Some("child".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let layout = compute_scene_layout(&[&child], 1000.0, 600.0, &font_reg);
        let bounds = layout.abs_node_bounds.get("child").expect("child laid out");
        assert_eq!(bounds.width(), 952.0);
    }

    #[test]
    fn test_calc_clamp_widths_at_three_container_sizes() {
        let font_reg = FontRegistry::new();
        for (basis, expected) in [(300.0f32, 200.0f32), (600.0, 280.0), (1000.0, 400.0)] {
            let mut style = Style::default();
            style.width = Some(LengthPercentageAuto::Calc(MixedLengthCalc::clamped(
                0.5,
                -20.0,
                Some(200.0),
                Some(400.0),
            )));
            style.height = Some(LengthPercentageAuto::Points(50.0));
            let child = div_resolved("child", style, Vec::new());
            let layout = compute_scene_layout(&[&child], basis, 600.0, &font_reg);
            let bounds = layout.abs_node_bounds.get("child").expect("child laid out");
            assert_eq!(bounds.width(), expected as f64, "basis {basis}");
        }
    }

    #[test]
    fn test_nested_general_calc_widths_at_container_sizes() {
        // Full chain: raw nested `min()` -> computed general `CalcExpr` ->
        // converter `CalcHandle` -> calc-aware layout at each basis.
        let font_reg = FontRegistry::new();
        for (basis, expected) in [(1000.0f32, 510.0f32), (100.0, 60.0), (2000.0, 1010.0)] {
            let mut style = Style::default();
            style.raw_css_decls.insert(
                "width".to_string(),
                "min(50% + 10px, calc(100% - 40px))".to_string(),
            );
            style.height = Some(LengthPercentageAuto::Points(50.0));
            let mut node = j2v_types::Node {
                tag: "div".to_string(),
                id: Some("child".to_string()),
                style: Some(style),
                ..Default::default()
            };
            let ctx = j2v_types::computed::StyleContext::new(basis, 600.0, 16.0);
            j2v_types::computed::compute_node_styles(std::slice::from_mut(&mut node), &ctx);
            let computed_style = node.style.take().expect("style survives compute");
            let child = div_resolved("child", computed_style, Vec::new());
            let layout = compute_scene_layout(&[&child], basis, 600.0, &font_reg);
            let bounds = layout.abs_node_bounds.get("child").expect("child laid out");
            assert_eq!(bounds.width(), expected as f64, "basis {basis}");
        }
    }

    #[test]
    fn test_calc_absolute_left_in_800px_box_is_300() {
        let font_reg = FontRegistry::new();
        let mut child_style = Style::default();
        child_style.position = Some(j2v_types::style::Position::Absolute);
        child_style.left = Some(LengthPercentageAuto::Calc(MixedLengthCalc::new(0.5, -100.0)));
        child_style.top = Some(LengthPercentageAuto::Points(0.0));
        child_style.width = Some(LengthPercentageAuto::Points(100.0));
        child_style.height = Some(LengthPercentageAuto::Points(50.0));
        let child = div_resolved("child", child_style, Vec::new());

        let mut parent_style = Style::default();
        parent_style.position = Some(j2v_types::style::Position::Relative);
        parent_style.width = Some(LengthPercentageAuto::Points(800.0));
        parent_style.height = Some(LengthPercentageAuto::Points(600.0));
        let parent = div_resolved("parent", parent_style, vec![child]);

        let layout = compute_scene_layout(&[&parent], 800.0, 600.0, &font_reg);
        let bounds = layout.abs_node_bounds.get("child").expect("child laid out");
        assert_eq!(bounds.x0, 300.0);
    }

    // --- Phase 9A: block layout, display: contents, position: fixed ---

    #[test]
    fn test_block_child_margin_auto_centers_in_800px_parent() {
        let font_reg = FontRegistry::new();
        let mut child_style = Style::default();
        child_style.display = Some(j2v_types::style::Display::Block);
        child_style.width = Some(LengthPercentageAuto::Points(200.0));
        child_style.height = Some(LengthPercentageAuto::Points(50.0));
        child_style.margin_left = Some(LengthPercentageAuto::Auto);
        child_style.margin_right = Some(LengthPercentageAuto::Auto);
        let child = div_resolved("child", child_style, Vec::new());

        let mut parent_style = Style::default();
        parent_style.display = Some(j2v_types::style::Display::Block);
        parent_style.width = Some(LengthPercentageAuto::Points(800.0));
        parent_style.height = Some(LengthPercentageAuto::Points(600.0));
        let parent = div_resolved("parent", parent_style, vec![child]);

        let layout = compute_scene_layout(&[&parent], 800.0, 600.0, &font_reg);
        let parent_b = layout.abs_node_bounds.get("parent").expect("parent laid out");
        let child_b = layout.abs_node_bounds.get("child").expect("child laid out");
        assert_eq!(child_b.x0 - parent_b.x0, 300.0);
        assert_eq!(child_b.width(), 200.0);
    }

    #[test]
    fn test_block_adjacent_margins_collapse_to_max() {
        let font_reg = FontRegistry::new();
        let mut a_style = Style::default();
        a_style.display = Some(j2v_types::style::Display::Block);
        a_style.width = Some(LengthPercentageAuto::Points(100.0));
        a_style.height = Some(LengthPercentageAuto::Points(50.0));
        a_style.margin_bottom = Some(LengthPercentageAuto::Points(20.0));
        let a = div_resolved("a", a_style, Vec::new());

        let mut b_style = Style::default();
        b_style.display = Some(j2v_types::style::Display::Block);
        b_style.width = Some(LengthPercentageAuto::Points(100.0));
        b_style.height = Some(LengthPercentageAuto::Points(50.0));
        b_style.margin_top = Some(LengthPercentageAuto::Points(30.0));
        let b = div_resolved("b", b_style, Vec::new());

        let mut parent_style = Style::default();
        parent_style.display = Some(j2v_types::style::Display::Block);
        parent_style.width = Some(LengthPercentageAuto::Points(400.0));
        parent_style.height = Some(LengthPercentageAuto::Points(400.0));
        let parent = div_resolved("parent", parent_style, vec![a, b]);

        let layout = compute_scene_layout(&[&parent], 800.0, 600.0, &font_reg);
        let a_b = layout.abs_node_bounds.get("a").expect("a laid out");
        let b_b = layout.abs_node_bounds.get("b").expect("b laid out");
        let gap = b_b.y0 - a_b.y1;
        assert!((gap - 30.0).abs() < 0.5, "collapsed gap {gap}, want 30 (not 50)");
    }

    #[test]
    fn test_display_contents_children_join_flex_row() {
        let font_reg = FontRegistry::new();
        let cell = |id: &str| {
            let mut s = Style::default();
            s.width = Some(LengthPercentageAuto::Points(50.0));
            s.height = Some(LengthPercentageAuto::Points(20.0));
            div_resolved(id, s, Vec::new())
        };
        let mut wrapper_style = Style::default();
        wrapper_style.display = Some(j2v_types::style::Display::Contents);
        let wrapper = div_resolved("wrapper", wrapper_style, vec![cell("g1"), cell("g2")]);
        let direct = cell("direct");

        let mut row_style = Style::default();
        row_style.display = Some(j2v_types::style::Display::Flex);
        row_style.flex_direction = Some(j2v_types::style::FlexDirection::Row);
        row_style.width = Some(LengthPercentageAuto::Points(300.0));
        row_style.height = Some(LengthPercentageAuto::Points(50.0));
        let row = div_resolved("row", row_style, vec![wrapper, direct]);

        let layout = compute_scene_layout(&[&row], 800.0, 600.0, &font_reg);
        assert!(
            !layout.abs_node_bounds.contains_key("wrapper"),
            "contents wrapper must not create a box"
        );
        let row_b = layout.abs_node_bounds.get("row").expect("row laid out");
        let g1 = layout.abs_node_bounds.get("g1").expect("g1 laid out");
        let g2 = layout.abs_node_bounds.get("g2").expect("g2 laid out");
        let direct_b = layout.abs_node_bounds.get("direct").expect("direct laid out");
        assert_eq!(g1.x0 - row_b.x0, 0.0);
        assert_eq!(g2.x0 - row_b.x0, 50.0);
        assert_eq!(direct_b.x0 - row_b.x0, 100.0);
        assert_eq!(g1.y0, g2.y0);
        assert_eq!(g2.y0, direct_b.y0);
    }

    #[test]
    fn test_position_fixed_resolves_against_viewport() {
        let font_reg = FontRegistry::new();
        let mut fixed_style = Style::default();
        fixed_style.position = Some(j2v_types::style::Position::Fixed);
        fixed_style.right = Some(LengthPercentageAuto::Points(20.0));
        fixed_style.bottom = Some(LengthPercentageAuto::Points(20.0));
        fixed_style.width = Some(LengthPercentageAuto::Points(100.0));
        fixed_style.height = Some(LengthPercentageAuto::Points(40.0));
        let fixed = div_resolved("fixed", fixed_style, Vec::new());

        // Offset parent: root centers this 400x300 box at (200, 150) in an
        // 800x600 canvas, so viewport anchoring (680, 540) cannot be an
        // accident of parent-relative placement.
        let mut parent_style = Style::default();
        parent_style.width = Some(LengthPercentageAuto::Points(400.0));
        parent_style.height = Some(LengthPercentageAuto::Points(300.0));
        let parent = div_resolved("parent", parent_style, vec![fixed]);

        let layout = compute_scene_layout(&[&parent], 800.0, 600.0, &font_reg);
        let b = layout.abs_node_bounds.get("fixed").expect("fixed laid out");
        assert_eq!(b.x0, 800.0 - 120.0);
        assert_eq!(b.y0, 600.0 - 60.0);
        assert_eq!(b.width(), 100.0);
        assert_eq!(b.height(), 40.0);
    }

    #[test]
    fn test_flex_cyclic_inflation_avoided() {
        let font_reg = FontRegistry::new();

        // Intermediate column with flex: 1 1 0% and no definite height
        let mut inter_style = Style::default();
        inter_style.flex = Some(serde_json::Value::String("1 1 0%".to_string()));
        inter_style.flex_direction = Some(j2v_types::style::FlexDirection::Column);

        // Child with height: 100%
        let mut child_style = Style::default();
        child_style.height = Some(LengthPercentageAuto::Percent(1.0));
        child_style.flex_direction = Some(j2v_types::style::FlexDirection::Column);

        // Grandchild with fixed size 300x400
        let mut grand_style = Style::default();
        grand_style.width = Some(LengthPercentageAuto::Points(300.0));
        grand_style.height = Some(LengthPercentageAuto::Points(400.0));

        let grandchild = ResolvedNode {
            id: Some("grandchild".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "div".to_string(),
                id: Some("grandchild".to_string()),
                style: Some(grand_style),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let child = ResolvedNode {
            id: Some("child".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "div".to_string(),
                id: Some("child".to_string()),
                style: Some(child_style),
                ..Default::default()
            },
            children: vec![grandchild],
            resolved_attr_times: Default::default(),
        };

        let inter_node = ResolvedNode {
            id: Some("inter".to_string()),
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "div".to_string(),
                id: Some("inter".to_string()),
                style: Some(inter_style),
                ..Default::default()
            },
            children: vec![child],
            resolved_attr_times: Default::default(),
        };

        let layout = compute_scene_layout(&[&inter_node], 1920.0, 1080.0, &font_reg);
        let child_bounds = layout.abs_node_bounds.get("child").expect("child should be laid out");
        assert!(child_bounds.height() <= 1080.0, "Child height inflated: {}", child_bounds.height());
    }

    // --- HTML Phase 3 layout tests -------------------------------------

    fn rn(
        tag: &str,
        id: &str,
        attrs: &[(&str, serde_json::Value)],
        content: Option<&str>,
        style: Option<Style>,
        children: Vec<ResolvedNode>,
    ) -> ResolvedNode {
        ResolvedNode {
            id: Some(id.to_string()),
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: tag.to_string(),
                id: Some(id.to_string()),
                attrs: attrs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
                content: content.map(str::to_string),
                style,
                ..Default::default()
            },
            children,
            resolved_attr_times: Default::default(),
        }
    }

    fn details_tree(open: Option<serde_json::Value>) -> ResolvedNode {
        let mut attrs: Vec<(&str, serde_json::Value)> = Vec::new();
        if let Some(v) = open {
            attrs.push(("open", v));
        }
        rn(
            "details",
            "det",
            &attrs,
            None,
            None,
            vec![
                rn("summary", "sum", &[], Some("More"), None, vec![]),
                rn("p", "body", &[], Some("Hidden body text"), None, vec![]),
            ],
        )
    }

    #[test]
    fn phase3_closed_details_hides_non_summary_open_shows() {
        let font_reg = FontRegistry::new();
        let closed = details_tree(None);
        let layout = compute_scene_layout(&[&closed], 800.0, 600.0, &font_reg);
        assert!(layout.abs_node_bounds.contains_key("sum"), "summary must lay out");
        assert!(
            !layout.abs_node_bounds.contains_key("body"),
            "closed details must hide non-summary children"
        );

        let open = details_tree(Some(serde_json::json!(true)));
        let layout = compute_scene_layout(&[&open], 800.0, 600.0, &font_reg);
        assert!(layout.abs_node_bounds.contains_key("sum"));
        assert!(
            layout.abs_node_bounds.contains_key("body"),
            "open details must lay out all children"
        );

        // "false" string is closed too.
        let closed_str = details_tree(Some(serde_json::json!("false")));
        let layout = compute_scene_layout(&[&closed_str], 800.0, 600.0, &font_reg);
        assert!(!layout.abs_node_bounds.contains_key("body"));
    }

    #[test]
    fn phase3_closed_details_synthesizes_default_label_height() {
        let font_reg = FontRegistry::new();
        let root = rn(
            "details",
            "det",
            &[],
            None,
            None,
            vec![rn("p", "body", &[], Some("Hidden body text"), None, vec![])],
        );
        let layout = compute_scene_layout(&[&root], 800.0, 600.0, &font_reg);
        assert!(!layout.abs_node_bounds.contains_key("body"));
        let b = layout
            .abs_node_bounds
            .get("det")
            .expect("details itself must lay out with synthesized label");
        assert!(b.height() > 10.0, "synthesized 'Details' label needs height, got {}", b.height());
        assert!(b.width() > 40.0, "synthesized label needs width, got {}", b.width());
    }

    #[test]
    fn phase3_dialog_closed_is_none_open_lays_out() {
        let font_reg = FontRegistry::new();
        let closed = rn("dialog", "dlg", &[], Some("Modal"), None, vec![]);
        let layout = compute_scene_layout(&[&closed], 800.0, 600.0, &font_reg);
        assert!(
            !layout.abs_node_bounds.contains_key("dlg"),
            "closed dialog must not lay out (display:none)"
        );

        let open = rn(
            "dialog",
            "dlg",
            &[("open", serde_json::json!(true))],
            Some("Modal"),
            None,
            vec![],
        );
        let layout = compute_scene_layout(&[&open], 800.0, 600.0, &font_reg);
        assert!(layout.abs_node_bounds.contains_key("dlg"), "open dialog must lay out");
    }

    #[test]
    fn phase3_meter_default_intrinsic_size() {
        let font_reg = FontRegistry::new();
        let meter = rn(
            "meter",
            "m",
            &[("value", serde_json::json!(0.5))],
            None,
            None,
            vec![],
        );
        let layout = compute_scene_layout(&[&meter], 800.0, 600.0, &font_reg);
        let b = layout.abs_node_bounds.get("m").expect("meter laid out");
        assert_eq!(b.width(), 120.0);
        assert_eq!(b.height(), 16.0);
    }

    #[test]
    fn phase3_fieldset_legend_straddles_top_border() {
        let font_reg = FontRegistry::new();
        let mut fs_style = Style::default();
        fs_style.border = Some("1px solid #c0c0c0".to_string());
        fs_style.padding_top = Some(j2v_types::values::LengthPercentage::Points(10.0));
        fs_style.padding_left = Some(j2v_types::values::LengthPercentage::Points(12.0));
        fs_style.padding_right = Some(j2v_types::values::LengthPercentage::Points(12.0));
        fs_style.padding_bottom = Some(j2v_types::values::LengthPercentage::Points(12.0));
        let legend_style = Style {
            font_size: Some(j2v_types::values::LengthPercentage::Points(16.0)),
            ..Default::default()
        };
        let root = rn(
            "fieldset",
            "fs",
            &[],
            None,
            Some(fs_style),
            vec![
                rn("legend", "leg", &[], Some("Legend"), Some(legend_style), vec![]),
                rn("p", "body", &[], Some("Body"), None, vec![]),
            ],
        );
        let layout = compute_scene_layout(&[&root], 800.0, 600.0, &font_reg);
        let leg = layout.abs_node_bounds.get("leg").expect("legend laid out");
        let fs = layout.abs_node_bounds.get("fs").expect("fieldset laid out");
        // Legend rect vertically overlaps the fieldset top border edge
        // (fieldset top + 0..1px band).
        assert!(
            leg.y0 < fs.y0 + 1.0 && leg.y1 > fs.y0 + 1.0,
            "legend must straddle top border: legend y {}..{}, fieldset y {}",
            leg.y0,
            leg.y1,
            fs.y0
        );
        let body = layout.abs_node_bounds.get("body").expect("body laid out");
        assert!(body.y0 > fs.y0 + 1.0, "body stays below the top border");
    }

    // --- HTML Phase 4 layout tests -------------------------------------

    #[test]
    fn phase4_input_intrinsic_sizes_by_type() {
        let font_reg = FontRegistry::new();
        let bounds_of =
            |pairs: &[(&str, serde_json::Value)]| -> (f64, f64) {
                let node = rn("input", "in", pairs, None, None, vec![]);
                let layout = compute_scene_layout(&[&node], 800.0, 600.0, &font_reg);
                layout
                    .abs_node_bounds
                    .get("in")
                    .map(|b| (b.width(), b.height()))
                    .unwrap_or((0.0, 0.0))
            };
        assert_eq!(bounds_of(&[]), (180.0, 32.0), "default text");
        assert_eq!(bounds_of(&[("type", serde_json::json!("password"))]), (180.0, 32.0));
        assert_eq!(bounds_of(&[("type", serde_json::json!("CHECKBOX"))]), (16.0, 16.0));
        assert_eq!(bounds_of(&[("type", serde_json::json!("radio"))]), (16.0, 16.0));
        assert_eq!(bounds_of(&[("type", serde_json::json!("range"))]), (140.0, 20.0));
        assert_eq!(bounds_of(&[("type", serde_json::json!("color"))]), (44.0, 24.0));
        assert_eq!(bounds_of(&[("type", serde_json::json!("hidden"))]), (0.0, 0.0), "hidden is zero-size");
        let submit = bounds_of(&[("type", serde_json::json!("submit"))]);
        assert!(submit.0 >= 80.0 && submit.1 == 32.0, "submit button size: {submit:?}");
    }

    #[test]
    fn phase4_textarea_rows_cols_and_author_size() {
        let font_reg = FontRegistry::new();
        let ta = rn("textarea", "ta", &[], None, None, vec![]);
        let layout = compute_scene_layout(&[&ta], 800.0, 600.0, &font_reg);
        let b = layout.abs_node_bounds.get("ta").expect("textarea laid out");
        assert_eq!((b.width(), b.height()), (220.0, 80.0), "defaults");

        let sized = rn(
            "textarea",
            "ta2",
            &[("cols", serde_json::json!(40.0)), ("rows", serde_json::json!(5.0))],
            None,
            None,
            vec![],
        );
        let layout = compute_scene_layout(&[&sized], 800.0, 600.0, &font_reg);
        let b = layout.abs_node_bounds.get("ta2").expect("textarea laid out");
        assert_eq!((b.width(), b.height()), (440.0, 200.0), "cols/rows adjust the default");

        // Author style width/height wins over the cols/rows intrinsic size.
        let mut style = Style::default();
        style.width = Some(LengthPercentageAuto::Points(300.0));
        style.height = Some(LengthPercentageAuto::Points(100.0));
        let styled = rn(
            "textarea",
            "ta3",
            &[("cols", serde_json::json!(40.0)), ("rows", serde_json::json!(5.0))],
            None,
            Some(style),
            vec![],
        );
        let layout = compute_scene_layout(&[&styled], 800.0, 600.0, &font_reg);
        let b = layout.abs_node_bounds.get("ta3").expect("textarea laid out");
        assert_eq!((b.width(), b.height()), (300.0, 100.0), "author size wins");
    }

    #[test]
    fn phase4_select_children_get_no_boxes_and_output_is_inline() {
        let font_reg = FontRegistry::new();
        let select = rn(
            "select",
            "sel",
            &[],
            None,
            None,
            vec![
                rn("option", "opt1", &[], Some("Apple"), None, vec![]),
                rn(
                    "optgroup",
                    "grp",
                    &[("label", serde_json::json!("Fruit"))],
                    None,
                    None,
                    vec![rn("option", "opt2", &[("selected", serde_json::json!(true))], Some("Pear"), None, vec![])],
                ),
            ],
        );
        let layout = compute_scene_layout(&[&select], 800.0, 600.0, &font_reg);
        let b = layout.abs_node_bounds.get("sel").expect("select laid out");
        assert_eq!((b.width(), b.height()), (180.0, 32.0));
        for id in ["opt1", "grp", "opt2"] {
            assert!(
                !layout.abs_node_bounds.contains_key(id),
                "{id} must not lay out as a visible box inside <select>"
            );
        }
        assert!(INLINE_TAGS.contains(&"output"), "output is inline-level");
    }
}
