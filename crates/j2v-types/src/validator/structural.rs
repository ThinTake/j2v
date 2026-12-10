use std::collections::HashSet;
use serde_json::Value;

use super::choreography::{validate_project_choreography, validate_scene_choreography};
use super::issue::{ValidationError, ValidationReport, ValidationSeverity, ValidationSummary};
use super::nodes::validate_node;
use super::pointer::JsonPointer;
use super::timeline_refs::validate_scene_timeline_and_refs;
use crate::{Scene, SceneReference};

const ROOT_KNOWN_FIELDS: &[&str] = &[
    "version",
    "meta",
    "scenes",
    "overlays",
    "variables",
    "fonts",
    "audio",
    "tts",
    "theme",
    "autoSfx",
    "outro",
    "templates",
    "styles",
    "keyframes",
];

pub fn validate_project_structure(root: &Value) -> ValidationReport {
    let mut issues = Vec::new();

    let root_obj = match root.as_object() {
        Some(obj) => obj,
        None => {
            issues.push(ValidationError {
                path: "/".to_string(),
                message: "Project root must be a JSON object".to_string(),
                severity: ValidationSeverity::Error,
                suggestion: Some("Ensure project JSON starts with a root object: {\"meta\": {...}, \"scenes\": [...]}".to_string()),
                scene: None,
                scene_index: None,
                node_id: None,
                node_tag: None,
                file: None,
            });

            return ValidationReport::new(
                ValidationSummary {
                    title: "invalid".to_string(),
                    scenes: 0,
                    resolution: "?x?".to_string(),
                    fps: 30,
                    audio_tracks: 0,
                },
                issues,
            );
        }
    };

    // 1. Check for unrecognized root fields
    for (key, _) in root_obj {
        if !ROOT_KNOWN_FIELDS.contains(&key.as_str()) {
            issues.push(ValidationError {
                path: format!("/{}", key),
                message: format!("Unrecognized root property '{}'", key),
                severity: ValidationSeverity::Warning,
                suggestion: Some("Standard project root properties are: 'meta', 'scenes', 'variables', 'fonts', 'audio', 'tts', 'theme', 'autoSfx', 'outro', 'version', 'templates', 'styles', 'keyframes'.".to_string()),
                scene: None,
                scene_index: None,
                node_id: None,
                node_tag: None,
                file: None,
            });
        }
    }

    // Extract project variables for schema check
    let mut vars_map = std::collections::HashMap::new();
    if let Some(vars_obj) = root_obj.get("variables").and_then(|v| v.as_object()) {
        for (k, v) in vars_obj {
            if let Some(s) = v.as_str() {
                vars_map.insert(k.clone(), s.to_string());
            } else if let Some(inner) = v.as_object() {
                if let Some(s) = inner.get("value").and_then(|val| val.as_str()) {
                    vars_map.insert(k.clone(), s.to_string());
                } else if let Some(n) = inner.get("value").and_then(|val| val.as_f64()) {
                    vars_map.insert(k.clone(), n.to_string());
                }
            } else if let Some(n) = v.as_f64() {
                vars_map.insert(k.clone(), n.to_string());
            }
        }
    }

    // 2. Validate meta
    let meta_obj = root_obj.get("meta").and_then(|v| v.as_object());
    let title = meta_obj
        .and_then(|m| m.get("title").and_then(|v| v.as_str()))
        .unwrap_or("j2v_video")
        .to_string();

    let width = meta_obj
        .and_then(|m| m.get("width").and_then(|v| v.as_u64()))
        .unwrap_or(1920) as u32;

    let height = meta_obj
        .and_then(|m| m.get("height").and_then(|v| v.as_u64()))
        .unwrap_or(1080) as u32;

    let fps = meta_obj
        .and_then(|m| m.get("fps").and_then(|v| v.as_u64()))
        .unwrap_or(30) as u32;

    if root_obj.get("meta").is_none() {
        issues.push(ValidationError {
            path: "/meta".to_string(),
            message: "Missing 'meta' configuration object".to_string(),
            severity: ValidationSeverity::Warning,
            suggestion: Some("Add \"meta\": {\"title\": \"My Video\", \"width\": 1920, \"height\": 1080, \"fps\": 30}".to_string()),
            scene: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
            file: None,
        });
    }

    // 3. Audio count
    let audio_tracks = match root_obj.get("audio") {
        Some(Value::Array(arr)) => arr.len(),
        Some(Value::Object(_)) => 1,
        _ => 0,
    };

    // 3a. Validate tts.align.mode if present
    let align_mode_val = root_obj
        .get("tts")
        .and_then(|t| t.get("align"))
        .and_then(|a| a.get("mode"))
        .or_else(|| {
            root_obj
                .get("meta")
                .and_then(|m| m.get("tts"))
                .and_then(|t| t.get("align"))
                .and_then(|a| a.get("mode"))
        });
    if let Some(mode_val) = align_mode_val {
        if let Some(mode_str) = mode_val.as_str() {
            let lower = mode_str.trim().to_ascii_lowercase();
            if !matches!(lower.as_str(), "auto" | "none" | "forced" | "off" | "required" | "estimate" | "estimator" | "heuristic" | "offline") {
                issues.push(ValidationError {
                    path: "/tts/align/mode".to_string(),
                    message: format!(
                        "Invalid alignment mode '{}'. Supported modes are: 'auto', 'none', 'forced', 'estimate'",
                        mode_str
                    ),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some(
                        "Set 'tts.align.mode' to 'auto' (default), 'estimate' (offline heuristic word spans), 'none' (disabled), or 'forced' (fails if aligner offline)."
                            .to_string(),
                    ),
                    scene: None,
                    scene_index: None,
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        }
    }

    // 3b. Validate project.styles (global stylesheets).
    if let Some(styles_val) = root_obj.get("styles") {
        match styles_val {
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    if item.as_str().is_none() {
                        issues.push(ValidationError {
                            path: format!("/styles/{i}"),
                            message: "Each entry in 'styles' must be a CSS stylesheet string".to_string(),
                            severity: ValidationSeverity::Error,
                            suggestion: Some("Use [\".card { color: red; }\"]".to_string()),
                            scene: None,
                            scene_index: None,
                            node_id: None,
                            node_tag: None,
                            file: None,
                        });
                    }
                }
            }
            Value::String(_) => {}
            _ => {
                issues.push(ValidationError {
                    path: "/styles".to_string(),
                    message: "'styles' must be a string or array of CSS stylesheet strings".to_string(),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Use [\".card { color: red; }\"]".to_string()),
                    scene: None,
                    scene_index: None,
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        }
    }

    // 3b. Validate overlays array if present
    if let Some(overlays_val) = root_obj.get("overlays") {
        match overlays_val.as_array() {
            Some(overlays_arr) => {
                let mut overlays_ptr = JsonPointer::root();
                overlays_ptr.push("overlays");
                for (o_idx, node_val) in overlays_arr.iter().enumerate() {
                    overlays_ptr.push_index(o_idx);
                    if let Some(tag) = node_val.get("tag").and_then(|v| v.as_str()) {
                        if tag == "narrator" {
                            issues.push(ValidationError {
                                path: overlays_ptr.join("tag"),
                                message: "Narrator nodes are not supported in 'overlays'".to_string(),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some("Move narrator nodes into individual scenes to synchronize with speech.".to_string()),
                                scene: None,
                                scene_index: None,
                                node_id: node_val.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                                node_tag: Some("narrator".to_string()),
                                file: None,
                            });
                        }
                    }
                    validate_node(node_val, &overlays_ptr, None, None, &mut issues);
                    overlays_ptr.pop();
                }
            }
            None => {
                issues.push(ValidationError {
                    path: "/overlays".to_string(),
                    message: "Expected 'overlays' to be an array of nodes".to_string(),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Define overlays as: \"overlays\": [{\"tag\": \"img\", ...}]".to_string()),
                    scene: None,
                    scene_index: None,
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        }
    }

    // 4. Validate scenes array
    let scenes_arr = match root_obj.get("scenes").and_then(|v| v.as_array()) {
        Some(arr) => arr,
        None => {
            issues.push(ValidationError {
                path: "/scenes".to_string(),
                message: "Missing or invalid 'scenes' array".to_string(),
                severity: ValidationSeverity::Error,
                suggestion: Some("Provide at least one scene in \"scenes\": [{\"id\": \"scene1\", \"nodes\": [...]}]".to_string()),
                scene: None,
                scene_index: None,
                node_id: None,
                node_tag: None,
                file: None,
            });

            return ValidationReport::new(
                ValidationSummary {
                    title,
                    scenes: 0,
                    resolution: format!("{}x{}", width, height),
                    fps,
                    audio_tracks,
                },
                issues,
            );
        }
    };

    if scenes_arr.is_empty() {
        issues.push(ValidationError {
            path: "/scenes".to_string(),
            message: "'scenes' array must not be empty".to_string(),
            severity: ValidationSeverity::Error,
            suggestion: Some("Add at least one scene object to the project.".to_string()),
            scene: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
            file: None,
        });
    }

    let mut scene_ids: HashSet<String> = HashSet::new();

    for (s_idx, scene_val) in scenes_arr.iter().enumerate() {
        let mut scene_ptr = JsonPointer::root();
        scene_ptr.push("scenes");
        scene_ptr.push_index(s_idx);

        let scene_obj = match scene_val.as_object() {
            Some(obj) => obj,
            None => {
                issues.push(ValidationError {
                    path: scene_ptr.to_rfc6902(),
                    message: format!("Expected scene[{}] to be a JSON object", s_idx),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Define scene as {\"id\": \"intro\", \"nodes\": [...]}".to_string()),
                    scene: None,
                    scene_index: Some(s_idx),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
                continue;
            }
        };

        // Check if external ref scene
        let is_ref = scene_obj.contains_key("$ref") || scene_obj.contains_key("src");
        let scene_id = scene_obj.get("id").and_then(|v| v.as_str());

        if let Some(id) = scene_id {
            if scene_ids.contains(id) {
                issues.push(ValidationError {
                    path: scene_ptr.join("id"),
                    message: format!("Duplicate scene ID '{}'", id),
                    severity: ValidationSeverity::Error,
                    suggestion: Some(format!("Scene IDs must be unique across the project. Rename '{}'.", id)),
                    scene: Some(id.to_string()),
                    scene_index: Some(s_idx),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            } else {
                scene_ids.insert(id.to_string());
            }
        } else if !is_ref {
            issues.push(ValidationError {
                path: scene_ptr.join("id"),
                message: format!("Missing required property 'id' on scene[{}]", s_idx),
                severity: ValidationSeverity::Error,
                suggestion: Some(format!("Add a unique \"id\": \"scene_{}\"", s_idx + 1)),
                scene: None,
                scene_index: Some(s_idx),
                node_id: None,
                node_tag: None,
                file: None,
            });
        }

        // Validate that scene deserializes into typed struct so render / duration won't crash
        let mut check_scene_val = scene_val.clone();
        if !vars_map.is_empty() {
            crate::substitute_variables(&mut check_scene_val, &vars_map);
        }

        if is_ref {
            if let Err(e) = serde_json::from_value::<SceneReference>(check_scene_val) {
                issues.push(ValidationError {
                    path: scene_ptr.to_rfc6902(),
                    message: format!("Scene reference schema deserialization error: {}", e),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Verify that referenced scene parameters match expected types.".to_string()),
                    scene: scene_id.map(|s| s.to_string()),
                    scene_index: Some(s_idx),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        } else {
            if let Err(e) = serde_json::from_value::<Scene>(check_scene_val) {
                issues.push(ValidationError {
                    path: scene_ptr.to_rfc6902(),
                    message: format!("Scene schema deserialization error: {}", e),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Ensure node attributes, styles, and scene properties strictly match expected types.".to_string()),
                    scene: scene_id.map(|s| s.to_string()),
                    scene_index: Some(s_idx),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        }

        // Validate scene nodes
        if let Some(nodes_arr) = scene_obj.get("nodes").and_then(|v| v.as_array()) {
            let mut nodes_ptr = scene_ptr.clone();
            nodes_ptr.push("nodes");
            for (n_idx, node_val) in nodes_arr.iter().enumerate() {
                nodes_ptr.push_index(n_idx);
                validate_node(node_val, &nodes_ptr, scene_id, Some(s_idx), &mut issues);
                nodes_ptr.pop();
            }
        } else if !is_ref {
            issues.push(ValidationError {
                path: scene_ptr.join("nodes"),
                message: format!("Missing 'nodes' array on scene[{}]", s_idx),
                severity: ValidationSeverity::Warning,
                suggestion: Some("Add \"nodes\": [] to declare visual elements for this scene.".to_string()),
                scene: scene_id.map(|s| s.to_string()),
                scene_index: Some(s_idx),
                node_id: None,
                node_tag: None,
                file: None,
            });
        }

        // Validate timeline references and timing
        validate_scene_timeline_and_refs(scene_val, &scene_ptr, s_idx, &mut issues);

        // Progressive-choreography lints (faded spoilers pre-mounted at 0s)
        validate_scene_choreography(scene_val, &scene_ptr, s_idx, scene_id, &mut issues);

        // Shared-element Magic Move: duplicate morphIds inside one scene.
        check_duplicate_morph_ids(scene_val, &scene_ptr, s_idx, scene_id, &mut issues);
    }

    // Validate overlay IDs uniqueness and check collisions with scene IDs
    if let Some(overlays_val) = root_obj.get("overlays").and_then(|v| v.as_array()) {
        let mut overlay_ids: HashSet<String> = HashSet::new();
        for (o_idx, node_val) in overlays_val.iter().enumerate() {
            if let Some(id) = node_val.get("id").and_then(|v| v.as_str()) {
                let tag = node_val.get("tag").and_then(|v| v.as_str()).map(|s| s.to_string());
                if overlay_ids.contains(id) {
                    issues.push(ValidationError {
                        path: format!("/overlays/{}/id", o_idx),
                        message: format!("Duplicate overlay ID '{}'", id),
                        severity: ValidationSeverity::Error,
                        suggestion: Some(format!("Overlay IDs must be unique across the project. Rename '{}'.", id)),
                        scene: None,
                        scene_index: None,
                        node_id: Some(id.to_string()),
                        node_tag: tag.clone(),
                        file: None,
                    });
                } else {
                    overlay_ids.insert(id.to_string());
                }

                if scene_ids.contains(id) {
                    issues.push(ValidationError {
                        path: format!("/overlays/{}/id", o_idx),
                        message: format!("Overlay ID '{}' collides with an existing scene ID", id),
                        severity: ValidationSeverity::Error,
                        suggestion: Some(format!("Rename overlay ID '{}' to avoid ambiguous timeline references with scene '{}'.", id, id)),
                        scene: None,
                        scene_index: None,
                        node_id: Some(id.to_string()),
                        node_tag: tag,
                        file: None,
                    });
                }
            }
        }
    }

    let summary = ValidationSummary {
        title,
        scenes: scenes_arr.len(),
        resolution: format!("{}x{}", width, height),
        fps,
        audio_tracks,
    };

    check_ducking_has_narrator(root_obj, scenes_arr, &mut issues);
    validate_project_choreography(scenes_arr, &mut issues);

    super::style::validate_theme_guardrails(root, &mut issues);

    ValidationReport::new(summary, issues)
}

/// Shared-element Magic Move guardrail: `morphId` must be unique within a
/// single scene (recursing into `children`). Duplicates warn; the renderer
/// pairs the first occurrence in document order.
fn check_duplicate_morph_ids(
    scene_val: &Value,
    scene_ptr: &JsonPointer,
    scene_index: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    fn walk(
        nodes: &Value,
        ptr: &JsonPointer,
        seen: &mut std::collections::HashMap<String, String>,
        scene_id: Option<&str>,
        scene_index: usize,
        issues: &mut Vec<ValidationError>,
    ) {
        let arr = match nodes.as_array() {
            Some(a) => a,
            None => return,
        };
        for (i, n) in arr.iter().enumerate() {
            let mut node_ptr = ptr.clone();
            node_ptr.push_index(i);
            if let Some(mid) = n
                .get("morphId")
                .or_else(|| n.get("morph_id"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                if let Some(first_path) = seen.get(mid) {
                    issues.push(ValidationError {
                        path: node_ptr.join("morphId"),
                        message: format!(
                            "Duplicate morphId '{}' in scene '{}' (first at {}); Magic Move pairs the first occurrence",
                            mid,
                            scene_id.unwrap_or("untitled"),
                            first_path,
                        ),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some(
                            "Give each shared element a unique morphId within its scene.".to_string(),
                        ),
                        scene: scene_id.map(|s| s.to_string()),
                        scene_index: Some(scene_index),
                        node_id: n.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()),
                        node_tag: n.get("tag").and_then(|v| v.as_str()).map(|s| s.to_string()),
                        file: None,
                    });
                } else {
                    seen.insert(mid.to_string(), node_ptr.join("morphId"));
                }
            }
            if let Some(children) = n.get("children") {
                let mut child_ptr = node_ptr.clone();
                child_ptr.push("children");
                walk(children, &child_ptr, seen, scene_id, scene_index, issues);
            }
        }
    }

    if let Some(nodes) = scene_val.get("nodes") {
        let mut ptr = scene_ptr.clone();
        ptr.push("nodes");
        let mut seen = std::collections::HashMap::new();
        walk(nodes, &ptr, &mut seen, scene_id, scene_index, issues);
    }
}
/// Warn when sidechain ducking is configured but no narrator exists to duck
/// under: `project.audio[]` tracks or `audio` nodes with a truthy `ducking`
/// key while no scene contains a `narrator` node.
fn check_ducking_has_narrator(root: &serde_json::Map<String, Value>, scenes: &[Value], issues: &mut Vec<ValidationError>) {
    fn truthy_ducking(v: &Value) -> bool {
        match v.get("ducking") {
            Some(Value::Bool(b)) => *b,
            Some(Value::Object(_)) => true,
            _ => false,
        }
    }
    fn walk(nodes: &Value, has_narrator: &mut bool, has_ducking: &mut bool, duck_path: &mut Option<String>, path: &str) {
        let arr = match nodes.as_array() {
            Some(a) => a,
            None => return,
        };
        for (i, n) in arr.iter().enumerate() {
            let tag = n.get("tag").and_then(|v| v.as_str()).unwrap_or("");
            if tag == "narrator" {
                *has_narrator = true;
            }
            if tag == "audio" {
                if let Some(attrs) = n.get("attrs") {
                    if truthy_ducking(attrs) && duck_path.is_none() {
                        *has_ducking = true;
                        *duck_path = Some(format!("{}/{}/attrs/ducking", path, i));
                    }
                }
            }
            if let Some(children) = n.get("children") {
                walk(children, has_narrator, has_ducking, duck_path, &format!("{}/{}/children", path, i));
            }
        }
    }

    let mut has_narrator = false;
    let mut has_ducking = false;
    let mut duck_path: Option<String> = None;

    // Project-level tracks.
    let tracks: Vec<&Value> = match root.get("audio") {
        Some(Value::Array(arr)) => arr.iter().collect(),
        Some(obj @ Value::Object(_)) => vec![obj],
        _ => vec![],
    };
    for (i, t) in tracks.iter().enumerate() {
        if truthy_ducking(t) && duck_path.is_none() {
            has_ducking = true;
            duck_path = Some(format!("/audio/{}/ducking", i));
        }
    }

    // Scene nodes (narrators live here; overlays forbid them).
    for (s_idx, scene) in scenes.iter().enumerate() {
        if let Some(nodes) = scene.get("nodes") {
            walk(nodes, &mut has_narrator, &mut has_ducking, &mut duck_path, &format!("/scenes/{}/nodes", s_idx));
        }
    }

    if has_ducking && !has_narrator {
        issues.push(ValidationError {
            path: duck_path.unwrap_or_else(|| "/audio".to_string()),
            message: "Sidechain ducking is configured but no 'narrator' node exists — nothing will trigger the dip".to_string(),
            severity: ValidationSeverity::Warning,
            suggestion: Some("Add a 'narrator' node (voiceover) to the scene, or remove the 'ducking' key if the bed should play flat.".to_string()),
            scene: None,
            scene_index: None,
            node_id: None,
            node_tag: None,
            file: None,
        });
    }
}
