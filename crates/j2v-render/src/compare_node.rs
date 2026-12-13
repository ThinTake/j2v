//! `<compare>` node — before/after wipe with divider, handle and labels.
//!
//! Port of `packages/core/src/nodes/compare.ts`. The node takes exactly
//! two children (`[before, after]`). The after layer fills the compare
//! box; the before layer fills the same box but is clipped to its side of
//! the divider (`position` fraction of width/height, `direction`
//! `horizontal`/`vertical`). A divider line, a 34px handle with chevrons
//! and optional corner pills (`beforeLabel`/`afterLabel`) complete the
//! chrome. Set `"showHandle": false` (plus `"dividerWidth": 0` and no
//! labels) for a perfectly clean wipe edge over text/code layers.
//!
//! Like the TS node (whose layers are `position:absolute; inset:0`), both
//! children render **full-bleed** into the compare box regardless of their
//! flex layout — size inner content explicitly. `attrs.position` is
//! animatable through the standard `animations` on `attrs.position`
//! pipeline, which the painter resolves before dispatch.

use std::collections::HashMap;

use j2v_types::values::Color as J2vColor;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, PathBuilder, Point, RRect, Rect};

use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, TextRenderParams};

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

/// Boolean attr (`showHandle`): JSON bool, `"true"`/`"false"` strings, or
/// `1`/`0` numbers. Defaults to `def` when absent or unparseable.
fn attr_bool(attrs: &HashMap<String, serde_json::Value>, key: &str, def: bool) -> bool {
    match attrs.get(key) {
        Some(serde_json::Value::Bool(b)) => *b,
        Some(serde_json::Value::Number(n)) => n.as_f64().map(|v| v != 0.0).unwrap_or(def),
        Some(serde_json::Value::String(s)) => match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" | "on" => true,
            "false" | "0" | "no" | "off" => false,
            _ => def,
        },
        _ => def,
    }
}

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

/// Divider position 0..1 (default 0.5), clamped like the TS node.
pub fn compare_position(attrs: &HashMap<String, serde_json::Value>) -> f32 {
    attr_f64(attrs, "position")
        .map(|v| v.clamp(0.0, 1.0) as f32)
        .unwrap_or(0.5)
}

pub fn compare_vertical(attrs: &HashMap<String, serde_json::Value>) -> bool {
    attr_str(attrs, "direction") == Some("vertical")
}

/// Seam gutter half-width in px: each layer insets this far from the
/// divider so display glyphs are never sliced mid-stroke at rest frames.
/// Default 8.0; set `"gutter": 0` for a hard edge-to-edge wipe.
pub fn compare_gutter(attrs: &HashMap<String, serde_json::Value>) -> f32 {
    attr_f64(attrs, "gutter")
        .map(|v| (v as f32).max(0.0))
        .unwrap_or(8.0)
}

fn fill_paint(color: Color4f) -> Paint {
    let mut p = Paint::default();
    p.set_style(PaintStyle::Fill);
    p.set_color4f(color, None);
    p.set_anti_alias(true);
    p
}

/// Draws a filled triangle (handle chevron).
fn triangle(canvas: &Canvas, a: Point, b: Point, c: Point, color: Color4f) {
    let mut builder = PathBuilder::new();
    builder.move_to(a);
    builder.line_to(b);
    builder.line_to(c);
    builder.close();
    canvas.draw_path(&builder.detach(), &fill_paint(color));
}

fn draw_label_pill(
    canvas: &Canvas,
    text: &str,
    right_aligned: bool,
    rect_w: f32,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    cache_key: &str,
) {
    let params = TextRenderParams {
        text,
        font_family: "Google Sans",
        font_size: 15.0,
        font_weight: 700,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        // Centered so the wrap slack spreads evenly and pill padding stays
        // symmetric (the TS pill sizes itself around the text via padding).
        text_align: skia_safe::textlayout::TextAlign::Center,
        ..Default::default()
    };
    let probe = create_paragraph(&params, font_registry, 100_000.0);
    let content_w = (probe.max_intrinsic_width() + 8.0).max(1.0);
    let sized = create_paragraph(&params, font_registry, content_w);
    let pill_w = (content_w + 24.0).max(32.0);
    let pill_h = sized.height() + 8.0;
    let x = if right_aligned {
        rect_w - 12.0 - pill_w
    } else {
        12.0
    };
    let pill = Rect::from_xywh(x, 10.0, pill_w, pill_h);
    let mut bg = Paint::default();
    bg.set_style(PaintStyle::Fill);
    bg.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.55), None);
    bg.set_anti_alias(true);
    canvas.draw_rrect(RRect::new_rect_xy(pill, 999.0, 999.0), &bg);
    render_cached_paragraph_or_create(
        canvas,
        Point::new(x + 12.0, 10.0 + 4.0),
        cache_key,
        &params,
        font_registry,
        content_w,
        paragraph_cache,
    );
}

/// Renders divider + handle + labels over an already-composited
/// before/after stack in local `rect` space.
pub fn render_compare_chrome(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let pos = compare_position(attrs);
    let vertical = compare_vertical(attrs);
    let color = attr_str(attrs, "dividerColor")
        .and_then(parse_color_opt)
        .unwrap_or(Color4f::new(1.0, 1.0, 1.0, 1.0));
    let lw = attr_f64(attrs, "dividerWidth")
        .map(|v| v as f32)
        .unwrap_or(3.0)
        .max(0.0);
    // The 34px handle disc sits on top of content at the divider position.
    // For text/code comparisons that must stay fully legible, set
    // `"showHandle": false` (optionally with `"dividerWidth": 0` and no
    // labels for a perfectly clean wipe edge).
    let show_handle = attr_bool(attrs, "showHandle", true);
    let ink = Color4f::new(0.05, 0.05, 0.05, 1.0);

    if vertical {
        let y = h * pos;
        if lw > 0.01 {
            canvas.draw_rect(Rect::from_xywh(0.0, y - lw / 2.0, w, lw), &fill_paint(color));
        }
        if show_handle {
            let (hx, hy) = (w / 2.0, y);
            canvas.draw_circle(Point::new(hx, hy), 17.0, &fill_paint(color));
            // ▴ ▾ chevrons.
            triangle(
                canvas,
                Point::new(hx - 7.0, hy - 3.0),
                Point::new(hx + 7.0, hy - 3.0),
                Point::new(hx, hy - 10.0),
                ink,
            );
            triangle(
                canvas,
                Point::new(hx - 7.0, hy + 3.0),
                Point::new(hx + 7.0, hy + 3.0),
                Point::new(hx, hy + 10.0),
                ink,
            );
        }
    } else {
        let x = w * pos;
        if lw > 0.01 {
            canvas.draw_rect(Rect::from_xywh(x - lw / 2.0, 0.0, lw, h), &fill_paint(color));
        }
        if show_handle {
            let (hx, hy) = (x, h / 2.0);
            canvas.draw_circle(Point::new(hx, hy), 17.0, &fill_paint(color));
            // ◂ ▸ chevrons (the TS handle glyph).
            triangle(
                canvas,
                Point::new(hx - 3.0, hy - 7.0),
                Point::new(hx - 3.0, hy + 7.0),
                Point::new(hx - 10.0, hy),
                ink,
            );
            triangle(
                canvas,
                Point::new(hx + 3.0, hy - 7.0),
                Point::new(hx + 3.0, hy + 7.0),
                Point::new(hx + 10.0, hy),
                ink,
            );
        }
    }

    if let Some(label) = attr_str(attrs, "beforeLabel").filter(|s| !s.is_empty()) {
        draw_label_pill(canvas, label, false, w, font_registry, paragraph_cache, "compare_before_tag");
    }
    if let Some(label) = attr_str(attrs, "afterLabel").filter(|s| !s.is_empty()) {
        draw_label_pill(canvas, label, true, w, font_registry, paragraph_cache, "compare_after_tag");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    fn read_rgba(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let (w, h) = (surface.width(), surface.height());
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row_bytes = (w * 4) as usize;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        assert!(surface.read_pixels(&info, &mut buf, row_bytes, (0, 0)));
        buf
    }

    /// Builds a `<compare>` with two solid-color children and paints it
    /// through the real `paint_node` dispatch (exercises layer compositing).
    fn render_compare_pixels(
        w: i32,
        h: i32,
        compare_attrs: HashMap<String, serde_json::Value>,
    ) -> Vec<u8> {
        use j2v_timeline::query::ActiveNodeState;

        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let fonts = crate::fonts::FontRegistry::new();
        let images = crate::ImageCache::new();
        let videos = crate::VideoCache::new();
        let lotties = crate::LottieCache::new();
        let svgs = crate::SvgCache::new();
        let qrs = crate::QrMatrixCache::new();

        let solid_child = |hex: (f32, f32, f32)| j2v_types::Node {
            tag: "div".to_string(),
            style: Some(j2v_types::style::Style {
                background_color: Some(j2v_types::values::Color::new(hex.0, hex.1, hex.2, 1.0)),
                ..Default::default()
            }),
            ..Default::default()
        };
        let node = j2v_types::Node {
            tag: "compare".to_string(),
            attrs: compare_attrs,
            children: vec![solid_child((0.9, 0.15, 0.15)), solid_child((0.15, 0.4, 0.95))],
            ..Default::default()
        };
        let before = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: node.children[0].clone(),
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let after = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "div".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: node.children[1].clone(),
            children: vec![],
            resolved_attr_times: Default::default(),
        };
        let resolved = j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "compare".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![before, after],
            resolved_attr_times: Default::default(),
        };
        let root_state = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let before_state = ActiveNodeState {
            node: &resolved.children[0],
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let after_state = ActiveNodeState {
            node: &resolved.children[1],
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let mut map = std::collections::HashMap::new();
        map.insert(crate::layout_bridge::get_node_key(&resolved.children[0]), &before_state);
        map.insert(crate::layout_bridge::get_node_key(&resolved.children[1]), &after_state);
        let empty_layout = crate::layout_bridge::ComputedSceneLayout {
            root_bounds: kurbo::Rect::new(0.0, 0.0, w as f64, h as f64),
            node_bounds: std::collections::HashMap::new(),
            abs_node_bounds: std::collections::HashMap::new(),
            inline_runs: std::collections::HashMap::new(),
            inline_block_bounds: std::collections::HashMap::new(),
        };
        // Seed abs bounds so scene-px mapping has a defined origin.
        let mut layout = empty_layout;
        layout.abs_node_bounds.insert(
            crate::layout_bridge::get_node_key(&resolved),
            kurbo::Rect::new(0.0, 0.0, w as f64, h as f64),
        );
        crate::painter::paint_node(
            canvas,
            &resolved,
            &root_state,
            kurbo::Rect::new(0.0, 0.0, w as f64, h as f64),
            Some(&layout),
            Some(&map),
            &fonts,
            &images,
            &videos,
            &lotties,
            &svgs,
            &qrs,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
        read_rgba(&mut surface)
    }

    fn px_at(buf: &[u8], w: i32, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    #[test]
    fn test_position_clamp_and_default() {
        assert_eq!(compare_position(&attrs(&[])), 0.5);
        assert_eq!(compare_position(&attrs(&[("position", serde_json::json!(0.25))])), 0.25);
        assert_eq!(compare_position(&attrs(&[("position", serde_json::json!(2.0))])), 1.0);
        assert_eq!(compare_position(&attrs(&[("position", serde_json::json!(-1.0))])), 0.0);
        assert!(!compare_vertical(&attrs(&[])));
        assert!(compare_vertical(&attrs(&[("direction", serde_json::json!("vertical"))])));
    }

    #[test]
    fn test_before_left_after_right_at_midpoint() {
        let px = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(0.5))]));
        // Left of divider (x=50, away from handle/labels) = before red.
        let left = px_at(&px, 200, 50, 50);
        assert!(left[0] > 180 && left[1] < 80 && left[2] < 80, "left={:?}", left);
        // Right of divider (x=150) = after blue.
        let right = px_at(&px, 200, 150, 50);
        assert!(right[2] > 180 && right[0] < 80, "right={:?}", right);
    }

    #[test]
    fn test_extremes_show_single_layer() {
        // pos=0 → before clipped away, all after (blue).
        let px0 = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(0.0))]));
        let mid0 = px_at(&px0, 200, 100, 80);
        assert!(mid0[2] > 180, "pos=0 mid={:?}", mid0);
        // pos=1 → all before (red).
        let px1 = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(1.0))]));
        let mid1 = px_at(&px1, 200, 100, 80);
        assert!(mid1[0] > 180 && mid1[2] < 80, "pos=1 mid={:?}", mid1);
    }

    #[test]
    fn test_show_handle_false_leaves_wipe_edge_clean() {
        assert!(attr_bool(&attrs(&[]), "showHandle", true));
        assert!(!attr_bool(
            &attrs(&[("showHandle", serde_json::json!(false))]),
            "showHandle",
            true
        ));
        assert!(!attr_bool(
            &attrs(&[("showHandle", serde_json::json!("false"))]),
            "showHandle",
            true
        ));

        // Default chrome: the 34px handle disc covers the divider midpoint.
        let with = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(0.5))]));
        let center_with = px_at(&with, 200, 100, 50);
        assert!(
            center_with[0] > 200 && center_with[1] > 200 && center_with[2] > 200,
            "center_with={:?}",
            center_with
        );
        // Opt-out: no handle disc, no divider line, no gutter channel → the
        // midpoint shows a layer instead of chrome/background (clean edge
        // for text/code comparisons).
        let without = render_compare_pixels(
            200,
            100,
            attrs(&[
                ("position", serde_json::json!(0.5)),
                ("showHandle", serde_json::json!(false)),
                ("dividerWidth", serde_json::json!(0)),
                ("gutter", serde_json::json!(0)),
            ]),
        );
        let center_without = px_at(&without, 200, 100, 50);
        let is_layer = (center_without[0] > 180 && center_without[1] < 80)
            || (center_without[2] > 180 && center_without[0] < 80);
        assert!(is_layer, "center_without={:?}", center_without);
    }

    #[test]
    fn test_vertical_wipe_and_labels_draw() {
        let px = render_compare_pixels(
            200,
            200,
            attrs(&[
                ("direction", serde_json::json!("vertical")),
                ("position", serde_json::json!(0.5)),
                ("beforeLabel", serde_json::json!("BEFORE")),
                ("afterLabel", serde_json::json!("AFTER")),
                ("dividerColor", serde_json::json!("#38bdf8")),
            ]),
        );
        // Above divider = before red; below = after blue.
        let top = px_at(&px, 200, 100, 40);
        assert!(top[0] > 180, "top={:?}", top);
        let bottom = px_at(&px, 200, 100, 160);
        assert!(bottom[2] > 180, "bottom={:?}", bottom);
        assert!(px.iter().any(|&v| v > 0));
        // Deterministic.
        let again = render_compare_pixels(
            200,
            200,
            attrs(&[
                ("direction", serde_json::json!("vertical")),
                ("position", serde_json::json!(0.5)),
                ("beforeLabel", serde_json::json!("BEFORE")),
                ("afterLabel", serde_json::json!("AFTER")),
                ("dividerColor", serde_json::json!("#38bdf8")),
            ]),
        );
        assert_eq!(px, again);
    }

    #[test]
    fn test_gutter_default_and_override() {
        assert_eq!(compare_gutter(&attrs(&[])), 8.0);
        assert_eq!(
            compare_gutter(&attrs(&[("gutter", serde_json::json!(0))])),
            0.0
        );
        assert_eq!(
            compare_gutter(&attrs(&[("gutter", serde_json::json!(14))])),
            14.0
        );
        // Negative gutters clamp to a hard edge-to-edge wipe.
        assert_eq!(
            compare_gutter(&attrs(&[("gutter", serde_json::json!(-5))])),
            0.0
        );
    }

    #[test]
    fn test_seam_gutter_keeps_channel_clear() {
        // pos=0.5 on 200x100: divider chrome covers x∈[98.5,101.5] plus the
        // 34px handle disc around y=50. Sample y=90 (below the disc): the
        // ±8px gutter channel must show the (transparent) box background,
        // not sliced layer content.
        let px = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(0.5))]));
        let left_edge = px_at(&px, 200, 94, 90);
        assert_eq!(left_edge[3], 0, "left_edge={:?}", left_edge);
        let right_edge = px_at(&px, 200, 106, 90);
        assert_eq!(right_edge[3], 0, "right_edge={:?}", right_edge);
        // Layers still fill outside the channel.
        let left = px_at(&px, 200, 50, 90);
        assert!(left[0] > 180 && left[1] < 80, "left={:?}", left);
        let right = px_at(&px, 200, 150, 90);
        assert!(right[2] > 180 && right[0] < 80, "right={:?}", right);
    }

    #[test]
    fn test_gutter_zero_restores_hard_edge() {
        let px = render_compare_pixels(
            200,
            100,
            attrs(&[
                ("position", serde_json::json!(0.5)),
                ("gutter", serde_json::json!(0)),
            ]),
        );
        // No channel: content reaches the divider on both sides.
        let left = px_at(&px, 200, 94, 90);
        assert!(left[0] > 180 && left[1] < 80, "left={:?}", left);
        let right = px_at(&px, 200, 106, 90);
        assert!(right[2] > 180 && right[0] < 80, "right={:?}", right);
    }

    #[test]
    fn test_gutter_collapses_at_edges() {
        // pos=0 → full after layer, no background sliver.
        let px0 = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(0.0))]));
        let edge0 = px_at(&px0, 200, 4, 90);
        assert!(edge0[2] > 180, "pos=0 edge={:?}", edge0);
        // pos=1 → full before layer, no background sliver.
        let px1 = render_compare_pixels(200, 100, attrs(&[("position", serde_json::json!(1.0))]));
        let edge1 = px_at(&px1, 200, 195, 90);
        assert!(edge1[0] > 180 && edge1[2] < 80, "pos=1 edge={:?}", edge1);
    }
}
