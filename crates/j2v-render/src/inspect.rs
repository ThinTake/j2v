//! Headless Spatial & 3D Inspector Overlay for J2V.
//!
//! Provides visual debugging and AI-agent spatial feedback:
//! - Safe action / title margin guides (5% and 10% dashed SMPTE/EBU safe zones)
//! - Center crosshairs
//! - Active node computed bounding boxes (Taffy flexbox/grid layout coordinates)
//! - Element tag, ID, and dimension badges
//! - 3D coordinate axis gizmos (X=Red, Y=Green, Z=Blue) for 3D elements and transformed nodes
//! - Status HUD with global time, active scene, resolution, and fps

use std::collections::HashMap;

use serde::Serialize;
use skia_safe::{
    Canvas, Color4f, Paint, PaintStyle, PathEffect, Point, RRect, Rect,
    textlayout::TextAlign,
};

use j2v_timeline::types::{ResolvedNode, ResolvedProject};
use crate::fonts::FontRegistry;
use crate::layout_bridge::{get_node_key, SceneLayoutCache};
use crate::svg::SvgCache;
use crate::target::{resolve_target_rect, TargetResolveContext};
use crate::text::{create_paragraph, TextRenderParams};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeInspectInfo {
    pub id: Option<String>,
    pub tag: String,
    pub bounds: [f64; 4], // [x, y, width, height]
    pub is_3d: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameInspectReport {
    pub time: f64,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub active_scene: Option<String>,
    pub nodes: Vec<NodeInspectInfo>,
}

/// Collects spatial bounding boxes and 3D node metadata for the current frame.
pub fn collect_frame_inspect_info(
    project: &ResolvedProject,
    time: f64,
    layout_cache: &SceneLayoutCache,
    font_registry: &FontRegistry,
) -> FrameInspectReport {
    let frame_state = project.get_frame_state(time);
    let mut nodes_info = Vec::new();
    let mut active_scene_name = None;

    for active_scene in &frame_state.active_scenes {
        active_scene_name = Some(active_scene.scene.id.clone());
        let node_refs: Vec<&ResolvedNode> = active_scene.scene.nodes.iter().collect();
        let layout = layout_cache.get_or_compute(
            &active_scene.scene.id,
            &node_refs,
            project.width as f32,
            project.height as f32,
            font_registry,
        );

        for active_node in &active_scene.active_nodes {
            let key = get_node_key(active_node.node);
            if let Some(bounds) = layout.abs_node_bounds.get(&key) {
                let tag = &active_node.node.node.tag;
                let is_3d = tag.eq_ignore_ascii_case("3d")
                    || active_node.node.node.style.as_ref().map_or(false, |s| {
                        s.perspective.is_some() || s.transform.as_deref().map_or(false, |t| t.contains("3d") || t.contains("rotateZ") || t.contains("rotateX") || t.contains("rotateY"))
                    });

                nodes_info.push(NodeInspectInfo {
                    id: active_node.node.node.id.clone(),
                    tag: tag.clone(),
                    bounds: [bounds.x0, bounds.y0, bounds.width(), bounds.height()],
                    is_3d,
                });
            }
        }
    }

    FrameInspectReport {
        time,
        width: project.width,
        height: project.height,
        fps: project.fps,
        active_scene: active_scene_name,
        nodes: nodes_info,
    }
}

/// Draws an inspector overlay onto `canvas` showing safe zones, element bounding
/// boxes, dimension chips, 3D gizmos, and frame metadata HUD.
pub fn render_inspect_overlay(
    canvas: &Canvas,
    project: &ResolvedProject,
    time: f64,
    layout_cache: &SceneLayoutCache,
    font_registry: &FontRegistry,
) {
    let w = project.width as f32;
    let h = project.height as f32;
    let frame_state = project.get_frame_state(time);

    canvas.save();

    // 1. Safe Margins (Action Safe 90% = 5% margin, Title Safe 80% = 10% margin)
    let action_margin_x = w * 0.05;
    let action_margin_y = h * 0.05;
    let title_margin_x = w * 0.10;
    let title_margin_y = h * 0.10;

    let mut action_paint = Paint::default();
    action_paint.set_style(PaintStyle::Stroke);
    action_paint.set_stroke_width(1.0);
    action_paint.set_color4f(Color4f::new(0.96, 0.62, 0.04, 0.7), None); // Amber #f59e0b
    action_paint.set_anti_alias(true);
    if let Some(effect) = PathEffect::dash(&[8.0, 4.0], 0.0) {
        action_paint.set_path_effect(effect);
    }
    let action_rect = Rect::from_ltrb(
        action_margin_x,
        action_margin_y,
        w - action_margin_x,
        h - action_margin_y,
    );
    canvas.draw_rect(action_rect, &action_paint);

    let mut title_paint = Paint::default();
    title_paint.set_style(PaintStyle::Stroke);
    title_paint.set_stroke_width(1.0);
    title_paint.set_color4f(Color4f::new(0.13, 0.77, 0.37, 0.7), None); // Green #22c55e
    title_paint.set_anti_alias(true);
    if let Some(effect) = PathEffect::dash(&[6.0, 4.0], 0.0) {
        title_paint.set_path_effect(effect);
    }
    let title_rect = Rect::from_ltrb(
        title_margin_x,
        title_margin_y,
        w - title_margin_x,
        h - title_margin_y,
    );
    canvas.draw_rect(title_rect, &title_paint);

    // 2. Center Crosshairs
    let mut cross_paint = Paint::default();
    cross_paint.set_style(PaintStyle::Stroke);
    cross_paint.set_stroke_width(1.0);
    cross_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.35), None);
    let cx = w * 0.5;
    let cy = h * 0.5;
    canvas.draw_line(Point::new(cx - 15.0, cy), Point::new(cx + 15.0, cy), &cross_paint);
    canvas.draw_line(Point::new(cx, cy - 15.0), Point::new(cx, cy + 15.0), &cross_paint);

    // 3. Render Node Bounding Boxes, Chips & 3D Gizmos
    let mut chip_bg_paint = Paint::default();
    chip_bg_paint.set_style(PaintStyle::Fill);
    chip_bg_paint.set_color4f(Color4f::new(0.06, 0.09, 0.16, 0.88), None); // Dark Navy #0f172a
    chip_bg_paint.set_anti_alias(true);

    let mut chip_border_paint = Paint::default();
    chip_border_paint.set_style(PaintStyle::Stroke);
    chip_border_paint.set_stroke_width(1.0);
    chip_border_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.8), None); // Sky Blue #38bdf8
    chip_border_paint.set_anti_alias(true);

    let mut node_box_paint = Paint::default();
    node_box_paint.set_style(PaintStyle::Stroke);
    node_box_paint.set_stroke_width(1.5);
    node_box_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.85), None);
    node_box_paint.set_anti_alias(true);

    let mut node_box_3d_paint = Paint::default();
    node_box_3d_paint.set_style(PaintStyle::Stroke);
    node_box_3d_paint.set_stroke_width(2.0);
    node_box_3d_paint.set_color4f(Color4f::new(0.93, 0.28, 0.60, 0.95), None); // Magenta #ec4899
    node_box_3d_paint.set_anti_alias(true);

    for active_scene in &frame_state.active_scenes {
        let node_refs: Vec<&ResolvedNode> = active_scene.scene.nodes.iter().collect();
        let layout = layout_cache.get_or_compute(
            &active_scene.scene.id,
            &node_refs,
            w,
            h,
            font_registry,
        );

        for active_node in &active_scene.active_nodes {
            let key = get_node_key(active_node.node);
            if let Some(bounds) = layout.abs_node_bounds.get(&key) {
                let bw = bounds.width() as f32;
                let bh = bounds.height() as f32;
                if bw <= 1.0 || bh <= 1.0 {
                    continue;
                }
                let bx = bounds.x0 as f32;
                let by = bounds.y0 as f32;
                let box_rect = Rect::from_xywh(bx, by, bw, bh);

                let tag = &active_node.node.node.tag;
                let is_3d = tag.eq_ignore_ascii_case("3d")
                    || active_node.node.node.style.as_ref().map_or(false, |s| {
                        s.perspective.is_some() || s.transform.as_deref().map_or(false, |t| t.contains("3d") || t.contains("rotate"))
                    });

                // Outline
                if is_3d {
                    canvas.draw_rect(box_rect, &node_box_3d_paint);
                } else {
                    canvas.draw_rect(box_rect, &node_box_paint);
                }

                // Tag & dimensions chip
                let label = if let Some(ref id) = active_node.node.node.id {
                    format!("<{}> #{} [{}x{}]", tag, id, bw.round() as i32, bh.round() as i32)
                } else {
                    format!("<{}> [{}x{}]", tag, bw.round() as i32, bh.round() as i32)
                };

                let chip_params = TextRenderParams {
                    text: &label,
                    font_family: "Google Sans",
                    font_size: 10.0,
                    font_weight: 600,
                    color: Color4f::new(1.0, 1.0, 1.0, 1.0),
                    text_align: TextAlign::Left,
                    ..Default::default()
                };

                let para = create_paragraph(&chip_params, font_registry, 400.0);
                let text_w = para.max_intrinsic_width().max(20.0);
                let text_h = para.height().max(12.0);
                let chip_w = text_w + 10.0;
                let chip_h = text_h + 4.0;

                let chip_y = if by >= chip_h + 2.0 { by - chip_h - 2.0 } else { by + 2.0 };
                let chip_rect = RRect::new_rect_xy(Rect::from_xywh(bx, chip_y, chip_w, chip_h), 4.0, 4.0);
                canvas.draw_rrect(chip_rect, &chip_bg_paint);
                canvas.draw_rrect(chip_rect, &chip_border_paint);
                para.paint(canvas, Point::new(bx + 5.0, chip_y + 2.0));

                // 4. 3D Coordinate Axis Gizmo
                if is_3d {
                    let ncx = bx + bw * 0.5;
                    let ncy = by + bh * 0.5;
                    draw_3d_axis_gizmo(canvas, ncx, ncy, font_registry);
                }
            }
        }
    }

    // 4b. Presenter action target overlays (dashed #F97316 + numbered badges).
    render_presenter_action_overlays(canvas, project, time, layout_cache, font_registry);

    // 5. Heads-Up Display (HUD) Chip at Top-Left
    let scene_str = frame_state.active_scenes.first().map_or("none", |s| s.scene.id.as_str());
    let hud_text = format!(
        "J2V INSPECT | T: {:.2}s / {:.2}s | {}x{} @ {}fps | Scene: {}",
        time, project.total_duration, project.width, project.height, project.fps, scene_str
    );
    let hud_params = TextRenderParams {
        text: &hud_text,
        font_family: "Google Sans",
        font_size: 12.0,
        font_weight: 700,
        color: Color4f::new(0.22, 0.74, 0.97, 1.0), // Sky Blue
        text_align: TextAlign::Left,
        ..Default::default()
    };
    let hud_para = create_paragraph(&hud_params, font_registry, 600.0);
    let hud_w = hud_para.max_intrinsic_width() + 24.0;
    let hud_h = hud_para.height() + 8.0;
    let hud_rect = RRect::new_rect_xy(Rect::from_xywh(12.0, 12.0, hud_w, hud_h), 6.0, 6.0);
    canvas.draw_rrect(hud_rect, &chip_bg_paint);
    canvas.draw_rrect(hud_rect, &chip_border_paint);

    // Green indicator dot
    let mut dot_paint = Paint::default();
    dot_paint.set_style(PaintStyle::Fill);
    dot_paint.set_color4f(Color4f::new(0.13, 0.77, 0.37, 1.0), None);
    dot_paint.set_anti_alias(true);
    canvas.draw_circle(Point::new(22.0, 12.0 + hud_h * 0.5), 4.0, &dot_paint);

    hud_para.paint(canvas, Point::new(32.0, 16.0));

    canvas.restore();
}

/// Renders `<presenter>` action target rects for visual QA.
///
/// For every active `presenter` node, each resolved action's target rect is
/// drawn with a dashed `#F97316` outline plus a small numbered badge
/// (`"1: point"`, `"2: circle"`, `"3: trace"`) so agents viewing
/// `--inspect-overlay` PNGs can verify placement in a single frame.
///
/// Pure `f(t)`: deterministic, no mutable state, unresolvable targets are
/// skipped (never panics).
fn render_presenter_action_overlays(
    canvas: &Canvas,
    project: &ResolvedProject,
    time: f64,
    layout_cache: &SceneLayoutCache,
    font_registry: &FontRegistry,
) {
    let w = project.width as f32;
    let h = project.height as f32;
    let frame_state = project.get_frame_state(time);

    let mut outline = Paint::default();
    outline.set_style(PaintStyle::Stroke);
    outline.set_stroke_width(2.0);
    // #F97316 (249, 115, 22).
    outline.set_color4f(Color4f::new(0.976, 0.451, 0.086, 0.95), None);
    outline.set_anti_alias(true);
    if let Some(effect) = PathEffect::dash(&[10.0, 6.0], 0.0) {
        outline.set_path_effect(effect);
    }

    let mut badge_bg = Paint::default();
    badge_bg.set_style(PaintStyle::Fill);
    badge_bg.set_color4f(Color4f::new(0.976, 0.451, 0.086, 0.95), None);
    badge_bg.set_anti_alias(true);

    // Temporary SVG cache for `#svg:#element` sub-targets (inline markup
    // parses on demand; file-backed SVG without a warmed cache skips cleanly).
    let svg_cache = SvgCache::new();

    for active_scene in &frame_state.active_scenes {
        let node_refs: Vec<&ResolvedNode> = active_scene.scene.nodes.iter().collect();
        let layout = layout_cache.get_or_compute(
            &active_scene.scene.id,
            &node_refs,
            w,
            h,
            font_registry,
        );

        // Local times for scrolled `code` targets (mirrors `painter.rs`).
        let mut local_times: HashMap<String, f64> = HashMap::new();
        for st in &active_scene.active_nodes {
            if let Some(id) = st.node.id.as_deref() {
                local_times.insert(id.to_string(), st.local_time);
            }
            let key = get_node_key(st.node);
            local_times.entry(key).or_insert(st.local_time);
        }

        let ctx = TargetResolveContext {
            scene_nodes: &node_refs,
            abs_bounds: &layout.abs_node_bounds,
            font_registry,
            svg_cache: &svg_cache,
            paragraph_cache: None,
            local_times: Some(&local_times),
        };

        for st in &active_scene.active_nodes {
            if !st.node.tag.eq_ignore_ascii_case("presenter") {
                continue;
            }
            let actions = st
                .node
                .node
                .attrs
                .get("actions")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if actions.is_empty() {
                continue;
            }
            let node_tool = st
                .node
                .node
                .attrs
                .get("tool")
                .and_then(|v| v.as_str())
                .unwrap_or("pencil");
            for (idx, act) in actions.iter().enumerate() {
                let verb = act
                    .get("do")
                    .and_then(|v| v.as_str())
                    .unwrap_or("point");
                let verb_lower = verb.trim().to_ascii_lowercase();
                if verb_lower == "rest" {
                    continue;
                }
                let mut rects: Vec<kurbo::Rect> = Vec::new();
                if verb_lower == "connect" {
                    if let Some(from) = act.get("from").and_then(|v| v.as_str()) {
                        if let Some(r) = resolve_target_rect(from, &ctx) {
                            rects.push(r);
                        }
                    }
                    let to_raw = act
                        .get("to")
                        .and_then(|v| v.as_str())
                        .or_else(|| act.get("target").and_then(|v| v.as_str()));
                    if let Some(to) = to_raw {
                        if let Some(r) = resolve_target_rect(to, &ctx) {
                            // Avoid pushing the same rect twice.
                            if rects.iter().all(|e| {
                                (e.x0 - r.x0).abs() > 0.5
                                    || (e.y0 - r.y0).abs() > 0.5
                                    || (e.x1 - r.x1).abs() > 0.5
                                    || (e.y1 - r.y1).abs() > 0.5
                            }) {
                                rects.push(r);
                            }
                        }
                    }
                } else if let Some(target) = act.get("target").and_then(|v| v.as_str()) {
                    if let Some(r) = resolve_target_rect(target, &ctx) {
                        rects.push(r);
                    }
                }
                // Explicit x/y fallback: 32x32 marker so the badge still shows.
                if rects.is_empty() {
                    let x = parse_overlay_coord(act.get("x"), w);
                    let y = parse_overlay_coord(act.get("y"), h);
                    if let (Some(x), Some(y)) = (x, y) {
                        rects.push(kurbo::Rect::new(
                            x as f64 - 16.0,
                            y as f64 - 16.0,
                            x as f64 + 16.0,
                            y as f64 + 16.0,
                        ));
                    }
                }
                if rects.is_empty() {
                    continue;
                }
                let label = if let Some(atool) = act
                    .get("tool")
                    .and_then(|v| v.as_str())
                    .map(|s| s.trim().to_ascii_lowercase())
                    .filter(|s| s != &node_tool.trim().to_ascii_lowercase())
                {
                    format!("{}: {} [{}]", idx + 1, verb_lower, atool)
                } else {
                    format!("{}: {}", idx + 1, verb_lower)
                };
                for r in &rects {
                    let bw = r.width() as f32;
                    let bh = r.height() as f32;
                    if bw <= 0.0 || bh <= 0.0 {
                        continue;
                    }
                    let rect = Rect::from_ltrb(
                        r.x0 as f32,
                        r.y0 as f32,
                        r.x1 as f32,
                        r.y1 as f32,
                    );
                    canvas.draw_rect(rect, &outline);
                    draw_presenter_badge(canvas, rect, &label, font_registry, &badge_bg);
                }
            }
        }
    }
}

fn parse_overlay_coord(v: Option<&serde_json::Value>, base: f32) -> Option<f32> {
    v.and_then(|val| {
        if let Some(n) = val.as_f64() {
            Some(n as f32)
        } else if let Some(s) = val.as_str() {
            let t = s.trim();
            if let Some(p) = t.strip_suffix('%') {
                p.trim().parse::<f32>().ok().map(|pct| base * (pct / 100.0))
            } else {
                t.parse::<f32>().ok()
            }
        } else {
            None
        }
    })
}

fn draw_presenter_badge(
    canvas: &Canvas,
    target: Rect,
    label: &str,
    font_registry: &FontRegistry,
    bg: &Paint,
) {
    let params = TextRenderParams {
        text: label,
        font_family: "Google Sans",
        font_size: 11.0,
        font_weight: 700,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: TextAlign::Left,
        ..Default::default()
    };
    let para = create_paragraph(&params, font_registry, 220.0);
    let text_w = para.max_intrinsic_width().max(20.0);
    let text_h = para.height().max(12.0);
    let chip_w = text_w + 12.0;
    let chip_h = text_h + 6.0;
    // Prefer above the rect; fall back inside when near the top edge.
    let chip_y = if target.top() >= chip_h + 4.0 {
        target.top() - chip_h - 4.0
    } else {
        target.top() + 4.0
    };
    let chip_rect = RRect::new_rect_xy(
        Rect::from_xywh(target.left(), chip_y, chip_w, chip_h),
        4.0,
        4.0,
    );
    canvas.draw_rrect(chip_rect, bg);
    para.paint(canvas, skia_safe::Point::new(target.left() + 6.0, chip_y + 3.0));
}

/// Draws an RGB 3D axis coordinate gizmo centered at `(cx, cy)`.
/// Red = +X (Right), Green = +Y (Down), Blue = +Z (Isometric 45° Depth).
fn draw_3d_axis_gizmo(canvas: &Canvas, cx: f32, cy: f32, font_reg: &FontRegistry) {
    let axis_len = 40.0f32;

    // Origin pivot dot
    let mut origin_paint = Paint::default();
    origin_paint.set_style(PaintStyle::Fill);
    origin_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.9), None);
    origin_paint.set_anti_alias(true);
    canvas.draw_circle(Point::new(cx, cy), 3.0, &origin_paint);

    // 1. Red X-Axis (+X points right)
    let mut x_paint = Paint::default();
    x_paint.set_style(PaintStyle::Stroke);
    x_paint.set_stroke_width(2.5);
    x_paint.set_color4f(Color4f::new(0.94, 0.27, 0.27, 1.0), None); // Red #ef4444
    x_paint.set_anti_alias(true);
    canvas.draw_line(Point::new(cx, cy), Point::new(cx + axis_len, cy), &x_paint);
    draw_axis_label(canvas, "X", cx + axis_len + 4.0, cy - 6.0, Color4f::new(0.94, 0.27, 0.27, 1.0), font_reg);

    // 2. Green Y-Axis (+Y points down)
    let mut y_paint = Paint::default();
    y_paint.set_style(PaintStyle::Stroke);
    y_paint.set_stroke_width(2.5);
    y_paint.set_color4f(Color4f::new(0.13, 0.77, 0.37, 1.0), None); // Green #22c55e
    y_paint.set_anti_alias(true);
    canvas.draw_line(Point::new(cx, cy), Point::new(cx, cy + axis_len), &y_paint);
    draw_axis_label(canvas, "Y", cx - 4.0, cy + axis_len + 2.0, Color4f::new(0.13, 0.77, 0.37, 1.0), font_reg);

    // 3. Blue Z-Axis (+Z points angled toward camera at -135° / isometric projection)
    let mut z_paint = Paint::default();
    z_paint.set_style(PaintStyle::Stroke);
    z_paint.set_stroke_width(2.5);
    z_paint.set_color4f(Color4f::new(0.23, 0.51, 0.96, 1.0), None); // Blue #3b82f6
    z_paint.set_anti_alias(true);
    let z_dx = -axis_len * 0.7071;
    let z_dy = axis_len * 0.7071;
    canvas.draw_line(Point::new(cx, cy), Point::new(cx + z_dx, cy + z_dy), &z_paint);
    draw_axis_label(canvas, "Z", cx + z_dx - 12.0, cy + z_dy, Color4f::new(0.23, 0.51, 0.96, 1.0), font_reg);
}

fn draw_axis_label(canvas: &Canvas, text: &str, x: f32, y: f32, color: Color4f, font_reg: &FontRegistry) {
    let params = TextRenderParams {
        text,
        font_family: "Google Sans",
        font_size: 11.0,
        font_weight: 800,
        color,
        ..Default::default()
    };
    let para = create_paragraph(&params, font_reg, 50.0);
    para.paint(canvas, Point::new(x, y));
}
