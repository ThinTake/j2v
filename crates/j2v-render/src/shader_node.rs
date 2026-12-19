//! Shader node rendering: compiles and executes custom WebGL / Shadertoy / GLSL fragment shaders
//! within Skia layout boxes with CSS border radius, opacity, and uniforms.

use crate::assets::ImageCache;
use crate::shader_pipeline::{
    compile_gl_transition_to_sksl, compile_shadertoy_to_sksl_entries,
    get_bundled_gl_transition, pack_uniform_data_map, ShaderCache,
};
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use skia_safe::{
    runtime_effect::ChildPtr, Canvas, ClipOp, Paint, RRect, Rect, SamplingOptions, TileMode,
};
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Per-render collector for runtime shader load and compilation errors
/// (deduplicated, capped at 16 entries).
///
/// Cloning shares the same underlying error list (`Arc<Mutex<Vec<String>>>`),
/// allowing a single collector to be attached to a [`crate::RenderContext`] or
/// shared across parallel frame workers without process-global state.
#[derive(Clone, Default, Debug)]
pub struct ShaderErrorCollector {
    errors: Arc<Mutex<Vec<String>>>,
}

impl ShaderErrorCollector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a runtime shader compilation/load error (deduplicated, capped at 16).
    pub fn record(&self, err: impl Into<String>) {
        let err = err.into();
        let mut guard = self.errors.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() < 16 && !guard.iter().any(|existing| existing == &err) {
            guard.push(err);
        }
    }

    /// Clears any recorded runtime shader compilation/load errors.
    pub fn clear(&self) {
        let mut guard = self.errors.lock().unwrap_or_else(|e| e.into_inner());
        guard.clear();
    }

    /// Drains and returns any shader compilation/load errors recorded during rendering.
    pub fn take(&self) -> Vec<String> {
        let mut guard = self.errors.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut *guard)
    }

    /// Returns a snapshot of recorded errors without draining them.
    pub fn snapshot(&self) -> Vec<String> {
        let guard = self.errors.lock().unwrap_or_else(|e| e.into_inner());
        guard.clone()
    }

    /// Returns `true` if no runtime shader errors have been recorded.
    pub fn is_empty(&self) -> bool {
        let guard = self.errors.lock().unwrap_or_else(|e| e.into_inner());
        guard.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShaderDiagnostic {
    pub path: String,
    pub message: String,
    #[serde(rename = "scene", skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub node_tag: Option<String>,
}

impl ShaderDiagnostic {
    /// Constructs a runtime shader error diagnostic without a static AST path.
    pub fn runtime(message: impl Into<String>) -> Self {
        Self {
            path: String::new(),
            message: message.into(),
            scene_id: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
        }
    }
}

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

/// Project-fps aware shader clock uniforms.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ShaderClockUniforms {
    pub i_time: f32,
    pub i_time_delta: f32,
    pub i_frame: f32,
    pub u_frame: f32,
    pub u_global_time: f32,
    pub u_global_frame: f32,
}

/// Computes Shadertoy-compatible clock uniforms from project fps and the
/// node-local / global timestamps.
pub fn shader_clock_uniforms(local_time: f64, global_time: f64, fps: f32) -> ShaderClockUniforms {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 30.0 };
    let local = if local_time.is_finite() { local_time } else { 0.0 };
    let global = if global_time.is_finite() { global_time } else { 0.0 };
    let local_frame = (local * fps as f64 + 1e-6).floor() as f32;
    let global_frame = (global * fps as f64 + 1e-6).floor() as f32;
    ShaderClockUniforms {
        i_time: local as f32,
        i_time_delta: 1.0 / fps,
        i_frame: local_frame,
        u_frame: local_frame,
        u_global_time: global as f32,
        u_global_frame: global_frame,
    }
}

/// Renders a `shader` node onto the Skia canvas.
#[allow(clippy::too_many_arguments)]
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
    shader_errors: Option<&ShaderErrorCollector>,
    fps: f32,
    global_time: f64,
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
    } else if let Some(content) = resolved
        .node
        .content
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    {
        content
    } else if let Some(src_val) = attrs.get("src").and_then(|v| v.as_str()) {
        let base_dir = image_cache.base_dir().unwrap_or_else(|| Path::new("."));
        let path = match resolve_shader_file_path(src_val, base_dir) {
            Ok(p) => p,
            Err(err) => {
                if let Some(collector) = shader_errors {
                    collector.record(err);
                }
                return;
            }
        };
        loaded_src = load_shader_source_cached(&path);
        match loaded_src.as_deref() {
            Some(s) => s,
            None => {
                if let Some(collector) = shader_errors {
                    collector.record(format!(
                        "Failed to load shader file '{}'",
                        path.display()
                    ));
                }
                return;
            }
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
            if let Some(collector) = shader_errors {
                collector.record(format!("Shader compilation failed: {}", err));
            }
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
    let clock = shader_clock_uniforms(active_state.local_time, global_time, fps);
    let i_time = [clock.i_time];
    let i_time_delta = [clock.i_time_delta];
    let i_frame = [clock.i_frame];
    let u_frame = [clock.u_frame];
    let u_global_time = [clock.u_global_time];
    let u_global_frame = [clock.u_global_frame];
    let progress = [active_state.progress as f32];
    let i_mouse = [w * 0.5, h * 0.5, 0.0, 0.0];

    let named_floats: &[(&str, &[f32])] = &[
        ("iResolution", &i_resolution),
        ("u_resolution", &u_resolution),
        ("iTime", &i_time),
        ("u_time", &i_time),
        ("iTimeDelta", &i_time_delta),
        ("iFrame", &i_frame),
        ("u_frame", &u_frame),
        ("u_global_time", &u_global_time),
        ("u_global_frame", &u_global_frame),
        ("progress", &progress),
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

fn is_dynamic_shader_expr(s: &str) -> bool {
    s.contains("={{") || s.contains("{{")
}

/// Resolves a project-relative shader file `src` strictly contained within `base_dir`.
///
/// Rejects empty/null-containing paths, absolute paths, drive/root prefixes,
/// `..` traversal escaping `base_dir`, and symlinks/junctions pointing outside `base_dir`.
pub fn resolve_shader_file_path(src: &str, base_dir: &Path) -> Result<PathBuf, String> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return Err("Empty shader file path".to_string());
    }
    let effective_base = if base_dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        base_dir
    };
    j2v_types::join_contained(effective_base, trimmed).ok_or_else(|| {
        format!(
            "Shader file path '{}' is outside project base directory '{}'",
            trimmed,
            effective_base.display()
        )
    })
}

fn validate_shader_nodes_in(
    nodes: &[j2v_types::Node],
    prefix: &str,
    scene_id: Option<&str>,
    scene_index: Option<usize>,
    base_dir: &Path,
    out: &mut Vec<ShaderDiagnostic>,
) {
    let cache = default_shader_cache();
    for (idx, node) in nodes.iter().enumerate() {
        let node_ptr = format!("{}/{}", prefix, idx);
        if node.tag == "shader" {
            let loaded_from_disk: Option<String>;
            let source_opt: Option<(&str, &str)> =
                if let Some(g) = node.attrs.get("glsl").and_then(|v| v.as_str()) {
                    Some((g, "attrs/glsl"))
                } else if let Some(c) = node.content.as_deref().filter(|s| !s.trim().is_empty()) {
                    Some((c, "content"))
                } else if let Some(src) = node.attrs.get("src").and_then(|v| v.as_str()) {
                    if is_dynamic_shader_expr(src) {
                        None
                    } else {
                        match resolve_shader_file_path(src, base_dir) {
                            Ok(path) => match std::fs::read_to_string(&path) {
                                Ok(s) => {
                                    loaded_from_disk = Some(s);
                                    loaded_from_disk.as_deref().map(|s| (s, "attrs/src"))
                                }
                                Err(e) => {
                                    out.push(ShaderDiagnostic {
                                        path: format!("{}/attrs/src", node_ptr),
                                        message: format!(
                                            "Failed to read shader file '{}': {}",
                                            path.display(),
                                            e
                                        ),
                                        scene_id: scene_id.map(str::to_string),
                                        scene_index,
                                        node_id: node.id.clone(),
                                        node_tag: Some("shader".to_string()),
                                    });
                                    None
                                }
                            },
                            Err(err) => {
                                out.push(ShaderDiagnostic {
                                    path: format!("{}/attrs/src", node_ptr),
                                    message: err,
                                    scene_id: scene_id.map(str::to_string),
                                    scene_index,
                                    node_id: node.id.clone(),
                                    node_tag: Some("shader".to_string()),
                                });
                                None
                            }
                        }
                    }
                } else {
                    None
                };

            if let Some((glsl, attr_field)) = source_opt {
                if !is_dynamic_shader_expr(glsl) {
                    let flip_y = node.attrs.get("flipY").and_then(|v| v.as_bool()).unwrap_or(true);
                    let uniforms_map = node.attrs.get("uniforms").and_then(|v| v.as_object());
                    let key = compute_shader_cache_key(glsl, flip_y, uniforms_map);
                    if let Err(err) = cache.get_or_compile_with(&key, || {
                        compile_shadertoy_to_sksl_entries(
                            glsl,
                            flip_y,
                            uniforms_map.map(|m| m.iter().map(|(k, v)| (k.as_str(), v))),
                        )
                    }) {
                        out.push(ShaderDiagnostic {
                            path: format!("{}/{}", node_ptr, attr_field),
                            message: format!("Shader compilation failed: {}", err),
                            scene_id: scene_id.map(str::to_string),
                            scene_index,
                            node_id: node.id.clone(),
                            node_tag: Some("shader".to_string()),
                        });
                    }
                }
            }
        }
        if !node.children.is_empty() {
            validate_shader_nodes_in(
                &node.children,
                &format!("{}/children", node_ptr),
                scene_id,
                scene_index,
                base_dir,
                out,
            );
        }
    }
}

/// Pre-compiles all static `shader` nodes and `shader` scene transitions in `project`
/// so GLSL/SkSL errors fail validation and rendering instead of silently producing
/// missing shaders.
pub fn validate_project_shaders(
    project: &j2v_types::Project,
    base_dir: &Path,
) -> Vec<ShaderDiagnostic> {
    let mut diagnostics = Vec::new();
    let cache = default_shader_cache();

    for (si, scene) in project.scenes.iter().enumerate() {
        validate_shader_nodes_in(
            &scene.nodes,
            &format!("/scenes/{}/nodes", si),
            Some(&scene.id),
            Some(si),
            base_dir,
            &mut diagnostics,
        );
        if let Some(ref tr) = scene.transition {
            if matches!(tr.preset, j2v_types::TransitionKind::Shader) {
                let glsl_source: Option<(String, &str)> = if let Some(named) =
                    tr.gl_transition.as_deref()
                {
                    if let Some(bundled) = get_bundled_gl_transition(named) {
                        Some((bundled.to_string(), "glTransition"))
                    } else if is_dynamic_shader_expr(named) {
                        None
                    } else if let Some(ref glsl) = tr.glsl {
                        Some((glsl.clone(), "glsl"))
                    } else {
                        diagnostics.push(ShaderDiagnostic {
                            path: format!("/scenes/{}/transition/glTransition", si),
                            message: format!(
                                "Unknown bundled GL-Transition '{}' (and no inline 'glsl' fallback)",
                                named
                            ),
                            scene_id: Some(scene.id.clone()),
                            scene_index: Some(si),
                            node_id: None,
                            node_tag: None,
                        });
                        None
                    }
                } else if let Some(ref glsl) = tr.glsl {
                    Some((glsl.clone(), "glsl"))
                } else if let Some(ref src) = tr.src {
                    if is_dynamic_shader_expr(src) {
                        None
                    } else {
                        match resolve_shader_file_path(src, base_dir) {
                            Ok(path) => match std::fs::read_to_string(&path) {
                                Ok(s) => Some((s, "src")),
                                Err(e) => {
                                    diagnostics.push(ShaderDiagnostic {
                                        path: format!("/scenes/{}/transition/src", si),
                                        message: format!(
                                            "Failed to read transition shader '{}': {}",
                                            path.display(),
                                            e
                                        ),
                                        scene_id: Some(scene.id.clone()),
                                        scene_index: Some(si),
                                        node_id: None,
                                        node_tag: None,
                                    });
                                    None
                                }
                            },
                            Err(err) => {
                                diagnostics.push(ShaderDiagnostic {
                                    path: format!("/scenes/{}/transition/src", si),
                                    message: err,
                                    scene_id: Some(scene.id.clone()),
                                    scene_index: Some(si),
                                    node_id: None,
                                    node_tag: None,
                                });
                                None
                            }
                        }
                    }
                } else {
                    None
                };
                if let Some((glsl, tr_field)) = glsl_source {
                    if !is_dynamic_shader_expr(&glsl) {
                        let sksl = compile_gl_transition_to_sksl(&glsl, tr.uniforms.as_ref());
                        let key = format!("transition:{}", sksl);
                        if let Err(err) = cache.get_or_compile(&key, &sksl) {
                            diagnostics.push(ShaderDiagnostic {
                                path: format!("/scenes/{}/transition/{}", si, tr_field),
                                message: format!("Shader transition compilation failed: {}", err),
                                scene_id: Some(scene.id.clone()),
                                scene_index: Some(si),
                                node_id: None,
                                node_tag: None,
                            });
                        }
                    }
                }
            }
        }
    }

    validate_shader_nodes_in(
        &project.overlays,
        "/overlays",
        None,
        None,
        base_dir,
        &mut diagnostics,
    );

    diagnostics
}

/// Validates static `shader` nodes across lowered `images[]` jobs, rewriting
/// diagnostic JSON pointer paths and metadata to point at `/images/{index}/...`.
pub fn validate_image_jobs_shaders(
    jobs: &[j2v_types::LoweredImageJob],
    base_dir: &Path,
) -> Vec<ShaderDiagnostic> {
    let mut all = Vec::new();
    for job in jobs {
        let mut diags = validate_project_shaders(&job.project, base_dir);
        for d in &mut diags {
            if let Some(rest) = d.path.strip_prefix("/scenes/0/nodes") {
                d.path = format!("/images/{}/nodes{}", job.index, rest);
            } else if let Some(rest) = d.path.strip_prefix("/overlays") {
                d.path = format!("/images/{}/overlays{}", job.index, rest);
            }
            d.scene_id = Some(job.id.clone());
            d.scene_index = Some(job.index);
        }
        all.extend(diags);
    }
    all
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

    #[test]
    fn validate_project_shaders_catches_bad_glsl() {
        let mut attrs = HashMap::new();
        attrs.insert(
            "glsl".to_string(),
            serde_json::json!("void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }"),
        );
        let mut project = j2v_types::Project::default();
        project.scenes.push(j2v_types::Scene {
            id: "s1".to_string(),
            duration: Some("2s".to_string()),
            background: None,
            transition: None,
            beats: Vec::new(),
            nodes: vec![j2v_types::Node {
                tag: "shader".to_string(),
                id: Some("bad-shader".to_string()),
                attrs,
                ..Default::default()
            }],
        });

        let diags = validate_project_shaders(&project, Path::new("."));
        assert_eq!(diags.len(), 1, "expected 1 shader compile diagnostic: {diags:?}");
        assert!(diags[0].message.contains("Shader compilation failed"), "{}", diags[0].message);
    }

    #[test]
    fn validate_shader_content_takes_precedence_over_src_in_diagnostic_path() {
        let mut attrs = HashMap::new();
        attrs.insert("src".to_string(), serde_json::json!("shaders/valid.glsl"));
        let mut project = j2v_types::Project::default();
        project.scenes.push(j2v_types::Scene {
            id: "s1".to_string(),
            duration: Some("2s".to_string()),
            background: None,
            transition: None,
            beats: Vec::new(),
            nodes: vec![j2v_types::Node {
                tag: "shader".to_string(),
                id: Some("inline-content-shader".to_string()),
                attrs,
                content: Some(
                    "void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }".to_string(),
                ),
                ..Default::default()
            }],
        });

        let diags = validate_project_shaders(&project, Path::new("."));
        assert_eq!(diags.len(), 1, "expected 1 diagnostic: {diags:?}");
        assert_eq!(
            diags[0].path, "/scenes/0/nodes/0/content",
            "diagnostic must blame 'content' when both 'content' and 'src' exist"
        );
    }

    #[test]
    fn validate_project_shaders_reports_unknown_gl_transition_without_glsl_fallback() {
        let mut project = j2v_types::Project::default();
        project.scenes.push(j2v_types::Scene {
            id: "s1".to_string(),
            duration: Some("2s".to_string()),
            background: None,
            transition: Some(j2v_types::SceneTransition {
                preset: j2v_types::TransitionKind::Shader,
                duration: "0.5s".to_string(),
                gl_transition: Some("nonexistent_transition_name".to_string()),
                ..Default::default()
            }),
            beats: Vec::new(),
            nodes: Vec::new(),
        });

        let diags = validate_project_shaders(&project, Path::new("."));
        assert_eq!(diags.len(), 1, "expected diagnostic for unknown glTransition: {diags:?}");
        assert_eq!(diags[0].path, "/scenes/0/transition/glTransition");
        assert!(
            diags[0].message.contains("nonexistent_transition_name"),
            "unexpected message: {}",
            diags[0].message
        );

        // With an inline `glsl` fallback that is valid, validation succeeds.
        project.scenes[0].transition.as_mut().unwrap().glsl = Some(
            "vec4 transition(vec2 uv) { return mix(getFromColor(uv), getToColor(uv), progress); }"
                .to_string(),
        );
        let diags_with_fallback = validate_project_shaders(&project, Path::new("."));
        assert!(
            diags_with_fallback.is_empty(),
            "valid glsl fallback should pass validation: {diags_with_fallback:?}"
        );
    }

    #[test]
    fn resolve_shader_file_path_enforces_containment_and_no_cwd_fallback() {
        let temp = tempfile::tempdir().expect("tempdir");
        let outside = temp.path().join("outside.glsl");
        std::fs::write(
            &outside,
            "void mainImage(out vec4 c, in vec2 u) { c = vec4(1.0); }",
        )
        .expect("write outside");

        let project_dir = temp.path().join("project");
        let shaders_dir = project_dir.join("shaders");
        std::fs::create_dir_all(&shaders_dir).expect("create shaders dir");
        let inside = shaders_dir.join("ok.glsl");
        std::fs::write(
            &inside,
            "void mainImage(out vec4 c, in vec2 u) { c = vec4(1.0); }",
        )
        .expect("write inside");

        // Contained path resolves cleanly.
        let resolved_ok =
            resolve_shader_file_path("shaders/ok.glsl", &project_dir).expect("contained path");
        assert_eq!(resolved_ok, project_dir.join("shaders/ok.glsl"));

        // `..` traversal escaping project_dir is rejected.
        assert!(resolve_shader_file_path("../outside.glsl", &project_dir).is_err());
        assert!(resolve_shader_file_path("shaders/../../outside.glsl", &project_dir).is_err());

        // Absolute paths outside project_dir are rejected.
        assert!(resolve_shader_file_path(outside.to_str().unwrap(), &project_dir).is_err());

        // File existing in CWD ("Cargo.toml") does NOT resolve via CWD fallback when absent from project_dir.
        let no_cwd_fallback = resolve_shader_file_path("Cargo.toml", &project_dir)
            .expect("contained relative path resolves inside project_dir");
        assert!(!no_cwd_fallback.exists(), "must not fall back to CWD");

        // Validation catches traversal both on shader nodes and shader transitions.
        let mut attrs = HashMap::new();
        attrs.insert("src".to_string(), serde_json::json!("../outside.glsl"));
        let mut project = j2v_types::Project::default();
        project.scenes.push(j2v_types::Scene {
            id: "s1".to_string(),
            duration: Some("2s".to_string()),
            background: None,
            transition: Some(j2v_types::SceneTransition {
                preset: j2v_types::TransitionKind::Shader,
                duration: "0.5s".to_string(),
                src: Some("../outside.glsl".to_string()),
                ..Default::default()
            }),
            beats: Vec::new(),
            nodes: vec![j2v_types::Node {
                tag: "shader".to_string(),
                id: Some("escape-shader".to_string()),
                attrs,
                ..Default::default()
            }],
        });

        let diags = validate_project_shaders(&project, &project_dir);
        assert_eq!(diags.len(), 2, "expected node + transition containment errors: {diags:?}");
        assert_eq!(diags[0].path, "/scenes/0/nodes/0/attrs/src");
        assert!(diags[0].message.contains("outside project base directory"));
        assert_eq!(diags[1].path, "/scenes/0/transition/src");
        assert!(diags[1].message.contains("outside project base directory"));
    }

    #[test]
    fn concurrent_render_contexts_isolate_shader_errors() {
        use crate::context::RenderContext;
        use crate::fonts::FontRegistry;
        use crate::lottie_node::LottieCache;
        use crate::math_node::MathCache;
        use crate::qrcode_node::QrMatrixCache;
        use crate::renderer::render_project_frame;
        use crate::svg::SvgCache;
        use crate::video::VideoCache;
        use std::sync::Barrier;

        let make_resolved = |bad_file: &str| {
            let mut attrs = HashMap::new();
            attrs.insert("src".to_string(), serde_json::json!(bad_file));
            let mut project = j2v_types::Project::default();
            project.meta.width = 64;
            project.meta.height = 64;
            project.scenes.push(j2v_types::Scene {
                id: "s1".to_string(),
                duration: Some("1s".to_string()),
                background: None,
                transition: None,
                beats: Vec::new(),
                nodes: vec![j2v_types::Node {
                    tag: "shader".to_string(),
                    id: Some("s".to_string()),
                    attrs,
                    ..Default::default()
                }],
            });
            j2v_timeline::resolve_project(&project).expect("resolve")
        };

        let temp = tempfile::tempdir().expect("tempdir");
        let resolved_a = make_resolved("missing_alpha_shader.glsl");
        let resolved_b = make_resolved("../escape_beta_shader.glsl");
        let barrier = Arc::new(Barrier::new(2));

        let b1 = Arc::clone(&barrier);
        let base1 = temp.path().to_path_buf();
        let h1 = std::thread::spawn(move || {
            let mut ctx = RenderContext::new(64, 64).expect("ctx1");
            let fonts = FontRegistry::new();
            let images = ImageCache::with_base_dir(&base1);
            let videos = VideoCache::new();
            let lotties = LottieCache::new();
            let svgs = SvgCache::new();
            let qrs = QrMatrixCache::new();
            let audios = j2v_audio::AudioCache::new();
            let maths = MathCache::new();

            b1.wait();
            render_project_frame(
                &resolved_a,
                0.2,
                &mut ctx,
                &fonts,
                &images,
                &videos,
                &lotties,
                &svgs,
                &qrs,
                &audios,
                &maths,
            );
            b1.wait();
            ctx.take_shader_errors()
        });

        let b2 = Arc::clone(&barrier);
        let base2 = temp.path().to_path_buf();
        let h2 = std::thread::spawn(move || {
            let mut ctx = RenderContext::new(64, 64).expect("ctx2");
            let fonts = FontRegistry::new();
            let images = ImageCache::with_base_dir(&base2);
            let videos = VideoCache::new();
            let lotties = LottieCache::new();
            let svgs = SvgCache::new();
            let qrs = QrMatrixCache::new();
            let audios = j2v_audio::AudioCache::new();
            let maths = MathCache::new();

            b2.wait();
            render_project_frame(
                &resolved_b,
                0.2,
                &mut ctx,
                &fonts,
                &images,
                &videos,
                &lotties,
                &svgs,
                &qrs,
                &audios,
                &maths,
            );
            // Clearing ctx2 before taking verifies it doesn't touch ctx1, and vice versa.
            let errs = ctx.shader_errors();
            b2.wait();
            ctx.clear_shader_errors();
            assert!(ctx.take_shader_errors().is_empty());
            errs
        });

        let errs_a = h1.join().expect("thread 1");
        let errs_b = h2.join().expect("thread 2");

        assert_eq!(errs_a.len(), 1, "ctx1 errors: {errs_a:?}");
        assert!(errs_a[0].contains("missing_alpha_shader.glsl"), "ctx1 got: {:?}", errs_a);
        assert!(!errs_a[0].contains("escape_beta_shader"), "ctx1 leaked ctx2 error");

        assert_eq!(errs_b.len(), 1, "ctx2 errors: {errs_b:?}");
        assert!(errs_b[0].contains("escape_beta_shader.glsl"), "ctx2 got: {:?}", errs_b);
        assert!(!errs_b[0].contains("missing_alpha_shader"), "ctx2 leaked ctx1 error");
    }
}
