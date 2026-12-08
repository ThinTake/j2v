//! Shader node rendering: compiles and executes custom WebGL / Shadertoy / GLSL fragment shaders
//! within Skia layout boxes with CSS border radius, opacity, and uniforms.

use crate::assets::ImageCache;
use crate::shader_pipeline::{
    compile_shadertoy_to_sksl_entries, pack_uniform_data_map, ShaderCache,
};
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use skia_safe::{
    runtime_effect::ChildPtr, Canvas, ClipOp, Paint, RRect, Rect, SamplingOptions, TileMode,
};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, RwLock};

struct CachedShaderSource {
    src: Arc<str>,
    len: u64,
    modified: Option<std::time::SystemTime>,
}

static DEFAULT_SHADER_CACHE: OnceLock<ShaderCache> = OnceLock::new();
static SHADER_SOURCE_CACHE: OnceLock<RwLock<HashMap<PathBuf, CachedShaderSource>>> =
    OnceLock::new();

fn load_shader_source_cached(path: &Path) -> Option<Arc<str>> {
    let cache = SHADER_SOURCE_CACHE.get_or_init(|| RwLock::new(HashMap::new()));
    let meta = std::fs::metadata(path).ok()?;
    let len = meta.len();
    let modified = meta.modified().ok();
    if modified.is_some() {
        if let Ok(read) = cache.read() {
            if let Some(entry) = read.get(path) {
                if entry.len == len && entry.modified == modified {
                    return Some(Arc::clone(&entry.src));
                }
            }
        }
    }
    let contents = std::fs::read_to_string(path).ok()?;
    let arc: Arc<str> = Arc::from(contents);
    if let Ok(mut write) = cache.write() {
        if write.len() >= 256 && !write.contains_key(path) {
            write.clear();
        }
        write.insert(
            path.to_path_buf(),
            CachedShaderSource {
                src: Arc::clone(&arc),
                len,
                modified,
            },
        );
    }
    Some(arc)
}

#[inline]
fn uniform_kind_tag(val: &serde_json::Value) -> u8 {
    if val.is_f64() || val.is_i64() {
        1
    } else if let Some(arr) = val.as_array() {
        match arr.len() {
            2 => 2,
            3 => 3,
            4 => 4,
            _ => 0,
        }
    } else if val.is_string() {
        5
    } else {
        0
    }
}

fn compute_shader_cache_key(
    glsl: &str,
    flip_y: bool,
    uniforms_map: Option<&serde_json::Map<String, serde_json::Value>>,
) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    glsl.hash(&mut hasher);
    flip_y.hash(&mut hasher);
    if let Some(map) = uniforms_map {
        let mut tags: Vec<(&str, u8)> = map
            .iter()
            .map(|(k, v)| (k.as_str(), uniform_kind_tag(v)))
            .collect();
        tags.sort_unstable_by(|a, b| a.0.cmp(b.0));
        tags.len().hash(&mut hasher);
        for (name, tag) in tags {
            name.hash(&mut hasher);
            tag.hash(&mut hasher);
        }
    }
    format!("node:{:016x}", hasher.finish())
}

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

    // 1. Resolve GLSL source code without cloning inline strings or re-reading disk files per frame
    let loaded_src: Option<Arc<str>>;
    let glsl: &str = if let Some(glsl_val) = attrs.get("glsl").and_then(|v| v.as_str()) {
        glsl_val
    } else if let Some(content) = resolved.node.content.as_deref() {
        if !content.trim().is_empty() {
            content
        } else {
            return;
        }
    } else if let Some(src_val) = attrs.get("src").and_then(|v| v.as_str()) {
        let base_dir = image_cache.base_dir();
        let path = if let Some(base) = base_dir {
            Path::new(base).join(src_val)
        } else {
            PathBuf::from(src_val)
        };
        loaded_src = load_shader_source_cached(&path);
        match loaded_src.as_deref() {
            Some(s) => s,
            None => return,
        }
    } else {
        return;
    };

    let flip_y = attrs.get("flipY").and_then(|v| v.as_bool()).unwrap_or(true);
    let uniforms_map = attrs.get("uniforms").and_then(|v| v.as_object());
    let cache_key = compute_shader_cache_key(glsl, flip_y, uniforms_map);

    let effect = match cache.get_or_compile_with(&cache_key, || {
        compile_shadertoy_to_sksl_entries(
            glsl,
            flip_y,
            uniforms_map.map(|m| m.iter().map(|(k, v)| (k.as_str(), v))),
        )
    }) {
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

    let uniform_data = pack_uniform_data_map(&effect, named_floats, uniforms_map);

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_shader_source_cached_refreshes_on_file_edit() {
        let dir = std::env::temp_dir().join(format!("j2v_shader_cache_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("test.glsl");

        std::fs::write(&path, "float a() { return 1.0; }").expect("write v1");
        let v1 = load_shader_source_cached(&path).expect("load v1");
        assert!(v1.contains("1.0"));

        std::fs::write(&path, "float a() { return 2.25; } // updated").expect("write v2");
        let v2 = load_shader_source_cached(&path).expect("load v2");
        assert!(v2.contains("2.25"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
