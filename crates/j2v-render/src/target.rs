//! Shared sub-element target resolver (`#id:subtarget`).
//!
//! Single target-rect resolver shared by `<presenter>`, `<cursor>` and
//! `<callout>` so agents can point at whole nodes (`#card`) as well as
//! specific code lines (`#code:line(4)`), line ranges (`#code:lines(4..6)`),
//! text substrings (`#copy:text("0.48ms")`), table rows/cells
//! (`#tbl:row(2)`, `#tbl:cell(2,1)`) and nested SVG elements (`#arch:#db_node`).
//!
//! Pure functional evaluation: no per-frame allocation beyond small rects,
//! no panics (unresolvable targets return `None`).

use std::collections::HashMap;

use j2v_timeline::types::ResolvedNode;
use kurbo::Rect as KurboRect;

use crate::fonts::FontRegistry;
use crate::svg::SvgCache;
use crate::text::ParagraphCache;

/// Sub-element selector after `#node_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubTarget {
    Whole,
    /// 1-based line number: `#code:line(4)`.
    Line(usize),
    /// 1-based inclusive line range: `#code:lines(4..6)`.
    Lines(usize, usize),
    /// First case-insensitive substring match in a text node: `#copy:text("0.48ms")`.
    Text(String),
    /// 1-based table row (`0` = header): `#tbl:row(2)`.
    Row(usize),
    /// 1-based (row, col): `#tbl:cell(2,1)`.
    Cell(usize, usize),
    /// Nested SVG element id: `#arch:#db_node`.
    SvgId(String),
    /// Sub-node inside a `<diagram>` / `<flow>`: `#arch:api`.
    DiagramNode(String),
    /// Directed edge inside a `<diagram>` / `<flow>`: `#arch:api->db`.
    DiagramEdge(String, String),
}

/// Parsed `#node_id[:subtarget]` selector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSelector {
    pub node_id: String,
    pub sub: SubTarget,
}

/// Parses `#node[:sub]` into [`TargetSelector`].
///
/// Both `"#api-code:line(4)"` and `"api-code:line(4)"` parse identically to
/// `node_id = "api-code"`. Unknown sub-target syntax falls back to [`SubTarget::Whole`].
pub fn parse_target_selector(raw: &str) -> TargetSelector {
    let s = raw.trim().trim_start_matches('#').trim().to_string();
    if s.is_empty() {
        return TargetSelector {
            node_id: String::new(),
            sub: SubTarget::Whole,
        };
    }
    let Some(colon) = s.find(':') else {
        return TargetSelector {
            node_id: s,
            sub: SubTarget::Whole,
        };
    };
    let node_id = s[..colon].trim().to_string();
    let sub_raw = s[colon + 1..].trim();
    if node_id.is_empty() {
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    if sub_raw.is_empty() {
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    // Nested SVG element: `#diagram:#box1` (sub starts with `#`).
    if let Some(stripped) = sub_raw.strip_prefix('#') {
        let id = stripped.trim();
        if id.is_empty() {
            return TargetSelector {
                node_id,
                sub: SubTarget::Whole,
            };
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::SvgId(id.to_string()),
        };
    }
    let lower = sub_raw.to_ascii_lowercase();
    // line(n)
    if lower.starts_with("line(") && sub_raw.ends_with(')') {
        let inner = &sub_raw[5..sub_raw.len() - 1];
        if let Ok(n) = inner.trim().parse::<usize>() {
            return TargetSelector {
                node_id,
                sub: SubTarget::Line(n),
            };
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    // lines(a..b)
    if lower.starts_with("lines(") && sub_raw.ends_with(')') {
        let inner = &sub_raw[6..sub_raw.len() - 1];
        if let Some((a_s, b_s)) = inner.split_once("..") {
            if let (Ok(a), Ok(b)) = (a_s.trim().parse::<usize>(), b_s.trim().parse::<usize>()) {
                return TargetSelector {
                    node_id,
                    sub: SubTarget::Lines(a, b),
                };
            }
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    // text("needle")
    if lower.starts_with("text(") && sub_raw.ends_with(')') {
        let inner = &sub_raw[5..sub_raw.len() - 1].trim();
        let needle = inner
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| {
                inner
                    .strip_prefix('\'')
                    .and_then(|s| s.strip_suffix('\''))
            })
            .unwrap_or(inner)
            .to_string();
        if needle.is_empty() {
            return TargetSelector {
                node_id,
                sub: SubTarget::Whole,
            };
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::Text(needle),
        };
    }
    // row(n)
    if lower.starts_with("row(") && sub_raw.ends_with(')') {
        let inner = &sub_raw[4..sub_raw.len() - 1];
        if let Ok(n) = inner.trim().parse::<usize>() {
            return TargetSelector {
                node_id,
                sub: SubTarget::Row(n),
            };
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    // cell(r,c)
    if lower.starts_with("cell(") && sub_raw.ends_with(')') {
        let inner = &sub_raw[5..sub_raw.len() - 1];
        if let Some((r_s, c_s)) = inner.split_once(',') {
            if let (Ok(r), Ok(c)) = (r_s.trim().parse::<usize>(), c_s.trim().parse::<usize>()) {
                return TargetSelector {
                    node_id,
                    sub: SubTarget::Cell(r, c),
                };
            }
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    // Diagram edge: `#arch:api->db`
    if let Some((from_s, to_s)) = sub_raw.split_once("->") {
        let from = from_s.trim();
        let to = to_s.trim();
        if !from.is_empty() && !to.is_empty() {
            return TargetSelector {
                node_id,
                sub: SubTarget::DiagramEdge(from.to_string(), to.to_string()),
            };
        }
        return TargetSelector {
            node_id,
            sub: SubTarget::Whole,
        };
    }
    // Diagram node: `#arch:api` (non-empty identifier without call parens).
    if !sub_raw.contains('(') && !sub_raw.contains(')') && !sub_raw.contains(char::is_whitespace) {
        return TargetSelector {
            node_id,
            sub: SubTarget::DiagramNode(sub_raw.to_string()),
        };
    }
    TargetSelector {
        node_id,
        sub: SubTarget::Whole,
    }
}

/// Context for resolving a target selector to a scene-absolute rect.
pub struct TargetResolveContext<'a> {
    pub scene_nodes: &'a [&'a ResolvedNode],
    pub abs_bounds: &'a HashMap<String, KurboRect>,
    pub font_registry: &'a FontRegistry,
    pub svg_cache: &'a SvgCache,
    pub paragraph_cache: Option<&'a ParagraphCache>,
    pub local_times: Option<&'a HashMap<String, f64>>,
}

/// Resolves `#node[:sub]` to a scene-absolute rect. Returns `None` when the
/// node, bounds, or sub-element cannot be found (callers fall back or skip).
pub fn resolve_target_rect(
    raw_target: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<KurboRect> {
    let sel = parse_target_selector(raw_target);
    if sel.node_id.is_empty() {
        return None;
    }
    let node = find_node_by_id(ctx.scene_nodes, &sel.node_id)?;
    let rect = ctx.abs_bounds.get(&sel.node_id).copied()?;
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    match sel.sub {
        SubTarget::Whole => Some(tighten_whole_rect(node, rect, ctx)),
        SubTarget::Line(n) => {
            if !is_code_tag(&node.tag) {
                return None;
            }
            let lt = ctx
                .local_times
                .and_then(|m| m.get(&sel.node_id).copied())
                .unwrap_or(0.0);
            crate::code_node::code_line_rect(node, rect, n, n, lt)
        }
        SubTarget::Lines(a, b) => {
            if !is_code_tag(&node.tag) {
                return None;
            }
            let lt = ctx
                .local_times
                .and_then(|m| m.get(&sel.node_id).copied())
                .unwrap_or(0.0);
            crate::code_node::code_line_rect(node, rect, a, b, lt)
        }
        SubTarget::Text(ref needle) => text_sub_rect(node, rect, needle, ctx),
        SubTarget::Row(r) => crate::table_node::table_cell_rect(node, rect, r, None),
        SubTarget::Cell(r, c) => crate::table_node::table_cell_rect(node, rect, r, Some(c)),
        SubTarget::SvgId(ref svg_id) => svg_sub_rect(node, rect, svg_id, ctx),
        SubTarget::DiagramNode(ref sub_id) => diagram_node_sub_rect(node, rect, sub_id, ctx)
            .or_else(|| svg_sub_rect(node, rect, sub_id, ctx)),
        SubTarget::DiagramEdge(ref from, ref to) => diagram_edge_sub_rect(node, rect, from, to, ctx),
    }
}

/// Shrinks a whole-node rect to its painted content for text-bearing and
/// code nodes so pointers and ink hug glyphs instead of trailing blank
/// space. Falls back to the full `rect` when the content already fills the
/// box (wrapped/multi-line text, full-bleed code), is empty, or belongs to
/// a container with element children.
fn tighten_whole_rect(
    node: &ResolvedNode,
    rect: KurboRect,
    ctx: &TargetResolveContext<'_>,
) -> KurboRect {
    // Code blocks hug their widest line (full height is kept).
    if node.tag.eq_ignore_ascii_case("code") || node.tag.eq_ignore_ascii_case("rich-code") {
        let lt = ctx
            .local_times
            .and_then(|m| {
                node.id
                    .as_deref()
                    .and_then(|id| m.get(id).copied())
            })
            .unwrap_or(0.0);
        if let Some(r) =
            crate::code_node::code_line_text_rect(node, rect, 1, usize::MAX, lt, ctx.font_registry)
        {
            if r.x1 > r.x0 + 1.0 && r.x1 <= rect.x1 + 1.0 {
                return KurboRect::new(r.x0, rect.y0, r.x1, rect.y1);
            }
        }
        return rect;
    }
    if !is_text_tag(&node.tag) || !node.children.is_empty() {
        return rect;
    }
    let content = node
        .node
        .content
        .as_deref()
        .or_else(|| node.node.attrs.get("text").and_then(|v| v.as_str()))
        .unwrap_or("");
    if content.trim().is_empty() {
        return rect;
    }
    let style = node.node.style.as_ref();
    let font_family = style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or("Google Sans");
    let default_size = j2v_types::style::default_font_size_for_tag(&node.tag);
    let font_size = style
        .and_then(|s| s.font_size.clone())
        .map(|v| match v {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => p.max(8.0),
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(default_size),
            j2v_types::values::LengthPercentage::Relative(_) => default_size,
        })
        .unwrap_or(default_size);
    let default_weight = j2v_types::style::default_font_weight_for_tag(&node.tag);
    let font_weight = style
        .and_then(|s| s.font_weight)
        .map(|w| w.to_u16())
        .unwrap_or(default_weight);
    let width = (rect.width() as f32).max(1.0);
    let params = crate::text::TextRenderParams {
        text: content,
        font_family,
        font_size,
        font_weight,
        color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    let para = crate::text::create_paragraph(&params, ctx.font_registry, width);
    // Wrapped text fills the block: keep the full rect.
    if para.line_number() != 1 {
        return rect;
    }
    let w = para.max_intrinsic_width() as f64;
    if !(w > 1.0) || w >= rect.width() - 1.0 {
        return rect;
    }
    let align = style
        .and_then(|s| s.text_align)
        .unwrap_or(j2v_types::style::TextAlign::Left);
    let (mut x0, mut x1) = match align {
        j2v_types::style::TextAlign::Left | j2v_types::style::TextAlign::Justify => {
            (rect.x0, rect.x0 + w)
        }
        j2v_types::style::TextAlign::Center => {
            let cx = rect.x0 + rect.width() / 2.0;
            (cx - w / 2.0, cx + w / 2.0)
        }
        j2v_types::style::TextAlign::Right => (rect.x1 - w, rect.x1),
        j2v_types::style::TextAlign::Start => (rect.x0, rect.x0 + w),
        j2v_types::style::TextAlign::End => (rect.x1 - w, rect.x1),
    };
    x0 = x0.max(rect.x0);
    x1 = x1.min(rect.x1);
    if x1 <= x0 + 1.0 {
        return rect;
    }
    KurboRect::new(x0, rect.y0, x1, rect.y1)
}

/// One tight rect per line for `#code:lines(a..b)` (document order).
/// Used by `<presenter>` trace to underline/highlight every line in a
/// range instead of only the last one. Returns `None` unless at least two
/// lines resolve (single lines use the single-rect path).
pub fn resolve_code_lines_individually(
    raw_target: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<Vec<KurboRect>> {
    let sel = parse_target_selector(raw_target);
    if sel.node_id.is_empty() {
        return None;
    }
    let (a, b) = match sel.sub {
        SubTarget::Lines(a, b) => (a.min(b), a.max(b)),
        _ => return None,
    };
    if a == b {
        return None;
    }
    let node = find_node_by_id(ctx.scene_nodes, &sel.node_id)?;
    if !is_code_tag(&node.tag) {
        return None;
    }
    let rect = ctx.abs_bounds.get(&sel.node_id).copied()?;
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let lt = ctx
        .local_times
        .and_then(|m| m.get(&sel.node_id).copied())
        .unwrap_or(0.0);
    let mut out = Vec::new();
    for n in a..=b {
        if let Some(r) =
            crate::code_node::code_line_text_rect(node, rect, n, n, lt, ctx.font_registry)
        {
            out.push(r);
        }
    }
    if out.len() >= 2 {
        Some(out)
    } else {
        None
    }
}

/// Tight text-bounds variant for `#code:line(n)` / `#code:lines(a..b)`
/// targets (x-span hugs the painted code text instead of the full-bleed
/// node width). Used by `<presenter>` trace so the tip travels the code,
/// not trailing blank space. Returns `None` for non-code targets — callers
/// fall back to [`resolve_target_rect`].
pub fn resolve_code_line_text_rect(
    raw_target: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<KurboRect> {
    let sel = parse_target_selector(raw_target);
    if sel.node_id.is_empty() {
        return None;
    }
    let (a, b) = match sel.sub {
        SubTarget::Line(n) => (n, n),
        SubTarget::Lines(a, b) => (a, b),
        _ => return None,
    };
    let node = find_node_by_id(ctx.scene_nodes, &sel.node_id)?;
    if !is_code_tag(&node.tag) {
        return None;
    }
    let rect = ctx.abs_bounds.get(&sel.node_id).copied()?;
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return None;
    }
    let lt = ctx
        .local_times
        .and_then(|m| m.get(&sel.node_id).copied())
        .unwrap_or(0.0);
    crate::code_node::code_line_text_rect(node, rect, a, b, lt, ctx.font_registry)
}

/// Maps an anchor name to a point inside `rect`.
///
/// Recognized: `top-left`, `top`, `top-right`, `left`, `center`, `right`,
/// `bottom-left`, `bottom`, `bottom-right` (plus `topleft`-style aliases,
/// case-insensitive). Unknown anchors fall back to `center`.
pub fn resolve_anchor_point(rect: &KurboRect, anchor: &str) -> (f32, f32) {
    let x0 = rect.x0 as f32;
    let y0 = rect.y0 as f32;
    let x1 = rect.x1 as f32;
    let y1 = rect.y1 as f32;
    let w = rect.width() as f32;
    let h = rect.height() as f32;
    match anchor.to_ascii_lowercase().as_str() {
        "top-left" | "topleft" => (x0, y0),
        "top" => (x0 + w * 0.5, y0),
        "top-right" | "topright" => (x1, y0),
        "left" => (x0, y0 + h * 0.5),
        "center" => (x0 + w * 0.5, y0 + h * 0.5),
        "right" => (x1, y0 + h * 0.5),
        "bottom-left" | "bottomleft" => (x0, y1),
        "bottom" => (x0 + w * 0.5, y1),
        "bottom-right" | "bottomright" => (x1, y1),
        _ => (x0 + w * 0.5, y0 + h * 0.5),
    }
}

fn is_diagram_tag(tag: &str) -> bool {
    tag.eq_ignore_ascii_case("diagram") || tag.eq_ignore_ascii_case("flow")
}

fn diagram_node_sub_rect(
    node: &ResolvedNode,
    rect: KurboRect,
    sub_id: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<KurboRect> {
    if !is_diagram_tag(&node.tag) || sub_id.is_empty() {
        return None;
    }
    let local_container = skia_safe::Rect::from_wh(rect.width() as f32, rect.height() as f32);
    let layout = crate::diagram_node::compute_diagram_layout(
        &node.node.attrs,
        local_container,
        ctx.font_registry,
    );
    let sub = layout.node_rects.get(sub_id)?;
    Some(KurboRect::new(
        rect.x0 + sub.left() as f64,
        rect.y0 + sub.top() as f64,
        rect.x0 + sub.right() as f64,
        rect.y0 + sub.bottom() as f64,
    ))
}

fn diagram_edge_sub_rect(
    node: &ResolvedNode,
    rect: KurboRect,
    from: &str,
    to: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<KurboRect> {
    if !is_diagram_tag(&node.tag) || from.is_empty() || to.is_empty() {
        return None;
    }
    let local_container = skia_safe::Rect::from_wh(rect.width() as f32, rect.height() as f32);
    let layout = crate::diagram_node::compute_diagram_layout(
        &node.node.attrs,
        local_container,
        ctx.font_registry,
    );
    let occ = format!("{from}->{to}");
    let edge = layout
        .edges
        .iter()
        .find(|e| e.occurrence_key == occ || (e.from == from && e.to == to))?;
    let b = edge.bounds;
    Some(KurboRect::new(
        rect.x0 + b.left() as f64,
        rect.y0 + b.top() as f64,
        rect.x0 + b.right() as f64,
        rect.y0 + b.bottom() as f64,
    ))
}

fn is_code_tag(tag: &str) -> bool {
    tag.eq_ignore_ascii_case("code") || tag.eq_ignore_ascii_case("rich-code")
}

pub(crate) fn find_node_by_id<'a>(
    nodes: &[&'a ResolvedNode],
    id: &str,
) -> Option<&'a ResolvedNode> {
    for n in nodes {
        if n.id.as_deref() == Some(id) {
            return Some(n);
        }
        if !n.children.is_empty() {
            let refs: Vec<&ResolvedNode> = n.children.iter().collect();
            if let Some(found) = find_node_by_id(&refs, id) {
                return Some(found);
            }
        }
    }
    None
}

fn is_text_tag(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "span" | "div" | "li"
    )
}

fn text_sub_rect(
    node: &ResolvedNode,
    rect: KurboRect,
    needle: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<KurboRect> {
    if !is_text_tag(&node.tag) {
        return None;
    }
    if needle.is_empty() {
        return None;
    }
    let content = node
        .node
        .content
        .as_deref()
        .or_else(|| node.node.attrs.get("text").and_then(|v| v.as_str()))
        .unwrap_or("");
    if content.is_empty() {
        return None;
    }
    let style = node.node.style.as_ref();
    let font_family = style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or("Google Sans");
    let default_size = j2v_types::style::default_font_size_for_tag(&node.tag);
    let font_size = style
        .and_then(|s| s.font_size.clone())
        .map(|v| match v {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => p.max(8.0),
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(default_size),
            j2v_types::values::LengthPercentage::Relative(_) => default_size,
        })
        .unwrap_or(default_size);
    let default_weight = j2v_types::style::default_font_weight_for_tag(&node.tag);
    let font_weight = style
        .and_then(|s| s.font_weight)
        .map(|w| w.to_u16())
        .unwrap_or(default_weight);
    let width = (rect.width() as f32).max(1.0);
    let params = crate::text::TextRenderParams {
        text: content,
        font_family,
        font_size,
        font_weight,
        color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    let para = crate::text::create_paragraph(&params, ctx.font_registry, width);
    // Case-insensitive first match; offsets are UTF-16 for Skia.
    let hay = content.to_lowercase();
    let ndl = needle.to_lowercase();
    let byte_start = hay.find(ndl.as_str())?;
    let utf16_start = hay[..byte_start].encode_utf16().count();
    let utf16_len = ndl.encode_utf16().count();
    if utf16_len == 0 {
        return None;
    }
    let range = utf16_start..utf16_start + utf16_len;
    let boxes = para.get_rects_for_range(
        range,
        skia_safe::textlayout::RectHeightStyle::Tight,
        skia_safe::textlayout::RectWidthStyle::Tight,
    );
    if boxes.is_empty() {
        return None;
    }
    let mut x0 = f32::INFINITY;
    let mut y0 = f32::INFINITY;
    let mut x1 = f32::NEG_INFINITY;
    let mut y1 = f32::NEG_INFINITY;
    for b in &boxes {
        let r = b.rect;
        if r.width() <= 0.0 || r.height() <= 0.0 {
            continue;
        }
        x0 = x0.min(r.left());
        y0 = y0.min(r.top());
        x1 = x1.max(r.right());
        y1 = y1.max(r.bottom());
    }
    if !x0.is_finite() || !y0.is_finite() || x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(KurboRect::new(
        rect.x0 + x0 as f64,
        rect.y0 + y0 as f64,
        rect.x0 + x1 as f64,
        rect.y0 + y1 as f64,
    ))
}

fn svg_sub_rect(
    node: &ResolvedNode,
    rect: KurboRect,
    svg_id: &str,
    ctx: &TargetResolveContext<'_>,
) -> Option<KurboRect> {
    if !node.tag.eq_ignore_ascii_case("svg") {
        return None;
    }
    if svg_id.is_empty() {
        return None;
    }
    let local_time = node
        .id
        .as_deref()
        .and_then(|id| ctx.local_times.and_then(|lt| lt.get(id)).copied())
        .unwrap_or(0.0);
    let mut baked_attrs_storage: Option<HashMap<String, serde_json::Value>> = None;
    let mut baked_content_storage: Option<String> = None;
    if let Some(baked) = node.node.baked_frames.as_ref() {
        let lifespan = (node.resolved_end - node.resolved_start).max(0.001);
        let progress = (local_time / lifespan).clamp(0.0, 1.0) as f32 as f64;
        if let Some(ov) = baked.for_progress(progress) {
            if ov.content.is_some() || !ov.attr_patches.is_empty() {
                let mut s = j2v_types::style::Style::default();
                let mut a = node.node.attrs.clone();
                let mut c = node.node.content.clone();
                j2v_types::apply_frame_override(&mut s, &mut a, &mut c, ov);
                baked_attrs_storage = Some(a);
                baked_content_storage = c;
            }
        }
    }
    let attrs = baked_attrs_storage.as_ref().unwrap_or(&node.node.attrs);
    let src = attrs.get("src").and_then(|v| v.as_str()).map(str::trim);
    // Inline markup (content / attrs.content / inline src) vs file/src lookup.
    let inline = baked_content_storage
        .as_deref()
        .or(node.node.content.as_deref())
        .or_else(|| attrs.get("content").and_then(|v| v.as_str()))
        .or_else(|| {
            src.filter(|s| s.starts_with('<') || s.contains("<svg"))
        });
    let smil_time = crate::svg::resolve_smil_time(attrs, local_time);
    let compiled = if let Some(markup) = inline {
        let key = format!("target:{}", node.id.as_deref().unwrap_or(&node.tag));
        ctx.svg_cache.get_or_parse_str_compiled(&key, markup).ok()?
    } else if let Some(s) = src {
        if s.is_empty() {
            return None;
        }
        ctx.svg_cache.get_or_load_compiled(s).ok()?
    } else {
        return None;
    };
    let (svg_w, svg_h, bbox_x, bbox_y, bbox_w, bbox_h) =
        compiled.resolve_sub_bounds(svg_id, smil_time, false)?;
    if bbox_w <= 0.0 || bbox_h <= 0.0 {
        return None;
    }
    // Map from SVG viewBox space into `node_rect` with the node's ObjectFit
    // transform (mirrors `render_usvg_tree_in_box`).
    if svg_w <= 0.0 || svg_h <= 0.0 {
        return None;
    }
    let box_w = rect.width() as f32;
    let box_h = rect.height() as f32;
    if box_w <= 0.0 || box_h <= 0.0 {
        return None;
    }
    let fit = node
        .node
        .style
        .as_ref()
        .and_then(|s| s.object_fit)
        .unwrap_or(j2v_types::style::ObjectFit::Contain);
    let pos = node
        .node
        .style
        .as_ref()
        .and_then(|s| s.object_position.as_deref());
    let (pos_x, pos_y) = crate::image_node::parse_object_position(pos);
    use j2v_types::style::ObjectFit as Fit;
    let (scale_x, scale_y, drawn_w, drawn_h) = match fit {
        Fit::Fill => (box_w / svg_w, box_h / svg_h, box_w, box_h),
        Fit::Contain => {
            let s = (box_w / svg_w).min(box_h / svg_h);
            (s, s, svg_w * s, svg_h * s)
        }
        Fit::Cover => {
            let s = (box_w / svg_w).max(box_h / svg_h);
            (s, s, svg_w * s, svg_h * s)
        }
        Fit::None => (1.0, 1.0, svg_w, svg_h),
        Fit::ScaleDown => {
            let s = (box_w / svg_w).min(box_h / svg_h).min(1.0);
            (s, s, svg_w * s, svg_h * s)
        }
    };
    let (offset_x, offset_y) = if matches!(fit, Fit::Fill) {
        (rect.x0 as f32, rect.y0 as f32)
    } else {
        (
            rect.x0 as f32 + (box_w - drawn_w) * pos_x,
            rect.y0 as f32 + (box_h - drawn_h) * pos_y,
        )
    };
    Some(KurboRect::new(
        (offset_x + bbox_x * scale_x) as f64,
        (offset_y + bbox_y * scale_y) as f64,
        (offset_x + (bbox_x + bbox_w) * scale_x) as f64,
        (offset_y + (bbox_y + bbox_h) * scale_y) as f64,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolved_node(id: &str, tag: &str, content: Option<&str>) -> ResolvedNode {
        let node: j2v_types::Node =
            serde_json::from_str(&format!(r#"{{"tag": "{tag}"}}"#)).unwrap();
        let mut node = node;
        node.content = content.map(|s| s.to_string());
        ResolvedNode {
            id: Some(id.to_string()),
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    #[test]
    fn test_parse_all_subtarget_variants() {
        // Whole (with and without leading #).
        assert_eq!(
            parse_target_selector("#card"),
            TargetSelector {
                node_id: "card".into(),
                sub: SubTarget::Whole
            }
        );
        assert_eq!(
            parse_target_selector("card"),
            TargetSelector {
                node_id: "card".into(),
                sub: SubTarget::Whole
            }
        );
        // Line.
        assert_eq!(
            parse_target_selector("#code:line(4)"),
            TargetSelector {
                node_id: "code".into(),
                sub: SubTarget::Line(4)
            }
        );
        assert_eq!(
            parse_target_selector("code:line(4)"),
            TargetSelector {
                node_id: "code".into(),
                sub: SubTarget::Line(4)
            }
        );
        // Lines.
        assert_eq!(
            parse_target_selector("#code:lines(4..6)"),
            TargetSelector {
                node_id: "code".into(),
                sub: SubTarget::Lines(4, 6)
            }
        );
        assert_eq!(
            parse_target_selector("code:lines(4..6)"),
            TargetSelector {
                node_id: "code".into(),
                sub: SubTarget::Lines(4, 6)
            }
        );
        // Text.
        assert_eq!(
            parse_target_selector("#copy:text(\"0.48ms\")"),
            TargetSelector {
                node_id: "copy".into(),
                sub: SubTarget::Text("0.48ms".into())
            }
        );
        assert_eq!(
            parse_target_selector("copy:text(\"0.48ms\")"),
            TargetSelector {
                node_id: "copy".into(),
                sub: SubTarget::Text("0.48ms".into())
            }
        );
        // Row.
        assert_eq!(
            parse_target_selector("#tbl:row(2)"),
            TargetSelector {
                node_id: "tbl".into(),
                sub: SubTarget::Row(2)
            }
        );
        assert_eq!(
            parse_target_selector("tbl:row(2)"),
            TargetSelector {
                node_id: "tbl".into(),
                sub: SubTarget::Row(2)
            }
        );
        // Cell.
        assert_eq!(
            parse_target_selector("#tbl:cell(2,1)"),
            TargetSelector {
                node_id: "tbl".into(),
                sub: SubTarget::Cell(2, 1)
            }
        );
        assert_eq!(
            parse_target_selector("tbl:cell(2,1)"),
            TargetSelector {
                node_id: "tbl".into(),
                sub: SubTarget::Cell(2, 1)
            }
        );
        // SvgId.
        assert_eq!(
            parse_target_selector("#diagram:#box1"),
            TargetSelector {
                node_id: "diagram".into(),
                sub: SubTarget::SvgId("box1".into())
            }
        );
        assert_eq!(
            parse_target_selector("diagram:#box1"),
            TargetSelector {
                node_id: "diagram".into(),
                sub: SubTarget::SvgId("box1".into())
            }
        );
    }

    #[test]
    fn test_resolve_code_lines_step_by_line_height() {
        let node = resolved_node("code", "code", Some("l1\nl2\nl3\nl4"));
        let rect = KurboRect::new(10.0, 20.0, 310.0, 220.0);
        let mut bounds = HashMap::new();
        bounds.insert("code".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r1 = resolve_target_rect("#code:line(1)", &ctx).expect("line 1");
        let r3 = resolve_target_rect("#code:line(3)", &ctx).expect("line 3");
        // Default fontSize 20 -> line_height 31.
        let dy = r3.y0 - r1.y0;
        assert!((dy - 2.0 * 20.0 * 1.55).abs() < 0.5, "dy={dy}");
        assert!((r1.y1 - r1.y0 - 20.0 * 1.55).abs() < 0.5);
    }

    #[test]
    fn test_resolve_text_substring_in_right_half() {
        let node = resolved_node("p", "p", Some("Hello world"));
        let fonts = FontRegistry::new();
        // Tight layout width (mirrors real Taffy content-width bounds): shape
        // once to get the intrinsic width so "world" sits in the right half.
        let probe_params = crate::text::TextRenderParams {
            text: "Hello world",
            font_family: "Google Sans",
            font_size: 16.0,
            font_weight: 400,
            color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            ..Default::default()
        };
        let probe = crate::text::create_paragraph(&probe_params, &fonts, 100_000.0);
        let w = probe.max_intrinsic_width().max(40.0) as f64 + 1.0;
        let rect = KurboRect::new(0.0, 0.0, w, 100.0);
        let mut bounds = HashMap::new();
        bounds.insert("p".to_string(), rect);
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r = resolve_target_rect("#p:text(\"world\")", &ctx).expect("text rect");
        let mid = rect.x0 + rect.width() / 2.0;
        assert!(r.x0 >= mid - 1.0, "x0={} mid={mid} w={w}", r.x0);
        assert!(r.x1 <= rect.x1 + 1.0);
        assert!(r.x1 > r.x0 && r.y1 > r.y0);
    }

    #[test]
    fn test_code_line_text_rect_hugs_text() {
        let node = resolved_node("code", "code", Some("l1\n  longer line here\nl3"));
        let rect = KurboRect::new(0.0, 0.0, 800.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("code".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let full = resolve_target_rect("#code:line(2)", &ctx).expect("line 2");
        let tight = resolve_code_line_text_rect("#code:line(2)", &ctx).expect("tight");
        // Same line span vertically ...
        assert!((tight.y0 - full.y0).abs() < 0.5);
        assert!((tight.y1 - full.y1).abs() < 0.5);
        // ... but hugging the text horizontally, not the full node width.
        assert!(tight.x0 > full.x0 + 10.0, "x0={}", tight.x0);
        assert!(tight.x1 < full.x1 - 100.0, "x1={}", tight.x1);
        assert!(tight.x1 > tight.x0 + 10.0);
        // Non-code targets fall back (None here).
        let p = resolved_node("p", "p", Some("hello"));
        let nodes2: Vec<&ResolvedNode> = vec![&p];
        let ctx2 = TargetResolveContext {
            scene_nodes: &nodes2,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        assert!(resolve_code_line_text_rect("#p:line(1)", &ctx2).is_none());
    }

    #[test]
    fn test_whole_text_node_hugs_content() {
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        // Short single-line text in a wide block hugs the glyphs.
        let node = resolved_node("copy", "p", Some("Hi there"));
        let rect = KurboRect::new(0.0, 0.0, 800.0, 60.0);
        let mut bounds = HashMap::new();
        bounds.insert("copy".to_string(), rect);
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r = resolve_target_rect("#copy", &ctx).expect("tight");
        assert!(r.x0.abs() < 1.0, "x0={}", r.x0);
        assert!(r.x1 < rect.x1 - 200.0, "x1={}", r.x1);
        assert!(r.x1 > r.x0 + 20.0);
        assert!((r.y0 - rect.y0).abs() < 1e-6 && (r.y1 - rect.y1).abs() < 1e-6);
        // Wrapped long text keeps the full block rect.
        let long = "word ".repeat(60);
        let node2 = resolved_node("para", "p", Some(long.trim_end()));
        let rect2 = KurboRect::new(0.0, 0.0, 200.0, 300.0);
        let mut bounds2 = HashMap::new();
        bounds2.insert("para".to_string(), rect2);
        let nodes2: Vec<&ResolvedNode> = vec![&node2];
        let ctx2 = TargetResolveContext {
            scene_nodes: &nodes2,
            abs_bounds: &bounds2,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r2 = resolve_target_rect("#para", &ctx2).expect("wrapped");
        assert!((r2.x1 - r2.x0 - 200.0).abs() < 1.0);
    }

    #[test]
    fn test_whole_text_node_respects_alignment_and_children() {
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        // Centered text stays symmetric around the block center.
        let styled: j2v_types::Node = serde_json::from_str(
            r#"{"tag": "p", "content": "Hi", "style": {"textAlign": "center"}}"#,
        )
        .unwrap();
        let centered = ResolvedNode {
            id: Some("mid".to_string()),
            tag: "p".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: styled,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let rect = KurboRect::new(0.0, 0.0, 800.0, 60.0);
        let mut bounds = HashMap::new();
        bounds.insert("mid".to_string(), rect);
        let nodes: Vec<&ResolvedNode> = vec![&centered];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r = resolve_target_rect("#mid", &ctx).expect("centered");
        assert!(((r.x0 + r.x1) / 2.0 - 400.0).abs() < 2.0);
        assert!(r.x1 - r.x0 < 400.0);
        // A container with element children keeps the full block rect.
        let mut parent = resolved_node("box", "div", Some("hi"));
        parent
            .children
            .push(resolved_node("kid", "span", Some("x")));
        let mut bounds2 = HashMap::new();
        bounds2.insert("box".to_string(), rect);
        let nodes2: Vec<&ResolvedNode> = vec![&parent];
        let ctx2 = TargetResolveContext {
            scene_nodes: &nodes2,
            abs_bounds: &bounds2,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r2 = resolve_target_rect("#box", &ctx2).expect("container");
        assert!((r2.x1 - r2.x0 - 800.0).abs() < 1e-6);
    }

    #[test]
    fn test_whole_code_node_hugs_widest_line() {
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let node = resolved_node("code", "code", Some("a\nlonger line here\nc"));
        let rect = KurboRect::new(0.0, 0.0, 800.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("code".to_string(), rect);
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r = resolve_target_rect("#code", &ctx).expect("code");
        // Gutter (56px for 3 lines @20px) + 14px pad.
        assert!((r.x0 - 70.0).abs() < 2.0, "x0={}", r.x0);
        assert!(r.x1 < 400.0 && r.x1 > r.x0 + 50.0, "x1={}", r.x1);
        assert!((r.y0 - rect.y0).abs() < 1e-6 && (r.y1 - rect.y1).abs() < 1e-6);
    }

    #[test]
    fn test_resolve_code_lines_individually_orders_lines() {
        let node = resolved_node("code", "code", Some("l1\nlonger line here\nl3\nl4"));
        let rect = KurboRect::new(10.0, 20.0, 810.0, 220.0);
        let mut bounds = HashMap::new();
        bounds.insert("code".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let rects = resolve_code_lines_individually("#code:lines(2..4)", &ctx).expect("range");
        assert_eq!(rects.len(), 3);
        assert!(rects[0].y0 < rects[1].y0 && rects[1].y0 < rects[2].y0);
        for r in &rects {
            assert!(r.x1 < rect.x1 - 100.0, "tight x1={}", r.x1);
        }
        // Single line and non-code targets fall back to None.
        assert!(resolve_code_lines_individually("#code:line(2)", &ctx).is_none());
        let p = resolved_node("p", "p", Some("hello"));
        let mut bounds2 = HashMap::new();
        bounds2.insert("p".to_string(), rect);
        let nodes2: Vec<&ResolvedNode> = vec![&p];
        let ctx2 = TargetResolveContext {
            scene_nodes: &nodes2,
            abs_bounds: &bounds2,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        assert!(resolve_code_lines_individually("#p:lines(1..2)", &ctx2).is_none());
    }

    #[test]
    fn test_resolve_svg_id_maps_viewbox_to_node() {
        let svg = r#"<svg viewBox="0 0 200 100" xmlns="http://www.w3.org/2000/svg"><rect id="box1" x="100" y="20" width="50" height="40"/></svg>"#;
        let node = resolved_node("diagram", "svg", Some(svg));
        let rect = KurboRect::new(0.0, 0.0, 400.0, 200.0);
        let mut bounds = HashMap::new();
        bounds.insert("diagram".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&node];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };
        let r = resolve_target_rect("#diagram:#box1", &ctx).expect("svg rect");
        // Contain scale 2: (100,20,50,40) -> (200,40,300,120).
        assert!((r.x0 - 200.0).abs() < 1.5, "x0={}", r.x0);
        assert!((r.y0 - 40.0).abs() < 1.5, "y0={}", r.y0);
        assert!((r.x1 - 300.0).abs() < 1.5, "x1={}", r.x1);
        assert!((r.y1 - 120.0).abs() < 1.5, "y1={}", r.y1);
    }

    #[test]
    fn test_parse_and_resolve_diagram_node_and_edge() {
        assert_eq!(
            parse_target_selector("#arch:api"),
            TargetSelector {
                node_id: "arch".into(),
                sub: SubTarget::DiagramNode("api".into())
            }
        );
        assert_eq!(
            parse_target_selector("#arch:api->db"),
            TargetSelector {
                node_id: "arch".into(),
                sub: SubTarget::DiagramEdge("api".into(), "db".into())
            }
        );

        let mut node: j2v_types::Node = serde_json::from_str(r#"{"tag": "diagram"}"#).unwrap();
        node.attrs = serde_json::from_str(
            r#"{
                "direction": "LR",
                "nodes": [
                    { "id": "client", "label": "Client" },
                    { "id": "api", "label": "API Gateway" },
                    { "id": "db", "label": "Postgres" }
                ],
                "edges": [
                    { "from": "client", "to": "api" },
                    { "from": "api", "to": "db" }
                ]
            }"#,
        )
        .unwrap();
        let resolved = ResolvedNode {
            id: Some("arch".to_string()),
            tag: "diagram".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let rect = KurboRect::new(100.0, 50.0, 1060.0, 590.0);
        let mut bounds = HashMap::new();
        bounds.insert("arch".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&resolved];
        let ctx = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: None,
        };

        let api_rect = resolve_target_rect("#arch:api", &ctx).expect("diagram sub-node api");
        let expected_layout = crate::diagram_node::compute_diagram_layout(
            &resolved.node.attrs,
            skia_safe::Rect::from_wh(rect.width() as f32, rect.height() as f32),
            &fonts,
        );
        let local_api = expected_layout.node_rects["api"];
        assert!((api_rect.x0 - (rect.x0 + local_api.left() as f64)).abs() < 0.1);
        assert!((api_rect.y0 - (rect.y0 + local_api.top() as f64)).abs() < 0.1);

        let edge_rect = resolve_target_rect("#arch:api->db", &ctx).expect("diagram edge api->db");
        assert!(edge_rect.x0 >= rect.x0 && edge_rect.x1 <= rect.x1);
        assert!(edge_rect.width() > 0.0 && edge_rect.height() > 0.0);
    }

    #[test]
    fn test_target_resolver_baked_onframe_time() {
        let svg = r#"<svg viewBox="0 0 100 100" xmlns="http://www.w3.org/2000/svg">
            <rect id="dot" x="0" y="45" width="10" height="10">
                <animate attributeName="x" from="0" to="80" dur="2s" fill="freeze"/>
            </rect>
        </svg>"#;
        let mut node: j2v_types::Node = serde_json::from_str(r#"{"tag": "svg"}"#).unwrap();
        node.content = Some(svg.to_string());
        node.baked_frames = Some(j2v_types::node::BakedNodeFrames {
            start_frame: 0,
            frames: vec![
                j2v_types::node::FrameOverride {
                    attr_patches: HashMap::from([("time".to_string(), serde_json::json!(2.0))]),
                    ..Default::default()
                },
                j2v_types::node::FrameOverride {
                    attr_patches: HashMap::from([("time".to_string(), serde_json::json!(1.0))]),
                    ..Default::default()
                },
            ],
            affects_layout: false,
        });
        let resolved = ResolvedNode {
            id: Some("scrub".to_string()),
            tag: "svg".to_string(),
            resolved_start: 0.0,
            resolved_end: 2.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let rect = KurboRect::new(0.0, 0.0, 100.0, 100.0);
        let mut bounds = HashMap::new();
        bounds.insert("scrub".to_string(), rect);
        let fonts = FontRegistry::new();
        let svgs = SvgCache::new();
        let nodes: Vec<&ResolvedNode> = vec![&resolved];

        let mut lt0 = HashMap::new();
        lt0.insert("scrub".to_string(), 0.0);
        let ctx0 = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: Some(&lt0),
        };
        let r0 = resolve_target_rect("#scrub:#dot", &ctx0).expect("baked t=2");
        assert!((r0.x0 - 80.0).abs() < 0.5, "expected x0=80 at baked time=2, got {}", r0.x0);

        let mut lt1 = HashMap::new();
        lt1.insert("scrub".to_string(), 2.0);
        let ctx1 = TargetResolveContext {
            scene_nodes: &nodes,
            abs_bounds: &bounds,
            font_registry: &fonts,
            svg_cache: &svgs,
            paragraph_cache: None,
            local_times: Some(&lt1),
        };
        let r1 = resolve_target_rect("#scrub:#dot", &ctx1).expect("baked t=1");
        assert!((r1.x0 - 40.0).abs() < 0.5, "expected x0=40 at baked time=1, got {}", r1.x0);
    }
}
