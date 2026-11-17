//! Shader node rendering: compiles and executes custom WebGL / Shadertoy / GLSL fragment shaders
//! within Skia layout boxes with CSS border radius, opacity, and uniforms.

use crate::assets::ImageCache;
use crate::shader_pipeline::{compile_shadertoy_to_sksl, pack_uniform_data, ShaderCache};
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use skia_safe::{
    runtime_effect::ChildPtr, Canvas, ClipOp, Paint, RRect, Rect, SamplingOptions, TileMode,
};
use std::collections::HashMap;

static DEFAULT_SHADER_CACHE: std::sync::OnceLock<ShaderCache> = std::sync::OnceLock::new();

/// Global fallback shader cache.
pub fn default_shader_cache() -> &'static ShaderCache {
    DEFAULT_SHADER_CACHE.get_or_init(ShaderCache::new)
}

/// Measures default dimensions for a `shader` node when style width/height are omitted.
/// Defaults to 400x300 (or explicit style width/height if specified).
pub fn measure_shader_node(node: &ResolvedNode) -> (f32, f32) {
    let mut w = 400.0f32;
    let mut h = 300.0f32;

    if let Some(style) = &node.node.style {
        if let Some(j2v_types::LengthPercentageAuto::Points(width_pts)) = style.width {
            w = width_pts;
        }
        if let Some(j2v_types::LengthPercentageAuto::Points(height_pts)) = style.height {
            h = height_pts;
        }
    }

    (w.max(1.0), h.max(1.0))
}

/// Renders a `shader` node onto the Skia canvas.
pub fn render_shader_node(
    canvas: &Canvas,
    resolved: &ResolvedNode,
    local_rect: Rect,
    active_state: &ActiveNodeState<'_>,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&j2v_types::style::Style>,
    border_radius: f32,
    shader_cache: Option<&ShaderCache>,
    image_cache: &ImageCache,
) {
    let w = local_rect.width();
    let h = local_rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }

    let fallback;
    let cache: &ShaderCache = match shader_cache {
        Some(c) => c,
        None => {
            fallback = default_shader_cache();
            fallback
        }
    };

    // 1. Resolve GLSL source code
    let source_opt = if let Some(glsl_val) = attrs.get("glsl").and_then(|v| v.as_str()) {
        Some(glsl_val.to_string())
    } else if let Some(content) = resolved.node.content.as_deref() {
        if !content.trim().is_empty() {
            Some(content.to_string())
        } else {
            None
        }
    } else if let Some(src_val) = attrs.get("src").and_then(|v| v.as_str()) {
        let base_dir = image_cache.base_dir();
        let path = if let Some(base) = base_dir {
            std::path::Path::new(base).join(src_val)
        } else {
            std::path::PathBuf::from(src_val)
        };
        std::fs::read_to_string(&path).ok()
    } else {
        None
    };

    let glsl = match source_opt {
        Some(s) => s,
        None => return,
    };

    let flip_y = attrs.get("flipY").and_then(|v| v.as_bool()).unwrap_or(true);

    // Extract user uniforms
    let custom_uniforms = attrs.get("uniforms").and_then(|v| v.as_object()).map(|obj| {
        obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect::<HashMap<String, serde_json::Value>>()
    });

    let sksl = compile_shadertoy_to_sksl(&glsl, flip_y, custom_uniforms.as_ref());
    let cache_key = format!("node:{}:fy:{}", sksl, flip_y);

    let effect = match cache.get_or_compile(&cache_key, &sksl) {
        Ok(eff) => eff,
        Err(err) => {
            static WARNED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("Shader compilation failed: {}", err);
            }
            return;
        }
    };

    // 2. Child textures (iChannel0..3)
    let mut children: Vec<ChildPtr> = Vec::new();
    let channels_map = attrs.get("channels").and_then(|v| v.as_object());

    for child in effect.children() {
        let chan_name = child.name();
        let src_val = channels_map
            .and_then(|m| m.get(chan_name))
            .or_else(|| attrs.get(chan_name))
            .and_then(|v| v.as_str());

        let mut bound = false;
        if let Some(src) = src_val {
            if let Ok(img) = image_cache.get_or_load(src) {
                if let Some(shader) = img.to_shader(
                    (TileMode::Repeat, TileMode::Repeat),
                    SamplingOptions::default(),
                    None,
                ) {
                    children.push(ChildPtr::Shader(shader));
                    bound = true;
                }
            }
        }

        if !bound {
            // Provide transparent fallback shader so make_shader doesn't fail
            let fallback_shader = skia_safe::shaders::color(skia_safe::Color::TRANSPARENT);
            children.push(ChildPtr::Shader(fallback_shader));
        }
    }

    // 3. Uniform packing
    let i_resolution = [w, h, 1.0];
    let u_resolution = [w, h];
    let i_time = active_state.local_time as f32;
    let i_time_delta = 1.0f32 / 30.0f32;
    let i_frame = (active_state.local_time * 30.0) as f32;
    let progress = active_state.progress as f32;
    let i_mouse = [w * 0.5, h * 0.5, 0.0, 0.0];

    let named_floats: &[(&str, &[f32])] = &[
        ("iResolution", &i_resolution),
        ("u_resolution", &u_resolution),
        ("iTime", &[i_time]),
        ("u_time", &[i_time]),
        ("iTimeDelta", &[i_time_delta]),
        ("iFrame", &[i_frame]),
        ("progress", &[progress]),
        ("iMouse", &i_mouse),
    ];

    let uniform_data = pack_uniform_data(&effect, named_floats, custom_uniforms.as_ref());

    // 4. Create composite SkShader
    let shader = match effect.make_shader(uniform_data, &children, None) {
        Some(s) => s,
        None => return,
    };

    // 5. Canvas drawing with optional border-radius and opacity
    canvas.save();

    if border_radius > 0.0 {
        let rrect = RRect::new_rect_xy(local_rect, border_radius, border_radius);
        canvas.clip_rrect(rrect, ClipOp::Intersect, true);
    }

    let mut paint = Paint::default();
    paint.set_shader(shader);

    if let Some(opacity) = style.and_then(|s| s.opacity) {
        paint.set_alpha_f(opacity.clamp(0.0, 1.0));
    }

    canvas.draw_rect(local_rect, &paint);
    canvas.restore();
}
