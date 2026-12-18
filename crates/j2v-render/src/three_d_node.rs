//! 3D scene node layout and Skia canvas rasterization.

use crate::three_d_plugin::{get_three_d_plugin, three_d_cache_generation};
use j2v_timeline::types::ResolvedNode;
use skia_safe::{
    AlphaType, Bitmap, Canvas, Color4f, ColorType, ImageInfo, ISize, Paint, PaintStyle, Point, Rect,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Component, Path, PathBuf};

thread_local! {
    static THREE_D_BITMAP: RefCell<Option<(u32, u32, Bitmap)>> =
        const { RefCell::new(None) };
    static THREE_D_DESC_CACHE: RefCell<(u64, HashMap<(usize, u64), String>)> =
        RefCell::new((0, HashMap::new()));
}

fn hash_base_dir(base_dir: Option<&Path>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    base_dir.hash(&mut hasher);
    hasher.finish()
}

fn is_model_asset_path(s: &str) -> bool {
    let lower = s.trim().to_ascii_lowercase();
    lower.ends_with(".glb") || lower.ends_with(".gltf") || lower.ends_with(".obj")
}

fn resolve_three_d_src(raw: &str, base_dir: Option<&Path>) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return None;
    }
    if trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("data:")
    {
        return Some(trimmed.to_string());
    }

    let p = Path::new(trimmed);
    let has_root_or_prefix = p.is_absolute()
        || p.components()
            .any(|c| matches!(c, Component::RootDir | Component::Prefix(_)));

    if has_root_or_prefix {
        if let Some(base) = base_dir {
            let effective_base = if base.as_os_str().is_empty() {
                Path::new(".")
            } else {
                base
            };
            if let (Ok(canon_base), Ok(canon_p)) =
                (std::fs::canonicalize(effective_base), std::fs::canonicalize(p))
            {
                return canon_p
                    .starts_with(&canon_base)
                    .then(|| canon_p.to_string_lossy().into_owned());
            }
            if p.components().any(|c| matches!(c, Component::ParentDir)) {
                return None;
            }
            if j2v_types::is_contained_path(effective_base, p) {
                return Some(p.to_string_lossy().into_owned());
            }
            return None;
        }
        return Some(trimmed.to_string());
    }

    let mut clean_rel = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::Normal(part) => clean_rel.push(part),
            Component::ParentDir => {
                if !clean_rel.pop() {
                    return None;
                }
            }
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }

    if let Some(base) = base_dir {
        let effective_base = if base.as_os_str().is_empty() {
            Path::new(".")
        } else {
            base
        };
        let candidate = effective_base.join(&clean_rel);
        if !j2v_types::is_contained_path(effective_base, &candidate) {
            return None;
        }
        return Some(candidate.to_string_lossy().into_owned());
    }

    Some(trimmed.to_string())
}

fn resolve_scene_value_srcs(val: &mut serde_json::Value, base_dir: Option<&Path>) {
    let Some(obj) = val.as_object_mut() else {
        return;
    };
    let has_non_empty_src = obj
        .get("src")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.trim().is_empty());
    let gltf_val = if obj.get("gltf").is_some_and(|v| v.is_string() || v.is_null()) {
        obj.remove("gltf")
    } else {
        None
    };
    let model_val = if obj.get("model").is_some_and(|v| v.is_string() || v.is_null()) {
        obj.remove("model")
    } else {
        None
    };
    if !has_non_empty_src {
        let alias_src = gltf_val
            .as_ref()
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                model_val
                    .as_ref()
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            });
        if let Some(s) = alias_src {
            obj.insert("src".to_string(), serde_json::Value::String(s.to_string()));
        }
    }
    if let Some(existing_src) = obj.get("src").and_then(|v| v.as_str()).map(str::to_string) {
        match resolve_three_d_src(&existing_src, base_dir) {
            Some(resolved) => {
                obj.insert("src".to_string(), serde_json::Value::String(resolved));
            }
            None => {
                obj.remove("src");
            }
        }
    }
    for key in ["objects", "children"] {
        if let Some(arr) = obj.get_mut(key).and_then(|v| v.as_array_mut()) {
            for item in arr {
                resolve_scene_value_srcs(item, base_dir);
            }
        }
    }
}

fn get_cached_scene_descriptor_json(node: &ResolvedNode, base_dir: Option<&Path>) -> String {
    let gen = three_d_cache_generation();
    let ptr = &node.node as *const j2v_types::Node as usize;
    let key = (ptr, hash_base_dir(base_dir));
    THREE_D_DESC_CACHE.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.0 != gen {
            cache.0 = gen;
            cache.1.clear();
        }
        if let Some(existing) = cache.1.get(&key) {
            return existing.clone();
        }
        let built = build_scene_descriptor_json(node, base_dir);
        cache.1.insert(key, built.clone());
        built
    })
}

/// Measures intrinsic dimensions for a 3D node if not explicitly sized in style.
pub fn measure_three_d_node(node: &ResolvedNode) -> (f32, f32) {
    let mut w = 400.0f32;
    let mut h = 400.0f32;

    if let Some(style) = &node.node.style {
        if let Some(j2v_types::LengthPercentageAuto::Points(width_pts)) = style.width {
            w = width_pts;
        }
        if let Some(j2v_types::LengthPercentageAuto::Points(height_pts)) = style.height {
            h = height_pts;
        }
    }

    (w.max(32.0), h.max(32.0))
}

/// Renders a 3D node onto a Skia canvas using the dynamic `j2v-3d` extension.
pub fn render_three_d_node(
    canvas: &Canvas,
    node: &ResolvedNode,
    local_rect: Rect,
    time: f64,
    border_radius: f32,
    base_dir: Option<&Path>,
) {
    let w = local_rect.width().round().max(1.0) as u32;
    let h = local_rect.height().round().max(1.0) as u32;

    // Convert node attributes into 3D scene descriptor JSON (cached per node across frames)
    let descriptor_json = get_cached_scene_descriptor_json(node, base_dir);

    let plugin = match get_three_d_plugin() {
        Ok(p) => p,
        Err(err) => {
            static WARNED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                eprintln!("3D plugin unavailable: {}", err);
            }
            render_fallback_card(canvas, node, local_rect, border_radius);
            return;
        }
    };

    let required_len = (w * h * 4) as usize;
    let render_res = THREE_D_BITMAP.with(|cell| {
        let mut slot = cell.borrow_mut();
        let needs_alloc = match slot.as_ref() {
            Some((cw, ch, _)) => *cw != w || *ch != h,
            None => true,
        };
        if needs_alloc {
            // Use Premul because kiss3d renders offscreen against transparent black (0,0,0,0)
            // with SrcAlpha/OneMinusSrcAlpha blending, producing inherently premultiplied RGB.
            let info = ImageInfo::new(
                ISize::new(w as i32, h as i32),
                ColorType::RGBA8888,
                AlphaType::Premul,
                None,
            );
            let mut bm = Bitmap::new();
            if !bm.try_alloc_pixels_info(&info, Some((w * 4) as usize)) {
                return Err("Failed to allocate 3D Skia bitmap".to_string());
            }
            *slot = Some((w, h, bm));
        }

        let Some((_, _, ref mut bm)) = slot.as_mut() else {
            return Err("3D Skia bitmap slot uninitialized".to_string());
        };
        let ptr = bm.pixels() as *mut u8;
        if ptr.is_null() {
            return Err("3D Skia bitmap has null pixel storage".to_string());
        }
        // SAFETY: `bm` was allocated with `w * h * 4` RGBA8888 bytes and `row_bytes = w * 4`.
        let slice = unsafe { std::slice::from_raw_parts_mut(ptr, required_len) };
        plugin.render_frame(&descriptor_json, time, w, h, slice)?;
        bm.notify_pixels_changed();
        Ok(bm.as_image())
    });

    match render_res {
        Ok(image) => {
            canvas.save();
            if border_radius > 0.0 {
                let rrect = skia_safe::RRect::new_rect_xy(
                    local_rect,
                    border_radius,
                    border_radius,
                );
                canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
            }

            let mut paint = Paint::default();
            paint.set_anti_alias(true);
            canvas.draw_image_rect(&image, None, local_rect, &paint);
            canvas.restore();
        }
        Err(err) => {
            static WARN_COUNT: std::sync::atomic::AtomicUsize =
                std::sync::atomic::AtomicUsize::new(0);
            let count = WARN_COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if count < 5 {
                eprintln!("3D frame rendering error: {}", err);
            } else if count == 5 {
                eprintln!("3D frame rendering error: {} (suppressing further 3D error logs)", err);
            }
            render_fallback_card(canvas, node, local_rect, border_radius);
        }
    }
}

/// Builds a 3D scene descriptor JSON string from the node attributes.
fn build_scene_descriptor_json(node: &ResolvedNode, base_dir: Option<&Path>) -> String {
    // If attrs has a "scene" object or string, use it
    if let Some(scene_val) = node.node.attrs.get("scene") {
        if scene_val.is_object() {
            let mut resolved_scene = scene_val.clone();
            resolve_scene_value_srcs(&mut resolved_scene, base_dir);
            if let Ok(json) = serde_json::to_string(&resolved_scene) {
                return json;
            }
        } else if let Some(s) = scene_val.as_str() {
            let trimmed = s.trim();
            if trimmed.starts_with('{') {
                if let Ok(mut parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
                    resolve_scene_value_srcs(&mut parsed, base_dir);
                    if let Ok(json) = serde_json::to_string(&parsed) {
                        return json;
                    }
                }
                return trimmed.to_string();
            } else if is_model_asset_path(trimmed) {
                return match resolve_three_d_src(trimmed, base_dir) {
                    Some(resolved) => serde_json::json!({ "src": resolved }).to_string(),
                    None => "{}".to_string(),
                };
            }
        }
    }

    // If attrs is non-empty, serialize with alias normalization
    if !node.node.attrs.is_empty() {
        let mut val = serde_json::Value::Object(
            node.node
                .attrs
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        resolve_scene_value_srcs(&mut val, base_dir);
        if let Ok(json) = serde_json::to_string(&val) {
            return json;
        }
    }

    // If content contains JSON or path
    if let Some(ref content) = node.node.content {
        let trimmed = content.trim();
        if trimmed.starts_with('{') {
            if let Ok(mut parsed) = serde_json::from_str::<serde_json::Value>(trimmed) {
                resolve_scene_value_srcs(&mut parsed, base_dir);
                if let Ok(json) = serde_json::to_string(&parsed) {
                    return json;
                }
            }
            return trimmed.to_string();
        } else if is_model_asset_path(trimmed) {
            return match resolve_three_d_src(trimmed, base_dir) {
                Some(resolved) => serde_json::json!({ "src": resolved }).to_string(),
                None => "{}".to_string(),
            };
        } else {
            return serde_json::json!({ "primitive": trimmed }).to_string();
        }
    }

    // Default empty scene (cube)
    r#"{"primitive": "cube"}"#.to_string()
}

/// Draws an isometric wireframe fallback card when the 3D dynamic extension is absent.
fn render_fallback_card(
    canvas: &Canvas,
    node: &ResolvedNode,
    rect: Rect,
    border_radius: f32,
) {
    let r = border_radius.max(8.0);
    let rrect = skia_safe::RRect::new_rect_xy(rect, r, r);

    // Dark card background
    let mut bg_paint = Paint::default();
    bg_paint.set_style(PaintStyle::Fill);
    bg_paint.set_color4f(Color4f::new(0.08, 0.10, 0.15, 0.88), None);
    canvas.draw_rrect(rrect, &bg_paint);

    // Subtle neon border
    let mut stroke_paint = Paint::default();
    stroke_paint.set_style(PaintStyle::Stroke);
    stroke_paint.set_stroke_width(1.5);
    stroke_paint.set_color4f(Color4f::new(0.35, 0.45, 0.65, 0.7), None);
    canvas.draw_rrect(rrect, &stroke_paint);

    // Draw isometric cube wireframe in the center
    let cx = rect.left() + rect.width() / 2.0;
    let cy = rect.top() + rect.height() / 2.0;
    let s = (rect.width().min(rect.height()) * 0.18).max(16.0);

    let mut cube_paint = Paint::default();
    cube_paint.set_style(PaintStyle::Stroke);
    cube_paint.set_stroke_width(2.0);
    cube_paint.set_color4f(Color4f::new(0.40, 0.70, 0.95, 0.85), None);
    cube_paint.set_anti_alias(true);

    // Isometric vertices
    let v_top = Point::new(cx, cy - s);
    let v_top_r = Point::new(cx + s * 0.866, cy - s * 0.5);
    let v_top_l = Point::new(cx - s * 0.866, cy - s * 0.5);
    let v_center = Point::new(cx, cy);
    let v_bot = Point::new(cx, cy + s);
    let v_bot_r = Point::new(cx + s * 0.866, cy + s * 0.5);
    let v_bot_l = Point::new(cx - s * 0.866, cy + s * 0.5);

    // Top face
    canvas.draw_line(v_top, v_top_r, &cube_paint);
    canvas.draw_line(v_top_r, v_center, &cube_paint);
    canvas.draw_line(v_center, v_top_l, &cube_paint);
    canvas.draw_line(v_top_l, v_top, &cube_paint);

    // Front edges
    canvas.draw_line(v_center, v_bot, &cube_paint);
    canvas.draw_line(v_top_l, v_bot_l, &cube_paint);
    canvas.draw_line(v_top_r, v_bot_r, &cube_paint);
    canvas.draw_line(v_bot_l, v_bot, &cube_paint);
    canvas.draw_line(v_bot, v_bot_r, &cube_paint);

    // Label
    let attrs = &node.node.attrs;
    let label = if let Some(src) = attrs.get("src").and_then(|v| v.as_str()) {
        format!("[3D] {}", src)
    } else if let Some(prim) = attrs.get("primitive").and_then(|v| v.as_str()) {
        format!("[3D] {}", prim)
    } else {
        "[3D Scene]".to_string()
    };

    let font_size = 14.0f32;
    let mut font = skia_safe::Font::default();
    font.set_size(font_size);

    let mut text_paint = Paint::default();
    text_paint.set_color4f(Color4f::new(0.85, 0.90, 0.98, 0.85), None);
    text_paint.set_anti_alias(true);

    let text_x = cx - (label.len() as f32 * font_size * 0.28);
    let text_y = cy + s + 24.0;
    if text_y < rect.bottom() - 8.0 {
        canvas.draw_str(&label, Point::new(text_x, text_y), &font, &text_paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn test_measure_three_d_node() {
        let node = ResolvedNode {
            id: Some("3d-1".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                style: Some(j2v_types::style::Style {
                    width: Some(j2v_types::LengthPercentageAuto::Points(500.0)),
                    height: Some(j2v_types::LengthPercentageAuto::Points(350.0)),
                    ..Default::default()
                }),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let (w, h) = measure_three_d_node(&node);
        assert_eq!(w, 500.0);
        assert_eq!(h, 350.0);
    }

    #[test]
    fn test_render_fallback_card() {
        let node = ResolvedNode {
            id: Some("3d-fallback".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let mut surface = surfaces::raster_n32_premul((400, 300)).expect("surface");
        let dest = Rect::from_wh(400.0, 300.0);

        // Fallback card must draw cleanly without panicking
        render_fallback_card(surface.canvas(), &node, dest, 16.0);
    }

    #[test]
    fn test_scene_descriptor_resolves_relative_src_against_base_dir() {
        let base = std::env::temp_dir().join("j2v_test_3d_base_dir");
        let assets = base.join("assets").join("models");
        std::fs::create_dir_all(&assets).expect("mkdir");
        let model_file = assets.join("j2v_core.glb");
        std::fs::write(&model_file, b"glb").expect("write");

        let mut attrs = HashMap::new();
        attrs.insert("src".to_string(), serde_json::json!("assets/models/j2v_core.glb"));
        attrs.insert(
            "objects".to_string(),
            serde_json::json!([{ "gltf": "assets/models/j2v_core.glb" }]),
        );
        let node = ResolvedNode {
            id: Some("3d-rel".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                attrs,
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let desc_json = build_scene_descriptor_json(&node, Some(&base));
        let parsed: serde_json::Value = serde_json::from_str(&desc_json).expect("json");
        let expected = base.join("assets/models/j2v_core.glb");
        assert_eq!(
            Path::new(parsed["src"].as_str().expect("src")),
            expected.as_path()
        );
        assert_eq!(
            Path::new(parsed["objects"][0]["src"].as_str().expect("object src")),
            expected.as_path()
        );
        assert!(parsed["objects"][0].get("gltf").is_none());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_scene_descriptor_aliases_children_case_insensitive_and_containment() {
        let temp = tempfile::tempdir().expect("tempdir");
        let base = temp.path();
        std::fs::create_dir_all(base.join("models")).expect("mkdir");
        std::fs::write(base.join("models/hero.GLB"), b"glb").expect("write");
        std::fs::write(base.join("models/child.OBJ"), b"obj").expect("write");

        // 1. gltf: null must fall back to model, strip gltf/model, and recurse into children[].
        let mut attrs = HashMap::new();
        attrs.insert(
            "objects".to_string(),
            serde_json::json!([
                {
                    "gltf": null,
                    "model": "models/hero.GLB",
                    "children": [
                        {
                            "gltf": "",
                            "model": "models/sub/../child.OBJ"
                        },
                        {
                            "src": "../outside.glb"
                        }
                    ]
                }
            ]),
        );
        let node = ResolvedNode {
            id: Some("3d-nested".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                attrs,
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };

        let desc_json = build_scene_descriptor_json(&node, Some(base));
        let parsed: serde_json::Value = serde_json::from_str(&desc_json).expect("json");
        let obj0 = &parsed["objects"][0];
        assert_eq!(
            Path::new(obj0["src"].as_str().expect("obj0 src")),
            base.join("models/hero.GLB").as_path()
        );
        assert!(obj0.get("gltf").is_none());
        assert!(obj0.get("model").is_none());

        let child0 = &obj0["children"][0];
        assert_eq!(
            Path::new(child0["src"].as_str().expect("child0 src")),
            base.join("models/child.OBJ").as_path()
        );
        assert!(child0.get("gltf").is_none());
        assert!(child0.get("model").is_none());

        // Traversal outside base_dir must be blocked.
        let child1 = &obj0["children"][1];
        assert!(child1.get("src").is_none(), "escaping .. path must be stripped: {child1}");

        // 2. Case-insensitive model extensions in scene/content strings.
        let mut scene_attrs = HashMap::new();
        scene_attrs.insert("scene".to_string(), serde_json::json!("models/hero.GLB"));
        let scene_node = ResolvedNode {
            id: None,
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 1.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                attrs: scene_attrs,
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let scene_json: serde_json::Value =
            serde_json::from_str(&build_scene_descriptor_json(&scene_node, Some(base))).unwrap();
        assert_eq!(
            Path::new(scene_json["src"].as_str().unwrap()),
            base.join("models/hero.GLB").as_path()
        );

        // 3. No unsafe CWD fallback: missing relative file inside base_dir must NOT
        // fall back to a file of the same name in CWD, and .. / external absolute paths fail.
        assert!(resolve_three_d_src("Cargo.toml", Some(base))
            .is_some_and(|p| Path::new(&p).starts_with(base)));
        assert!(resolve_three_d_src("../secret.glb", Some(base)).is_none());
        let outside_abs = std::env::temp_dir().join("outside_j2v_model.glb");
        assert!(resolve_three_d_src(&outside_abs.to_string_lossy(), Some(base)).is_none());
    }

    #[test]
    fn test_three_d_src_fails_closed_on_missing_base_broken_symlink_and_preserves_object_aliases() {
        let temp = tempfile::tempdir().expect("tempdir");
        let base = temp.path().join("proj");
        std::fs::create_dir_all(base.join("models")).expect("mkdir");

        // 1. Non-existent base_dir must fail closed (never return Some).
        let missing_base = temp.path().join("does-not-exist");
        assert!(
            resolve_three_d_src("models/hero.glb", Some(&missing_base)).is_none(),
            "missing base_dir must fail closed"
        );

        // 2. Non-existent absolute path containing `..` must fail closed.
        let tricky_abs = base.join("nonexistent").join("..").join("..").join("outside.glb");
        assert!(
            resolve_three_d_src(&tricky_abs.to_string_lossy(), Some(&base)).is_none(),
            "non-existent absolute path with `..` must be rejected"
        );

        // 3. Broken symlink inside base_dir pointing outside must fail closed.
        #[cfg(unix)]
        {
            let broken_target = temp.path().join("outside-missing.glb");
            let broken_link = base.join("models").join("broken.glb");
            std::os::unix::fs::symlink(&broken_target, &broken_link).expect("create broken symlink");
            assert!(
                resolve_three_d_src("models/broken.glb", Some(&base)).is_none(),
                "broken symlink pointing outside base_dir must fail closed"
            );
        }

        // 4. Structured (non-string, non-null) `model` / `gltf` fields are preserved untouched.
        let mut attrs = HashMap::new();
        attrs.insert(
            "objects".to_string(),
            serde_json::json!([
                {
                    "model": { "preset": "cube", "size": 2 },
                    "gltf": { "extensions": ["KHR_draco"] }
                }
            ]),
        );
        let node = ResolvedNode {
            id: Some("3d-structured".to_string()),
            tag: "3d".to_string(),
            resolved_start: 0.0,
            resolved_end: 1.0,
            node: j2v_types::Node {
                tag: "3d".to_string(),
                attrs,
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let parsed: serde_json::Value =
            serde_json::from_str(&build_scene_descriptor_json(&node, Some(&base))).unwrap();
        assert_eq!(parsed["objects"][0]["model"]["preset"], "cube");
        assert_eq!(parsed["objects"][0]["gltf"]["extensions"][0], "KHR_draco");
    }
}
