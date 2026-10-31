//! `<math>` and `<typst>` node implementation.
//!
//! Compiles math notation via dynamic Typst extension `j2v-math` and renders
//! vector SVG elements directly to Skia canvas via `render_usvg_tree`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, Rect};

use j2v_timeline::types::ResolvedNode;
use j2v_types::style::ObjectFit;

use crate::math_plugin::get_math_plugin;
use crate::svg::render_usvg_tree;

/// Cached compiled SVG math symbol.
#[derive(Debug, Clone)]
pub struct CachedMath {
    pub tree: Arc<usvg::Tree>,
    pub width: f32,
    pub height: f32,
}

/// Cache for compiled math SVGs.
#[derive(Clone, Default)]
pub struct MathCache {
    cache: Arc<Mutex<HashMap<String, Result<Arc<CachedMath>, String>>>>,
}

impl MathCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Retrieve or compile a math formula.
    pub fn get_or_compile(
        &self,
        formula: &str,
        font_size: f32,
        color_rgba: u32,
        display_mode: bool,
    ) -> Result<Arc<CachedMath>, String> {
        let key = format!(
            "{}\u{1}{:.2}\u{1}{:#010x}\u{1}{}",
            formula, font_size, color_rgba, display_mode
        );
        if let Ok(map) = self.cache.lock() {
            if let Some(res) = map.get(&key) {
                return res.clone();
            }
        }

        let compiled = Self::compile_uncached(formula, font_size, color_rgba, display_mode);

        if let Ok(mut map) = self.cache.lock() {
            map.insert(key, compiled.clone());
        }

        compiled
    }

    fn compile_uncached(
        formula: &str,
        font_size: f32,
        color_rgba: u32,
        display_mode: bool,
    ) -> Result<Arc<CachedMath>, String> {
        let plugin = get_math_plugin().map_err(|e| e.to_string())?;
        let (svg_data, width, height) =
            plugin.compile(formula, font_size, color_rgba, display_mode)?;

        let opt = usvg::Options::default();
        let tree = usvg::Tree::from_str(&svg_data, &opt)
            .map_err(|e| format!("usvg parse error: {}", e))?;

        Ok(Arc::new(CachedMath {
            tree: Arc::new(tree),
            width,
            height,
        }))
    }
}

/// Measure intrinsic dimensions of a math node for layout calculation.
pub fn measure_math_node(node: &ResolvedNode) -> (f32, f32) {
    let formula = extract_formula(node);
    if formula.trim().is_empty() {
        return (0.0, 0.0);
    }

    let font_size = extract_font_size(node);
    let display_mode = extract_display_mode(node);

    // Global default color for measurement
    let color_rgba = 0xffffffff;

    static MEASURE_CACHE: std::sync::OnceLock<MathCache> = std::sync::OnceLock::new();
    let cache = MEASURE_CACHE.get_or_init(MathCache::new);

    match cache.get_or_compile(formula, font_size, color_rgba, display_mode) {
        Ok(cached) => (cached.width, cached.height),
        Err(_) => {
            // Sensible fallback estimate if extension is missing or error (ensures visible minimum box)
            let est_w = (font_size * (formula.len() as f32 * 0.55).max(3.0)).max(160.0);
            let est_h = (font_size * 1.5).max(48.0);
            (est_w, est_h)
        }
    }
}

/// Extract formula text from a node.
pub fn extract_formula<'a>(node: &'a ResolvedNode) -> &'a str {
    if let Some(content) = node.node.content.as_deref() {
        if !content.trim().is_empty() {
            return content.trim();
        }
    }
    if let Some(val) = node
        .node
        .attrs
        .get("math")
        .or_else(|| node.node.attrs.get("formula"))
        .or_else(|| node.node.attrs.get("code"))
    {
        if let Some(s) = val.as_str() {
            return s.trim();
        }
    }
    ""
}

/// Extract font size from node style (default 32.0).
pub fn extract_font_size(node: &ResolvedNode) -> f32 {
    node.node
        .style
        .as_ref()
        .and_then(|s| s.font_size)
        .map(|s| match s {
            j2v_types::values::LengthPercentage::Points(p) => p,
            _ => 32.0,
        })
        .unwrap_or(32.0)
}

/// Extract display mode (block vs inline) from node attrs (default true).
pub fn extract_display_mode(node: &ResolvedNode) -> bool {
    node.node
        .attrs
        .get("display")
        .or_else(|| node.node.attrs.get("block"))
        .and_then(|v| v.as_bool())
        .unwrap_or(true)
}

/// Extract color RGBA (u32) from node style (default white #ffffff).
pub fn extract_color_rgba(node: &ResolvedNode) -> u32 {
    let color = node
        .node
        .style
        .as_ref()
        .and_then(|s| s.color)
        .map(|c| {
            let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u32;
            let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u32;
            let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u32;
            let a = (c.a.clamp(0.0, 1.0) * 255.0).round() as u32;
            (r << 24) | (g << 16) | (b << 8) | a
        });
    color.unwrap_or(0xffffffff)
}

/// Render a `<math>` or `<typst>` node.
pub fn render_math_node(
    canvas: &Canvas,
    node: &ResolvedNode,
    local_rect: Rect,
    border_radius: f32,
    math_cache: &MathCache,
) {
    let formula = extract_formula(node);
    if formula.is_empty() {
        return;
    }

    let font_size = extract_font_size(node);
    let display_mode = extract_display_mode(node);
    let color_rgba = extract_color_rgba(node);

    let style = node.node.style.as_ref();
    let fit = style
        .and_then(|s| s.object_fit)
        .unwrap_or(ObjectFit::Contain);

    match math_cache.get_or_compile(formula, font_size, color_rgba, display_mode) {
        Ok(cached) => {
            canvas.save();
            if border_radius > 0.0 {
                let rrect =
                    skia_safe::RRect::new_rect_xy(local_rect, border_radius, border_radius);
                canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
            }
            render_usvg_tree(canvas, &cached.tree, local_rect, fit);
            canvas.restore();
        }
        Err(err) => {
            eprintln!(
                "[j2v] warning: 'math' node '{}' failed to compile formula '{}': {}",
                node.id.as_deref().unwrap_or(""),
                formula,
                err
            );
            render_fallback_card(canvas, formula, local_rect, border_radius);
        }
    }
}

/// Draw a stylized red error card when the Typst math extension is not present or syntax errored.
fn render_fallback_card(canvas: &Canvas, formula: &str, rect: Rect, border_radius: f32) {
    let r = border_radius.max(8.0);
    // Ensure rect has at least minimal visible dimensions so it never collapses to an invisible 0x0 box
    let draw_rect = Rect::from_xywh(
        rect.left(),
        rect.top(),
        rect.width().max(120.0),
        rect.height().max(40.0),
    );
    let rrect = skia_safe::RRect::new_rect_xy(draw_rect, r, r);

    // Styled red error card background
    let mut bg_paint = Paint::default();
    bg_paint.set_style(PaintStyle::Fill);
    bg_paint.set_color4f(Color4f::new(0.22, 0.08, 0.08, 0.92), None);
    canvas.draw_rrect(rrect, &bg_paint);

    // Crisp red border
    let mut stroke_paint = Paint::default();
    stroke_paint.set_style(PaintStyle::Stroke);
    stroke_paint.set_stroke_width(2.0);
    stroke_paint.set_color4f(Color4f::new(0.92, 0.28, 0.28, 0.9), None);
    canvas.draw_rrect(rrect, &stroke_paint);

    // Error symbol icon '⚠' and formula preview
    let font_size = 14.0f32;
    let mut text_paint = Paint::default();
    text_paint.set_color4f(Color4f::new(0.98, 0.85, 0.85, 1.0), None);
    text_paint.set_anti_alias(true);

    let mut font = skia_safe::Font::default();
    font.set_size(font_size);

    let label = if formula.len() > 30 {
        format!("⚠ Typst Math: {}...", &formula[..26])
    } else {
        format!("⚠ Typst Math: {}", formula)
    };

    let cx = draw_rect.left() + 12.0;
    let cy = draw_rect.top() + (draw_rect.height() + font_size * 0.7) / 2.0;
    canvas.draw_str(&label, Point::new(cx, cy), &font, &text_paint);
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_timeline::types::ResolvedNode;
    use skia_safe::surfaces;

    #[test]
    fn test_math_cache_and_measure() {
        let node = ResolvedNode {
            id: Some("eq1".to_string()),
            tag: "math".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "math".to_string(),
                content: Some("$ e^(i pi) + 1 = 0 $".to_string()),
                style: Some(j2v_types::style::Style {
                    font_size: Some(j2v_types::values::LengthPercentage::Points(32.0)),
                    ..Default::default()
                }),
                ..Default::default()
            },
            children: Vec::new(),
        };

        let (w, h) = measure_math_node(&node);
        assert!(w > 0.0, "measured width must be positive");
        assert!(h > 0.0, "measured height must be positive");

        let cache = MathCache::new();
        let mut surface = surfaces::raster_n32_premul((400, 200)).expect("surface");
        let dest = Rect::from_wh(400.0, 200.0);

        render_math_node(surface.canvas(), &node, dest, 0.0, &cache);
    }

    #[test]
    fn test_math_fallback_card_on_syntax_error() {
        let node = ResolvedNode {
            id: Some("err_eq".to_string()),
            tag: "math".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "math".to_string(),
                content: Some("$ unknown_invalid_syntax_symbol_12345 $".to_string()),
                ..Default::default()
            },
            children: Vec::new(),
        };

        let cache = MathCache::new();
        let mut surface = surfaces::raster_n32_premul((400, 200)).expect("surface");
        let dest = Rect::from_wh(400.0, 200.0);

        // Fallback card should draw cleanly without panic
        render_math_node(surface.canvas(), &node, dest, 8.0, &cache);
    }
}
