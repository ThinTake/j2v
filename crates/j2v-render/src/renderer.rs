use j2v_timeline::types::ResolvedProject;
use skia_safe::{BlendMode, Color4f, Paint};

use crate::assets::ImageCache;
use crate::context::RenderContext;
use crate::fonts::FontRegistry;
use crate::layout_bridge::compute_scene_layout;
use crate::lottie_node::LottieCache;
use crate::painter::paint_node;
use crate::svg::SvgCache;
use crate::video::VideoCache;

pub fn render_project_frame(
    project: &ResolvedProject,
    time: f64,
    ctx: &mut RenderContext,
    font_registry: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
) {
    let canvas = ctx.surface.canvas();
    canvas.clear(skia_safe::Color::TRANSPARENT);

    let frame_state = project.get_frame_state(time);

    for active_scene in &frame_state.active_scenes {
        let scene_rect = skia_safe::Rect::from_wh(project.width as f32, project.height as f32);
        let has_scene_alpha = active_scene.transition_alpha < 0.999;
        if has_scene_alpha {
            canvas.save_layer_alpha(
                scene_rect,
                ((active_scene.transition_alpha * 255.0).round() as u32).min(255),
            );
        }

        // 1. Draw scene background if declared
        if let Some(ref bg_str) = active_scene.scene.background {
            if let Some(grad) = crate::gradient::parse_gradient(bg_str) {
                if let Some(shader) = crate::gradient::create_gradient_shader(&grad, scene_rect) {
                    let mut bg_paint = Paint::default();
                    bg_paint.set_shader(shader);
                    bg_paint.set_dither(true);
                    bg_paint.set_anti_alias(true);
                    canvas.draw_rect(scene_rect, &bg_paint);
                }
            } else {
                let bg_color = j2v_types::values::Color::from_hex(bg_str)
                    .or_else(|| j2v_types::values::Color::from_rgb_str(bg_str))
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
                    .unwrap_or(Color4f::new(0.0, 0.0, 0.0, 1.0));

                canvas.draw_color(bg_color, BlendMode::SrcOver);
            }
        }

        // 2. Compute scene layout via Taffy and text measurement bridge
        let scene_nodes: Vec<&_> = active_scene.scene.nodes.iter().collect();
        let layout = compute_scene_layout(
            &scene_nodes,
            project.width as f32,
            project.height as f32,
            font_registry,
        );

        let active_map: std::collections::HashMap<String, &j2v_timeline::query::ActiveNodeState<'_>> = active_scene
            .active_nodes
            .iter()
            .map(|an| (crate::layout_bridge::get_node_key(an.node), an))
            .collect();

        // 3. Paint top-level scene nodes hierarchically
        for root_node in &active_scene.scene.nodes {
            let key = crate::layout_bridge::get_node_key(root_node);
            if let Some(active_state) = active_map.get(&key) {
                if let Some(bounds) = layout.node_bounds.get(&key) {
                    paint_node(
                        canvas,
                        root_node,
                        active_state,
                        *bounds,
                        Some(&layout),
                        Some(&active_map),
                        font_registry,
                        image_cache,
                        video_cache,
                        lottie_cache,
                        svg_cache,
                    );
                }
            }
        }

        if has_scene_alpha {
            canvas.restore();
        }
    }

}
