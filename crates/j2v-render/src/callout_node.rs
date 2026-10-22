//! `<callout>` node — target dot + leader line + label bubble.
//!
//! Port of `packages/core/src/nodes/callout.ts`. Attrs (`text`, `x`, `y`,
//! `labelX`, `labelY`, `color`, `lineWidth`, `dotRadius`, `fontSize`) and the
//! auto-anchor behavior (label 110px above the target, flipped below when
//! the target sits within 170px of the top) match the TS node exactly.
//!
//! Coordinate mapping: like the TS node (which subtracts its own
//! `offsetLeft`/`offsetTop` from the scene-px `x`/`y`), this renderer takes
//! the node's scene-absolute origin and converts scene px into local px:
//! `local = scene - abs_origin`. When the origin is unknown (`None`, e.g.
//! in unit tests), `x`/`y` are treated as local coordinates directly. For
//! exact scene-px authoring, size the callout node to the full scene.

use std::collections::HashMap;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect};

use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, TextRenderParams};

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

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

/// Resolved callout geometry in local px: `(target, label_anchor, below)`.
///
/// `below` is true when the label sits under the target (auto-flipped near
/// the top edge, or an explicit `labelY` below the target) — the TS node
/// switches the bubble transform in exactly this case (`ly > ty`).
#[allow(clippy::type_complexity)]
pub fn callout_geometry(
    attrs: &HashMap<String, serde_json::Value>,
    scene_origin: Option<(f32, f32)>,
) -> Option<((f32, f32), (f32, f32), bool)> {
    let x = attr_f64(attrs, "x")? as f32;
    let y = attr_f64(attrs, "y")? as f32;
    attr_str(attrs, "text").filter(|s| !s.is_empty())?;
    let (ox, oy) = scene_origin.unwrap_or((0.0, 0.0));
    let tx = x - ox;
    let ty = y - oy;

    let auto = attr_f64(attrs, "labelX").is_none() && attr_f64(attrs, "labelY").is_none();
    let lx = attr_f64(attrs, "labelX").map(|v| v as f32 - ox).unwrap_or(tx);
    let mut ly = attr_f64(attrs, "labelY")
        .map(|v| v as f32 - oy)
        .unwrap_or(ty - 110.0);
    if auto && ty < 170.0 {
        ly = ty + 110.0;
    }
    let below = ly > ty;
    Some(((tx, ty), (lx, ly), below))
}

fn stroke_paint(color: Color4f, width: f32) -> Paint {
    let mut p = Paint::default();
    p.set_style(PaintStyle::Stroke);
    p.set_stroke_width(width.max(0.5));
    p.set_color4f(color, None);
    p.set_anti_alias(true);
    p
}

fn fill_paint(color: Color4f) -> Paint {
    let mut p = Paint::default();
    p.set_style(PaintStyle::Fill);
    p.set_color4f(color, None);
    p.set_anti_alias(true);
    p
}

/// Renders a `<callout>` node into `rect` (local node space).
/// `scene_origin` is the node's scene-absolute origin used to map the
/// scene-px `x`/`y`/`labelX`/`labelY` attrs into local px (see [`callout_geometry`]).
#[allow(clippy::too_many_arguments)]
pub fn render_callout_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    _active_state: &ActiveNodeState<'_>,
    scene_origin: Option<(f32, f32)>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let Some(((tx, ty), (lx, ly), below)) = callout_geometry(attrs, scene_origin) else {
        return;
    };
    let text = attr_str(attrs, "text").unwrap_or("");
    if text.is_empty() {
        return;
    }

    let color = attr_str(attrs, "color")
        .and_then(parse_color_opt)
        .unwrap_or(Color4f::new(0.22, 0.74, 0.97, 1.0));
    let lw = attr_f64(attrs, "lineWidth").map(|v| v as f32).unwrap_or(2.0).max(0.0);
    let dot = attr_f64(attrs, "dotRadius").map(|v| v as f32).unwrap_or(6.0).max(0.0);

    // 1. Leader line.
    if lw > 0.01 {
        canvas.draw_line(Point::new(lx, ly), Point::new(tx, ty), &stroke_paint(color, lw));
    }

    // 2. Target dot + halo ring (opacity 0.55, like the TS node).
    let ring_color = Color4f::new(color.r, color.g, color.b, color.a * 0.55);
    if dot + 5.0 > 0.0 && lw > 0.01 {
        canvas.draw_circle(
            Point::new(tx, ty),
            dot + 5.0,
            &stroke_paint(ring_color, lw),
        );
    }
    if dot > 0.0 {
        canvas.draw_circle(Point::new(tx, ty), dot, &fill_paint(color));
    }

    // 3. Label bubble. TS: max-width 320px, padding 8px 14px, radius 10px,
    // 1px border in `color`, bg rgba(0,0,0,0.68); horizontally centered on
    // the anchor. Unlike the TS translate(-50%,-130%) positioning (which
    // leaves a 30%-of-height gap), the bubble edge runs exactly through
    // the anchor point so the anchor dot sits ON the border.
    let font_size = style
        .and_then(|s| s.font_size)
        .map(|s| match s {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => p.max(8.0),
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        })
        .unwrap_or_else(|| attr_f64(attrs, "fontSize").map(|v| v as f32).unwrap_or(20.0).max(1.0));
    let font_family = style
        .and_then(|s| s.font_family.as_deref())
        .unwrap_or("Google Sans");
    let text_color = style
        .and_then(|s| s.color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));

    let measure_params = TextRenderParams {
        text,
        font_family,
        font_size,
        font_weight: 500,
        color: text_color,
        text_align: skia_safe::textlayout::TextAlign::Center,
        ..Default::default()
    };
    let probe = create_paragraph(&measure_params, font_registry, 100_000.0);
    let content_w = (probe.max_intrinsic_width() + 8.0).clamp(1.0, 320.0 - 28.0);
    let sized = create_paragraph(&measure_params, font_registry, content_w);
    let bubble_w = content_w + 28.0;
    let bubble_h = sized.height() + 16.0;

    // Bubble edge runs exactly through the anchor point (no gap): above
    // the target the bubble bottom touches the anchor, below it the top.
    let bubble_top = if below { ly } else { ly - bubble_h };
    let bubble_rect = Rect::from_xywh(lx - bubble_w / 2.0, bubble_top, bubble_w, bubble_h);
    let rrect = RRect::new_rect_xy(bubble_rect, 10.0, 10.0);

    let mut bg = Paint::default();
    bg.set_style(PaintStyle::Fill);
    bg.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.68), None);
    bg.set_anti_alias(true);
    canvas.draw_rrect(rrect, &bg);

    let mut border = Paint::default();
    border.set_style(PaintStyle::Stroke);
    border.set_stroke_width(1.0);
    border.set_color4f(color, None);
    border.set_anti_alias(true);
    canvas.draw_rrect(rrect, &border);

    let params = TextRenderParams {
        text,
        font_family,
        font_size,
        font_weight: 500,
        color: text_color,
        text_align: skia_safe::textlayout::TextAlign::Center,
        ..Default::default()
    };
    render_cached_paragraph_or_create(
        canvas,
        Point::new(bubble_rect.left() + 14.0, bubble_rect.top() + 8.0),
        "callout_label",
        &params,
        font_registry,
        content_w,
        paragraph_cache,
    );

    // 4. Label-anchor dot ON the bubble border (drawn last so the bubble
    // never covers it).
    canvas.draw_circle(Point::new(lx, ly), 3.0, &fill_paint(color));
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

    fn resolved_node() -> j2v_timeline::types::ResolvedNode {
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "callout"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "callout".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node,
            children: vec![],
        }
    }

    fn render_pixels(
        w: i32,
        h: i32,
        attrs_map: &HashMap<String, serde_json::Value>,
        origin: Option<(f32, f32)>,
    ) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let fonts = FontRegistry::new();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.2,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_callout_node(
            canvas,
            Rect::from_xywh(0.0, 0.0, w as f32, h as f32),
            attrs_map,
            None,
            &st,
            origin,
            &fonts,
            None,
        );
        read_rgba(&mut surface)
    }

    #[test]
    fn test_geometry_auto_anchor_above() {
        let a = attrs(&[
            ("text", serde_json::json!("peak")),
            ("x", serde_json::json!(400.0)),
            ("y", serde_json::json!(300.0)),
        ]);
        let ((tx, ty), (lx, ly), below) = callout_geometry(&a, None).unwrap();
        assert_eq!((tx, ty), (400.0, 300.0));
        assert_eq!((lx, ly), (400.0, 190.0));
        assert!(!below);
    }

    #[test]
    fn test_geometry_flips_below_near_top() {
        let a = attrs(&[
            ("text", serde_json::json!("peak")),
            ("x", serde_json::json!(400.0)),
            ("y", serde_json::json!(100.0)),
        ]);
        let (_, (_, ly), below) = callout_geometry(&a, None).unwrap();
        assert_eq!(ly, 210.0);
        assert!(below);
    }

    #[test]
    fn test_geometry_explicit_anchor_and_scene_offset() {
        let a = attrs(&[
            ("text", serde_json::json!("peak")),
            ("x", serde_json::json!(400.0)),
            ("y", serde_json::json!(300.0)),
            ("labelX", serde_json::json!(100.0)),
            ("labelY", serde_json::json!(500.0)),
        ]);
        // Scene origin subtraction mirrors root.offsetLeft/offsetTop.
        let ((tx, ty), (lx, ly), below) = callout_geometry(&a, Some((50.0, 20.0))).unwrap();
        assert_eq!((tx, ty), (350.0, 280.0));
        assert_eq!((lx, ly), (50.0, 480.0));
        assert!(below);
    }

    #[test]
    fn test_geometry_rejects_missing_fields() {
        assert!(callout_geometry(&attrs(&[("x", serde_json::json!(1.0))]), None).is_none());
        assert!(callout_geometry(
            &attrs(&[
                ("x", serde_json::json!(1.0)),
                ("y", serde_json::json!(2.0)),
                ("text", serde_json::json!("")),
            ]),
            None
        )
        .is_none());
    }

    #[test]
    fn test_render_draws_and_is_deterministic() {
        let a = attrs(&[
            ("text", serde_json::json!("Revenue peak")),
            ("x", serde_json::json!(300.0)),
            ("y", serde_json::json!(320.0)),
            ("color", serde_json::json!("#38bdf8")),
        ]);
        let first = render_pixels(640, 480, &a, None);
        assert!(first.iter().any(|&v| v > 0), "callout must draw something");
        let second = render_pixels(640, 480, &a, None);
        assert_eq!(first, second);
    }

    #[test]
    fn test_render_below_flip_draws() {
        let a = attrs(&[
            ("text", serde_json::json!("Top edge")),
            ("x", serde_json::json!(300.0)),
            ("y", serde_json::json!(80.0)),
        ]);
        let px = render_pixels(640, 480, &a, None);
        assert!(px.iter().any(|&v| v > 0));
    }

    #[test]
    fn test_anchor_dot_sits_on_bubble_border_no_gap() {
        // Anchor auto (300,210) for target (300,320): the bubble bottom
        // edge must run through the anchor (no 30%-height gap) with the
        // dot drawn on top of the border.
        let a = attrs(&[
            ("text", serde_json::json!("Gapless")),
            ("x", serde_json::json!(300.0)),
            ("y", serde_json::json!(320.0)),
            ("color", serde_json::json!("#38bdf8")),
        ]);
        let px = render_pixels(640, 480, &a, None);
        let at = |x: i32, y: i32| {
            let i = ((y * 640 + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2], px[i + 3]]
        };
        // Anchor dot itself: accent color, opaque.
        let dot = at(300, 210);
        assert!(
            dot[0] < 100 && dot[1] > 150 && dot[2] > 200 && dot[3] > 200,
            "anchor dot must be accent-colored, got {dot:?}"
        );
        // Just above the anchor: bubble interior (dark bg), not a gap.
        let inside = at(300, 200);
        assert!(
            inside[3] > 100 && inside[0] < 40 && inside[1] < 40 && inside[2] < 40,
            "bubble must touch the anchor (no gap), got {inside:?}"
        );
    }

    #[test]
    fn test_missing_target_is_noop() {
        let a = attrs(&[("text", serde_json::json!("No target"))]);
        let px = render_pixels(200, 200, &a, None);
        assert!(px.iter().all(|&v| v == 0));
    }
}
