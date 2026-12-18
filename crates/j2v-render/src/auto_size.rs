//! Auto width/height measurement for engine-rendered leaf nodes.
//!
//! Nodes like `<rich-code>`, `<counter>`, `<progress>`, `<ticker>`,
//! `<waveform>`, `<captions>`, `<svg>` and `<shape>` historically collapsed to
//! `0x0` (or a hardcoded fallback like `600x350`) when the author omitted
//! explicit `style.width` / `style.height`. The helpers here compute a
//! content-driven natural size so `layout_bridge` can fill it in during
//! Taffy's measure pass, while explicit author dimensions always win (they
//! arrive as `known_dims` and are returned untouched).

use std::collections::HashMap;

use j2v_timeline::types::ResolvedNode;

use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, TextRenderParams};

// ---------------------------------------------------------------------------
// Small attr/style helpers (mirrors the per-node renderers)
// ---------------------------------------------------------------------------

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| {
        if let Some(n) = v.as_f64() {
            Some(n)
        } else if let Some(s) = v.as_str() {
            s.trim().parse::<f64>().ok()
        } else {
            None
        }
    })
}

fn attr_bool(attrs: &HashMap<String, serde_json::Value>, key: &str, default: bool) -> bool {
    attrs.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn style_font_size(
    style: Option<&j2v_types::style::Style>,
    known_h: Option<f32>,
    default: f32,
) -> f32 {
    style
        .and_then(|s| s.font_size.clone())
        .map(|s| match s {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => {
                known_h.map(|h| (h * p).max(8.0)).unwrap_or(default)
            }
            j2v_types::values::LengthPercentage::Calc(c) => {
                known_h.map(|h| c.evaluate(h).max(8.0)).unwrap_or(default)
            }
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        })
        .unwrap_or(default)
}

fn style_font_weight(style: Option<&j2v_types::style::Style>, default: u16) -> u16 {
    style
        .and_then(|s| s.font_weight)
        .map(|x| x.to_u16())
        .unwrap_or(default)
}

fn style_font_family<'a>(style: Option<&'a j2v_types::style::Style>, default: &'a str) -> &'a str {
    style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or(default)
}

// ---------------------------------------------------------------------------
// rich-code
// ---------------------------------------------------------------------------

const CODE_HEADER_H: f32 = 44.0;
const CODE_PAD_TOP: f32 = 16.0;
const CODE_PAD_BOTTOM: f32 = 10.0;
const CODE_GUTTER_PAD: f32 = 14.0;
const CODE_RIGHT_PAD: f32 = 16.0;
/// Noto Sans Mono mean advance, matching `gutter_width_for`'s 0.62 comment.
const MONO_ADVANCE: f32 = 0.62;

fn rich_code_sources(node: &ResolvedNode) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(c) = node.node.content.as_deref() {
        if !c.trim().is_empty() {
            out.push(c.to_string());
        }
    }
    if let Some(code) = node.node.attrs.get("code").and_then(|v| v.as_str()) {
        if !code.trim().is_empty() {
            out.push(code.to_string());
        }
    }
    if let Some(arr) = node.node.attrs.get("codeSteps").and_then(|v| v.as_array()) {
        for v in arr {
            if let Some(s) = v.as_str() {
                if !s.trim().is_empty() {
                    out.push(s.to_string());
                }
            }
        }
    }
    out
}

/// Widest clean line (chars) and line count across every code source, with
/// inline directives stripped so measurement matches paint.
fn rich_code_stats(node: &ResolvedNode) -> (usize, usize) {
    let sources = rich_code_sources(node);
    if sources.is_empty() {
        return (1, 10);
    }
    let mut max_lines = 1usize;
    let mut max_chars = 1usize;
    for src in &sources {
        let normalized = src.replace('\t', "    ").replace("\r\n", "\n");
        let processed = crate::code_node::preprocess_code(&normalized);
        let lines: Vec<&str> = processed.clean_code.lines().collect();
        max_lines = max_lines.max(lines.len().max(1));
        for line in lines {
            max_chars = max_chars.max(line.chars().count().max(1));
        }
    }
    (max_lines, max_chars)
}

fn rich_code_chrome(
    node: &ResolvedNode,
    total_lines: usize,
) -> (f32, f32, f32, bool, crate::code_node::CodeFitMode, f32) {
    let attrs = &node.node.attrs;
    let style = node.node.style.as_ref();
    let font_size = attr_f64(attrs, "fontSize")
        .map(|f| f as f32)
        .unwrap_or_else(|| style_font_size(style, None, 20.0))
        .max(1.0);
    let show_line_numbers = attr_bool(attrs, "showLineNumbers", true);
    let show_frame = attr_bool(attrs, "showFrame", false);
    let fit_mode = crate::code_node::resolve_code_fit_mode(attrs);
    let wrap = attrs
        .get("wrap")
        .and_then(|v| v.as_bool())
        .unwrap_or(fit_mode == crate::code_node::CodeFitMode::None);
    let line_height_mult =
        crate::code_node::resolve_code_line_height_mult(attrs, style, font_size);
    let gutter_w = if show_line_numbers {
        crate::code_node::gutter_width_for(total_lines, font_size)
    } else {
        20.0
    };
    let header_h = if show_frame { CODE_HEADER_H } else { 0.0 };
    (
        font_size,
        gutter_w,
        header_h,
        wrap,
        fit_mode,
        line_height_mult,
    )
}

/// Natural (unconstrained) rich-code size.
pub fn rich_code_natural_size(node: &ResolvedNode) -> (f32, f32) {
    let (total_lines, max_chars) = rich_code_stats(node);
    let (font_size, gutter_w, header_h, _, _, line_height_mult) =
        rich_code_chrome(node, total_lines);
    let line_height = font_size * line_height_mult;
    let widest_px = max_chars as f32 * font_size * MONO_ADVANCE;
    let w = gutter_w + CODE_GUTTER_PAD + widest_px + CODE_RIGHT_PAD;
    let h = total_lines as f32 * line_height + header_h + CODE_PAD_TOP + CODE_PAD_BOTTOM;
    (
        w.max(80.0),
        h.max(line_height + CODE_PAD_TOP + CODE_PAD_BOTTOM),
    )
}

pub fn measure_rich_code(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
    avail_w: Option<f32>,
    avail_h: Option<f32>,
) -> (f32, f32) {
    let (total_lines, max_chars) = rich_code_stats(node);
    let (base_font_size, gutter_w, header_h, wrap, fit_mode, line_height_mult) =
        rich_code_chrome(node, total_lines);
    let auto_fit = fit_mode != crate::code_node::CodeFitMode::None;
    let chrome_w = gutter_w + CODE_GUTTER_PAD + CODE_RIGHT_PAD;
    let chrome_h = header_h + CODE_PAD_TOP + CODE_PAD_BOTTOM;
    let base_advance = base_font_size * MONO_ADVANCE;

    // Width: shrink-to-fit the widest line when wrapping/auto-fitting, else
    // natural width (paint scrolls/clips the overflow).
    let natural_w = chrome_w + max_chars as f32 * base_advance;
    let w = match known_w {
        Some(k) => k,
        None => match avail_w {
            Some(a) if wrap || auto_fit => natural_w.min(a).max((chrome_w + 40.0).min(a)),
            Some(_) => natural_w,
            None => natural_w,
        },
    };

    let content_w = (w - chrome_w).max(40.0);
    let widest_px_base = max_chars as f32 * base_advance;
    let font_size = if auto_fit {
        let min_fs = attr_f64(&node.node.attrs, "minFontSize")
            .map(|f| f as f32)
            .unwrap_or(8.0)
            .clamp(4.0, base_font_size);
        let mut fs = if widest_px_base > content_w && widest_px_base > 0.0 {
            base_font_size * (content_w / widest_px_base)
        } else {
            base_font_size
        };
        if fit_mode == crate::code_node::CodeFitMode::Contain {
            if let Some(h_limit) = known_h.or(avail_h) {
                let body_h = (h_limit - chrome_h).max(1.0);
                let rows = total_lines.max(1) as f32;
                let max_fs_h = body_h / (rows * line_height_mult);
                fs = fs.min(max_fs_h);
            }
        }
        fs.clamp(min_fs, base_font_size)
    } else {
        base_font_size
    };
    let line_height = font_size * line_height_mult;
    let advance = font_size * MONO_ADVANCE;

    // Height: when wrapping inside a constrained width, long lines occupy
    // extra visual rows.
    let h = match known_h {
        Some(k) => k,
        None => {
            let rows = if wrap {
                // Re-estimate wrapping using the widest line; per-line detail
                // is unnecessary for a layout hint and keeps this O(1).
                let widest_px = max_chars as f32 * advance;
                let wraps_per_line = (widest_px / content_w).ceil().max(1.0);
                // Use the average: total lines scaled by the worst-case wrap.
                // This matches paint for uniform code and stays bounded.
                (total_lines as f32 * wraps_per_line).ceil()
            } else {
                total_lines as f32
            };
            let natural_h = rows * line_height + chrome_h;
            match avail_h {
                // Viewport behavior: long files scroll inside the parent
                // instead of overflowing the scene (paint already handles
                // scroll offsets via scrollFrom/scrollTo/startLine).
                Some(a) => natural_h.min(a).max(line_height + chrome_h),
                None => natural_h,
            }
        }
    };
    (w.max(1.0), h.max(1.0))
}

// ---------------------------------------------------------------------------
// counter
// ---------------------------------------------------------------------------

fn counter_candidates(node: &ResolvedNode) -> Vec<String> {
    let attrs = &node.node.attrs;
    let mut values: Vec<f64> = Vec::new();
    let from = attr_f64(attrs, "from").unwrap_or(0.0);
    let to = attr_f64(attrs, "to").unwrap_or(100.0);
    values.push(from);
    values.push(to);
    if let Some(arr) = attrs.get("keyframes").and_then(|v| v.as_array()) {
        for k in arr {
            if let Some(n) = k.get("value").and_then(|v| v.as_f64()) {
                values.push(n);
            }
        }
    }
    let mut out: Vec<String> = values
        .iter()
        .map(|v| crate::counter_node::format_counter_number(*v, attrs))
        .filter(|s| !s.is_empty())
        .collect();
    // Digit-variance probe: with proportional fonts "88"/"99" can be wider
    // than "100", so widen every candidate's 0-7 digits to 8 (8/9 are the
    // widest digits). The transformed string keeps prefix, separators and
    // suffix, giving a cheap upper bound without re-running the formatter.
    let probes: Vec<String> = out
        .iter()
        .map(|s| {
            s.chars()
                .map(|c| match c {
                    '0'..='7' => '8',
                    _ => c,
                })
                .collect()
        })
        .collect();
    out.extend(probes);
    if out.is_empty() {
        out.push("0".to_string());
    }
    out
}

fn shape_single_line(
    text: &str,
    font_family: &str,
    font_size: f32,
    font_weight: u16,
    fonts: &FontRegistry,
) -> (f32, f32) {
    let params = TextRenderParams {
        text,
        font_family,
        font_size,
        font_weight,
        ..Default::default()
    };
    let para = create_paragraph(&params, fonts, 100_000.0);
    (
        para.max_intrinsic_width().ceil().max(1.0),
        para.height().ceil().max(1.0),
    )
}

pub fn counter_natural_size(node: &ResolvedNode, fonts: &FontRegistry) -> (f32, f32) {
    let style = node.node.style.as_ref();
    let font_size = style_font_size(style, None, 32.0).max(1.0);
    let font_weight = style_font_weight(style, 700);
    let font_family = style_font_family(style, "Google Sans").to_string();
    let mut w = 1.0f32;
    let mut h = (font_size * 1.2).ceil();
    for text in counter_candidates(node) {
        let (tw, th) = shape_single_line(&text, &font_family, font_size, font_weight, fonts);
        w = w.max(tw);
        h = h.max(th);
    }
    (w, h)
}

pub fn measure_counter(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
    fonts: &FontRegistry,
) -> (f32, f32) {
    let (nw, nh) = counter_natural_size(node, fonts);
    // Single-line number: never wrap/clamp to the parent, or mid-count
    // values would clip. Overflow is preferable and matches text-leaf
    // behavior for unbreakable content.
    (
        known_w.unwrap_or(nw).max(1.0),
        known_h.unwrap_or(nh).max(1.0),
    )
}

// ---------------------------------------------------------------------------
// progress
// ---------------------------------------------------------------------------

pub fn measure_progress(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
    avail_w: Option<f32>,
    avail_h: Option<f32>,
) -> (f32, f32) {
    let mode = attr_str(&node.node.attrs, "mode").unwrap_or("linear");
    if mode == "circular" || mode == "radial" {
        if let (Some(w), Some(h)) = (known_w, known_h) {
            return (w.max(1.0), h.max(1.0));
        }
        let base = known_w.or(known_h).unwrap_or(120.0).max(1.0);
        // Clamp the ring to the parent so it never overflows the scene.
        let clamp = |v: f32, avail: Option<f32>| match avail {
            Some(a) => v.min(a).max(1.0),
            None => v,
        };
        let w = known_w.unwrap_or_else(|| clamp(base, avail_w).min(avail_h.unwrap_or(base)));
        let h = known_h.unwrap_or_else(|| clamp(base, avail_h).min(avail_w.unwrap_or(base)));
        return (w.max(1.0), h.max(1.0));
    }
    // Linear / segmented: block behavior — fill the offered width.
    let w = match known_w {
        Some(k) => k,
        None => match avail_w {
            Some(a) => a.max(1.0),
            None => 300.0,
        },
    };
    let thickness = attr_f64(&node.node.attrs, "thickness").map(|v| v as f32);
    let h = match known_h {
        Some(k) => k,
        None => thickness.unwrap_or(20.0).max(1.0),
    };
    let _ = avail_h;
    (w.max(1.0), h.max(1.0))
}

// ---------------------------------------------------------------------------
// ticker
// ---------------------------------------------------------------------------

pub fn measure_ticker(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
    avail_w: Option<f32>,
) -> (f32, f32) {
    let style = node.node.style.as_ref();
    let font_size = style_font_size(style, known_h, 24.0).max(1.0);
    let w = match known_w {
        Some(k) => k,
        // A belt is meant to cross its container; without a definite offer
        // fall back to a neutral strip instead of MaxContent infinity.
        None => match avail_w {
            Some(a) => a.max(1.0),
            None => 800.0,
        },
    };
    let h = match known_h {
        Some(k) => k,
        None => (font_size * 1.5).ceil().max(1.0),
    };
    (w.max(1.0), h.max(1.0))
}

// ---------------------------------------------------------------------------
// waveform / captions
// ---------------------------------------------------------------------------

pub fn measure_waveform(
    known_w: Option<f32>,
    known_h: Option<f32>,
    avail_w: Option<f32>,
) -> (f32, f32) {
    let w = match known_w {
        Some(k) => k,
        None => match avail_w {
            Some(a) => a.max(1.0),
            None => 600.0,
        },
    };
    (w.max(1.0), known_h.unwrap_or(120.0).max(1.0))
}

pub fn measure_captions(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
    avail_w: Option<f32>,
) -> (f32, f32) {
    let style = node.node.style.as_ref();
    let font_size = style_font_size(style, known_h, 24.0).max(1.0);
    let max_lines = attr_f64(&node.node.attrs, "maxLines")
        .map(|v| v as usize)
        .unwrap_or(2)
        .clamp(1, 10) as f32;
    let w = match known_w {
        Some(k) => k,
        None => match avail_w {
            Some(a) => a.max(1.0),
            None => 760.0,
        },
    };
    let h = match known_h {
        Some(k) => k,
        // Pill = rows * (fontSize*1.3) + 16px padding, 8px gaps (see
        // captions_node render: pill height + gap stacking).
        None => (max_lines * (font_size * 1.3 + 16.0) + (max_lines - 1.0) * 8.0).ceil(),
    };
    (w.max(1.0), h.max(1.0))
}

// ---------------------------------------------------------------------------
// svg / shape
// ---------------------------------------------------------------------------

fn parse_svg_size_inline(svg_text: &str) -> Option<(f32, f32)> {
    let tree = crate::svg::parse_svg_str(svg_text).ok()?;
    let w = tree.size().width();
    let h = tree.size().height();
    if w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0 {
        Some((w, h))
    } else {
        None
    }
}

pub fn svg_natural_size(node: &ResolvedNode) -> Option<(f32, f32)> {
    if let Some(content) = node.node.content.as_deref() {
        if let Some(sz) = parse_svg_size_inline(content) {
            return Some(sz);
        }
    }
    if let Some(src) = node.node.attrs.get("src").and_then(|v| v.as_str()) {
        let t = src.trim();
        // Inline markup in `src` (the painter treats `<...` as inline).
        if t.starts_with('<') {
            if let Some(sz) = parse_svg_size_inline(t) {
                return Some(sz);
            }
        }
        // Data URIs are decodable without filesystem access.
        if t.starts_with("data:") {
            if let Ok(bytes) = j2v_types::data_uri::decode(t) {
                if let Ok(s) = std::str::from_utf8(&bytes) {
                    if let Some(sz) = parse_svg_size_inline(s) {
                        return Some(sz);
                    }
                }
            }
        }
    }
    None
}

pub fn measure_svg(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
    avail_w: Option<f32>,
    avail_h: Option<f32>,
) -> (f32, f32) {
    const FALLBACK: (f32, f32) = (400.0, 300.0);
    let (iw, ih) = svg_natural_size(node).unwrap_or(FALLBACK);
    let aspect = iw / ih.max(1.0);
    let (mut w, mut h) = match (known_w, known_h) {
        (Some(w), Some(h)) => (w, h),
        (Some(w), None) => (w, (w / aspect).max(1.0)),
        (None, Some(h)) => ((h * aspect).max(1.0), h),
        (None, None) => {
            // Shrink-to-fit the parent while preserving aspect ratio.
            let mut w = iw;
            let mut h = ih;
            if let Some(a) = avail_w {
                if w > a {
                    w = a.max(1.0);
                    h = (w / aspect).max(1.0);
                }
            }
            if let Some(a) = avail_h {
                if h > a {
                    h = a.max(1.0);
                    w = (h * aspect).max(1.0);
                }
            }
            (w, h)
        }
    };
    if !w.is_finite() || w <= 0.0 {
        w = FALLBACK.0;
    }
    if !h.is_finite() || h <= 0.0 {
        h = FALLBACK.1;
    }
    (w, h)
}

pub fn measure_shape(known_w: Option<f32>, known_h: Option<f32>) -> (f32, f32) {
    (
        known_w.unwrap_or(100.0).max(1.0),
        known_h.unwrap_or(100.0).max(1.0),
    )
}

pub fn icon_natural_size(node: &ResolvedNode) -> (f32, f32) {
    crate::icon_node::icon_natural_size(&node.node.attrs, node.node.style.as_ref())
}

pub fn measure_icon(
    node: &ResolvedNode,
    known_w: Option<f32>,
    known_h: Option<f32>,
) -> (f32, f32) {
    let (nw, nh) = icon_natural_size(node);
    match (known_w, known_h) {
        (Some(w), Some(h)) => (w.max(1.0), h.max(1.0)),
        (Some(w), None) => (w.max(1.0), nh.max(1.0)),
        (None, Some(h)) => (nw.max(1.0), h.max(1.0)),
        (None, None) => (nw.max(1.0), nh.max(1.0)),
    }
}

// ---------------------------------------------------------------------------
// Dispatch + table-cell helpers
// ---------------------------------------------------------------------------

/// Natural size for table-cell layout (`None` = not an auto-sized tag).
pub fn table_natural_size(node: &ResolvedNode, fonts: &FontRegistry) -> Option<(f32, f32)> {
    match node.tag.to_ascii_lowercase().as_str() {
        "rich-code" => Some(rich_code_natural_size(node)),
        "counter" => Some(counter_natural_size(node, fonts)),
        "progress" => {
            let mode = attr_str(&node.node.attrs, "mode").unwrap_or("linear");
            if mode == "circular" || mode == "radial" {
                let d = attr_f64(&node.node.attrs, "thickness").map(|v| v as f32);
                Some((d.unwrap_or(120.0), d.unwrap_or(120.0)))
            } else {
                Some((
                    300.0,
                    attr_f64(&node.node.attrs, "thickness")
                        .map(|v| v as f32)
                        .unwrap_or(20.0),
                ))
            }
        }
        "ticker" => {
            let style = node.node.style.as_ref();
            let fs = style_font_size(style, None, 24.0);
            Some((800.0, (fs * 1.5).ceil()))
        }
        "waveform" => Some((600.0, 120.0)),
        "captions" => {
            let style = node.node.style.as_ref();
            let fs = style_font_size(style, None, 24.0);
            let ml = attr_f64(&node.node.attrs, "maxLines")
                .map(|v| v as usize)
                .unwrap_or(2)
                .clamp(1, 10) as f32;
            Some((760.0, (ml * (fs * 1.3 + 16.0) + (ml - 1.0) * 8.0).ceil()))
        }
        "svg" => svg_natural_size(node).or(Some((400.0, 300.0))),
        "shape" => Some((100.0, 100.0)),
        "icon" => Some(icon_natural_size(node)),
        "shader" => Some((400.0, 300.0)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node_with(
        tag: &str,
        content: Option<&str>,
        attrs: &[(&str, serde_json::Value)],
    ) -> ResolvedNode {
        let attrs_map: HashMap<String, serde_json::Value> = attrs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect();
        ResolvedNode {
            id: None,
            tag: tag.to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: tag.to_string(),
                attrs: attrs_map,
                content: content.map(|s| s.to_string()),
                ..Default::default()
            },
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    #[test]
    fn rich_code_grows_and_shrinks_with_content() {
        let small = node_with("rich-code", Some("fn a() {}\n"), &[]);
        let (w, h) = rich_code_natural_size(&small);
        assert!(
            w > 80.0 && w < 600.0,
            "small snippet narrower than old 600px cap: {w}"
        );
        // 1 line at 20px mono: 1*31 + 26 chrome = ~57px.
        assert!(h < 350.0, "small snippet shorter than old 350px cap: {h}");

        let big_src = (0..40)
            .map(|i| format!("let x{i} = {i};"))
            .collect::<Vec<_>>()
            .join("\n");
        let big = node_with("rich-code", Some(&big_src), &[]);
        let (big_w, big_h) = rich_code_natural_size(&big);
        assert!(
            big_h > 350.0,
            "40 lines must exceed the old 350px cap: {big_h}"
        );

        // Wrapping shrinks width to the offer and grows rows.
        // Shrink-to-fit: width never exceeds the offer, but stays natural
        // when content is narrower (here natural ~247px < 300px offer).
        let (ww, wh) = measure_rich_code(&big, None, None, Some(300.0), Some(1080.0));
        assert!((ww - big_w.min(300.0)).abs() < 1.0, "{ww} vs natural {big_w}");
        assert!(wh > big_h.min(1080.0) * 0.5, "{wh}");

        // Explicit dims always win.
        let (ew, eh) = measure_rich_code(&big, Some(1000.0), Some(500.0), Some(300.0), Some(300.0));
        assert_eq!((ew, eh), (1000.0, 500.0));
    }

    #[test]
    fn progress_ticker_waveform_captions_fill_and_fallback() {
        let n = node_with("progress", None, &[]);
        assert_eq!(
            measure_progress(&n, None, None, Some(800.0), None),
            (800.0, 20.0)
        );
        assert_eq!(measure_progress(&n, None, None, None, None), (300.0, 20.0));

        let ring = node_with("progress", None, &[("mode", serde_json::json!("circular"))]);
        assert_eq!(
            measure_progress(&ring, None, None, None, None),
            (120.0, 120.0)
        );

        let t = node_with("ticker", None, &[]);
        assert_eq!(measure_ticker(&t, None, None, Some(1280.0)), (1280.0, 36.0));
        assert_eq!(measure_ticker(&t, None, None, None), (800.0, 36.0));

        assert_eq!(measure_waveform(None, None, Some(900.0)), (900.0, 120.0));
        assert_eq!(measure_waveform(None, None, None), (600.0, 120.0));

        let c = node_with("captions", None, &[]);
        let (cw, ch) = measure_captions(&c, None, None, Some(760.0));
        assert_eq!(cw, 760.0);
        assert!(ch > 90.0 && ch < 120.0, "{ch}");
    }

    #[test]
    fn svg_uses_intrinsic_size_and_keeps_aspect() {
        let svg = "<svg viewBox='0 0 100 100' xmlns='http://www.w3.org/2000/svg'><circle cx='50' cy='50' r='40'/></svg>";
        let n = node_with("svg", Some(svg), &[]);
        let natural = svg_natural_size(&n).expect("inline svg parses");
        assert!((natural.0 - natural.1).abs() < 2.0, "{natural:?}");
        // Shrink-to-fit a narrow parent preserves aspect.
        let (w, h) = measure_svg(&n, None, None, Some(50.0), None);
        assert!(w <= 50.0 + 1.0, "{w}");
        assert!((w - h).abs() < 2.0, "{w} {h}");
        // Explicit width derives height from aspect.
        let (w2, h2) = measure_svg(&n, Some(200.0), None, None, None);
        assert!((w2 - 200.0).abs() < 1.0);
        assert!((w2 - h2).abs() < 4.0, "{w2} {h2}");
    }

    #[test]
    fn counter_never_collapses_and_covers_endpoints() {
        let fonts = FontRegistry::new();
        let n = node_with(
            "counter",
            None,
            &[
                ("from", serde_json::json!(0)),
                ("to", serde_json::json!(500)),
                ("prefix", serde_json::json!("$")),
            ],
        );
        let (w, h) = measure_counter(&n, None, None, &fonts);
        assert!(w > 10.0, "{w}");
        assert!(h > 10.0, "{h}");
        // Explicit dims still win.
        assert_eq!(
            measure_counter(&n, Some(900.0), Some(100.0), &fonts),
            (900.0, 100.0)
        );
    }

    #[test]
    fn rich_code_auto_size_shares_fit_mode_and_line_height() {
        let long = "let x = \"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\";\nlet y = 2;\nlet z = 3;\nlet w = 4;";

        let fit_true = node_with("rich-code", Some(long), &[("fit", serde_json::json!(true))]);
        let (w_fit, _) = measure_rich_code(&fit_true, None, None, Some(280.0), Some(400.0));
        assert!(w_fit <= 280.0 + 0.5, "fit:true must constrain width: {w_fit}");

        let fit_str = node_with("rich-code", Some(long), &[("fit", serde_json::json!("true"))]);
        assert_eq!(
            measure_rich_code(&fit_str, None, None, Some(280.0), Some(400.0)),
            measure_rich_code(&fit_true, None, None, Some(280.0), Some(400.0))
        );

        let fit_none = node_with(
            "rich-code",
            Some(long),
            &[("fit", serde_json::json!("none")), ("autoFit", serde_json::json!(true))],
        );
        let (_, _, _, wrap_none, mode_none, _) = rich_code_chrome(&fit_none, 4);
        assert_eq!(mode_none, crate::code_node::CodeFitMode::None);
        assert!(wrap_none, "fit:\"none\" must restore default wrap=true");

        let lh_attr = node_with(
            "rich-code",
            Some("a\nb"),
            &[("lineHeight", serde_json::json!(2.0))],
        );
        let (_, h_lh2) = rich_code_natural_size(&lh_attr);
        let lh_def = node_with("rich-code", Some("a\nb"), &[]);
        let (_, h_def) = rich_code_natural_size(&lh_def);
        assert!(h_lh2 > h_def, "lineHeight:2.0 ({h_lh2}) must exceed default 1.55 ({h_def})");

        let mut lh_style_node = node_with("rich-code", Some("a\nb"), &[]);
        lh_style_node.node.style = Some(j2v_types::style::Style {
            line_height: Some(j2v_types::values::LengthPercentage::Points(40.0)),
            ..Default::default()
        });
        let (_, h_style_px) = rich_code_natural_size(&lh_style_node);
        assert!(
            (h_style_px - h_lh2).abs() < 0.5,
            "40px style.lineHeight at 20px fontSize must match 2.0 mult ({h_style_px} vs {h_lh2})"
        );
    }
}
