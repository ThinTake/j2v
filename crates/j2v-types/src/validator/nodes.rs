use serde_json::Value;

use super::fuzzy::{find_best_match, KNOWN_CSS_PROPERTIES, KNOWN_TAGS};
use super::issue::{format_node_label, ValidationError, ValidationSeverity};
use super::pointer::JsonPointer;
use super::style::validate_style_object;

const STANDARD_NODE_FIELDS: &[&str] = &[
    "tag",
    "id",
    "role",
    "surface",
    "morphId",
    "morph_id",
    "start",
    "duration",
    "end",
    "triggerBy",
    "content",
    "attrs",
    "style",
    "animationIn",
    "animationOut",
    "animations",
    "children",
    "transition",
    "slot",
    "props",
    "onFrame",
    "frameExprs",
    "bakedFrames",
    "script",
    "_words",
    "raw",
    "unprocessed",
    "allowOverflow",
    "allow_overflow",
];

const COMMON_MISPLACED_ATTRS: &[&str] = &[
    "src", "alt", "href", "volume", "loop", "controls", "lang", "value", "math", "mathStates", "mathState", "mathTransition", "scene", "objects", "gltf",
    "commands", "events", "preset", "count",
];

pub fn validate_node(
    node_val: &Value,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    issues: &mut Vec<ValidationError>,
) {
    let node_obj = match node_val.as_object() {
        Some(obj) => obj,
        None => {
            issues.push(ValidationError {
                path: ptr.to_rfc6902(),
                message: "Expected node to be a JSON object".to_string(),
                severity: ValidationSeverity::Error,
                suggestion: Some("Define node as an object: {\"tag\": \"div\", \"children\": [...]}".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: None,
                node_tag: None,
                file: None,
            });
            return;
        }
    };

    let node_id = node_obj.get("id").and_then(|v| v.as_str());

    // 1. Tag validation
    let tag = match node_obj.get("tag").and_then(|v| v.as_str()) {
        Some(t) => t.trim(),
        None => {
            let message = if let Some(id) = node_id.filter(|s| !s.trim().is_empty()) {
                format!("Missing required property 'tag' on node '#{}'", id.trim())
            } else {
                "Missing required property 'tag' on node".to_string()
            };
            issues.push(ValidationError {
                path: ptr.join("tag"),
                message,
                severity: ValidationSeverity::Error,
                suggestion: Some("Add a valid node tag (e.g., \"tag\": \"div\", \"tag\": \"p\", \"tag\": \"h1\", \"tag\": \"video\")".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: None,
                file: None,
            });
            return;
        }
    };

    let node_label = format_node_label(Some(tag), node_id);

    // Check if tag is known
    if !KNOWN_TAGS.contains(&tag) {
        let suggestion = if let Some(best) = find_best_match(tag, KNOWN_TAGS, 3) {
            Some(format!("Did you mean '{}'?", best))
        } else {
            Some("Check documentation for supported J2V node tags.".to_string())
        };

        let message = if let Some(id) = node_id.filter(|s| !s.trim().is_empty()) {
            format!("Unknown node tag '{}' on node '#{}'", tag, id.trim())
        } else {
            format!("Unknown node tag '{}'", tag)
        };

        issues.push(ValidationError {
            path: ptr.join("tag"),
            message,
            severity: ValidationSeverity::Warning,
            suggestion,
            scene: scene.map(|s| s.to_string()),
            scene_index,
            node_id: node_id.map(|s| s.to_string()),
            node_tag: Some(tag.to_string()),
            file: None,
        });
    }

    // 2. Check for misplaced keys at node root
    for (key, _val) in node_obj {
        if STANDARD_NODE_FIELDS.contains(&key.as_str()) {
            continue;
        }

        let key_ptr = ptr.join(key);

        // Check if it's an attribute that belongs in 'attrs'
        if COMMON_MISPLACED_ATTRS.contains(&key.as_str()) {
            issues.push(ValidationError {
                path: key_ptr,
                message: format!("Attribute '{}' found at root of {} instead of inside 'attrs'", key, node_label),
                severity: ValidationSeverity::Error,
                suggestion: Some(format!("Move '{}' into the 'attrs' object: \"attrs\": {{\"{}\": ...}}", key, key)),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(tag.to_string()),
                file: None,
            });
            continue;
        }

        // Check if it's a CSS property that belongs in 'style'
        if KNOWN_CSS_PROPERTIES.contains(&key.as_str()) || key.contains('-') {
            issues.push(ValidationError {
                path: key_ptr,
                message: format!("Style property '{}' found at root of {} instead of inside 'style'", key, node_label),
                severity: ValidationSeverity::Error,
                suggestion: Some(format!("Move '{}' into the 'style' object: \"style\": {{\"{}\": ...}}", key, key)),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(tag.to_string()),
                file: None,
            });
            continue;
        }

        if tag == "col" && key == "span" {
            issues.push(ValidationError {
                path: key_ptr,
                message: format!("Property 'span' on {} is inert in the native engine; column spanning should be configured via 'attrs.colspan' on table cells ('th' / 'td')", node_label),
                severity: ValidationSeverity::Warning,
                suggestion: Some("Use 'colspan' on cell elements instead or define individual 'col' entries for each column.".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(tag.to_string()),
                file: None,
            });
            continue;
        }

        // General unrecognized key
        issues.push(ValidationError {
            path: key_ptr,
            message: format!("Unrecognized property '{}' on {} node", key, node_label),
            severity: ValidationSeverity::Warning,
            suggestion: Some("Custom node-specific properties must be placed inside 'attrs'.".to_string()),
            scene: scene.map(|s| s.to_string()),
            scene_index,
            node_id: node_id.map(|s| s.to_string()),
            node_tag: Some(tag.to_string()),
            file: None,
        });
    }

    // 3. Tag-specific attribute constraints
    let attrs = node_obj.get("attrs").and_then(|v| v.as_object());
    let content = node_obj.get("content").and_then(|v| v.as_str());
    let children = node_obj.get("children").and_then(|v| v.as_array());

    match tag {
        "video" | "img" => {
            let has_src = attrs.and_then(|a| a.get("src")).is_some();
            if !has_src {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("Missing required attribute 'src' for {} node", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some(format!("Add 'attrs.src' with the file path or URL to the asset: \"attrs\": {{\"src\": \"assets/sample.{}\"}}", if tag == "video" { "mp4" } else { "png" })),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "audio" => {
            let has_src = attrs
                .and_then(|a| a.get("src"))
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            let sfx_parse = attrs.map(|a| {
                let map: std::collections::HashMap<String, serde_json::Value> = a
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                crate::sfx::SfxSpec::parse_attrs(&map)
            });
            let sfx_spec = match sfx_parse {
                Some(Ok(Some(spec))) => Some(spec),
                Some(Err(e)) => {
                    let suggestion = match &e {
                        crate::sfx::SfxError::UnknownName { suggestion, .. } => {
                            let valid = crate::sfx::sfx_names().join(", ");
                            format!("Unknown sound effect.{} Valid: {}.", suggestion, valid)
                        }
                        crate::sfx::SfxError::InvalidParam { param, reason } => {
                            format!("Invalid '{}': {}.", param, reason)
                        }
                    };
                    issues.push(ValidationError {
                        path: ptr.join("attrs"),
                        message: format!("Invalid procedural sound effect on {}: {}", node_label, e),
                        severity: ValidationSeverity::Error,
                        suggestion: Some(suggestion),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                    None
                }
                None | Some(Ok(None)) => None,
            };
            let has_sfx = sfx_spec.as_ref().is_some()
                || attrs
                    .and_then(|a| a.get("sfx"))
                    .and_then(|v| v.as_str())
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false);
            if !has_src && sfx_spec.is_none() {
                let sfx_mentioned = attrs
                    .and_then(|a| a.get("sfx"))
                    .is_some();
                if sfx_mentioned {
                    // Error already emitted above; skip the generic message.
                } else {
                    issues.push(ValidationError {
                        path: ptr.join("attrs"),
                        message: format!("Missing required attribute 'src' or 'sfx' for {} node", node_label),
                        severity: ValidationSeverity::Error,
                        suggestion: Some("Add a file source (\"attrs\": {\"src\": \"audio/track.mp3\"}) or a procedural effect (\"attrs\": {\"sfx\": \"whoosh\"}). Valid sfx: click, pop, tick, typing, whoosh, chime, success, error, thud, shutter, swoosh, ding, riser, notification, keypress.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
            if has_src && has_sfx {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("Both 'src' and 'sfx' on {} node; 'src' wins and 'sfx' is ignored", node_label),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some("Remove one: keep 'src' for file audio or 'sfx' for procedural audio.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if sfx_spec.is_some() {
                if let Some(note) = attrs.and_then(|a| {
                    let map: std::collections::HashMap<String, serde_json::Value> = a
                        .iter()
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect();
                    crate::sfx::sfx_out_of_range_note(&map)
                }) {
                    issues.push(ValidationError {
                        path: ptr.join("attrs"),
                        message: format!("Procedural sound effect on {}: {}", node_label, note),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Values are clamped at render time; adjust them to be within range to silence this warning.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
        }
        "qrcode" => {
            let has_value = attrs.map(|a| a.contains_key("text") || a.contains_key("value")).unwrap_or(false)
                || content.is_some();
            if !has_value {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("Missing required attribute 'text' for {} node", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Add 'attrs.text' with the text or URL to encode: \"attrs\": {\"text\": \"https://example.com\"}".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "math" | "typst" => {
            let formula_opt = attrs
                .and_then(|a| {
                    a.get("math")
                        .or_else(|| a.get("formula"))
                        .or_else(|| a.get("code"))
                        .and_then(|v| v.as_str())
                })
                .or(content)
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let states_value = attrs.and_then(|a| a.get("mathStates"));
            let states = states_value.and_then(Value::as_array);
            let has_states = states.is_some_and(|states| !states.is_empty());
            let has_state_controls = attrs
                .is_some_and(|a| a.contains_key("mathState") || a.contains_key("mathTransition"));

            if formula_opt.is_none() && !has_states {
                issues.push(ValidationError {
                    path: ptr.to_rfc6902(),
                    message: format!("Missing mathematical equation for {} node", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Provide LaTeX via 'content' / 'attrs.math', or an array of equations via 'attrs.mathStates': \"attrs\": {\"mathStates\": [\"x=1\", \"x=2\"]}".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }

            if let Some(formula) = formula_opt {
                let mut formula_ptr = ptr.clone();
                if content.is_some_and(|s| !s.trim().is_empty()) {
                    formula_ptr.push("content");
                } else if attrs.is_some_and(|a| a.contains_key("math")) {
                    formula_ptr.push("attrs");
                    formula_ptr.push("math");
                } else if attrs.is_some_and(|a| a.contains_key("formula")) {
                    formula_ptr.push("attrs");
                    formula_ptr.push("formula");
                } else {
                    formula_ptr.push("attrs");
                    formula_ptr.push("code");
                }
                validate_math_formula(
                    formula,
                    &formula_ptr,
                    scene,
                    scene_index,
                    node_id,
                    tag,
                    issues,
                );
                if has_states {
                    issues.push(ValidationError {
                        path: format!("{}/attrs/mathStates", ptr.to_rfc6902()),
                        message: "Both a static formula and 'mathStates' are supplied; 'mathStates' is authoritative".to_string(),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Remove the static formula or remove 'mathStates'.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }

            if states_value.is_some() {
                let mut states_ptr = ptr.clone();
                states_ptr.push("attrs");
                states_ptr.push("mathStates");
                if let Some(states) = states {
                    if states.is_empty() {
                        issues.push(ValidationError {
                            path: states_ptr.to_rfc6902(),
                            message: "'mathStates' must contain at least one equation".to_string(),
                            severity: ValidationSeverity::Error,
                            suggestion: Some(
                                "Add one or more non-empty LaTeX strings.".to_string(),
                            ),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                    for (index, state) in states.iter().enumerate() {
                        let mut state_ptr = states_ptr.clone();
                        state_ptr.push_index(index);
                        match state.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                            Some(formula) => validate_math_formula(
                                formula,
                                &state_ptr,
                                scene,
                                scene_index,
                                node_id,
                                tag,
                                issues,
                            ),
                            None => issues.push(ValidationError {
                                path: state_ptr.to_rfc6902(),
                                message: "Each 'mathStates' entry must be a non-empty LaTeX string"
                                    .to_string(),
                                severity: ValidationSeverity::Error,
                                suggestion: Some(
                                    "Use a string such as \"\\\\frac{a}{b}\".".to_string(),
                                ),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            }),
                        }
                    }
                } else {
                    issues.push(ValidationError {
                        path: states_ptr.to_rfc6902(),
                        message: "'mathStates' must be an array of LaTeX strings".to_string(),
                        severity: ValidationSeverity::Error,
                        suggestion: Some("Use: \"mathStates\": [\"x=1\", \"x=2\"]".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }

            if let Some(attrs) = attrs {
                if let Some(value) = attrs.get("mathState") {
                    let is_dynamic = value.as_str().is_some_and(is_math_dynamic_expr);
                    if !is_dynamic {
                        let parsed = match value {
                            Value::Number(number) => number.as_f64(),
                            Value::String(text) => text.trim().parse::<f64>().ok(),
                            _ => None,
                        };
                        match parsed.filter(|v| v.is_finite()) {
                            Some(state) => {
                                if let Some(states) = states {
                                    let max = states.len().saturating_sub(1) as f64;
                                    if state < 0.0 || state > max {
                                        issues.push(ValidationError {
                                            path: format!("{}/attrs/mathState", ptr.to_rfc6902()),
                                            message: format!("'mathState' {} is outside 0..={}", state, max),
                                            severity: ValidationSeverity::Warning,
                                            suggestion: Some("The renderer clamps the value, but authoring within range avoids surprises.".to_string()),
                                            scene: scene.map(|s| s.to_string()),
                                            scene_index,
                                            node_id: node_id.map(|s| s.to_string()),
                                            node_tag: Some(tag.to_string()),
                                            file: None,
                                        });
                                    }
                                }
                            }
                            None => issues.push(ValidationError {
                                path: format!("{}/attrs/mathState", ptr.to_rfc6902()),
                                message: "'mathState' must be a finite number".to_string(),
                                severity: ValidationSeverity::Error,
                                suggestion: Some("Use 0 for the first state, 1 for the second, or a fractional value to morph.".to_string()),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            }),
                        }
                    }
                }
                if let Some(value) = attrs.get("mathTransition") {
                    if !value.as_str().is_some_and(is_math_dynamic_expr) {
                        validate_math_transition(value, ptr, scene, scene_index, node_id, tag, issues);
                    }
                }
                if has_state_controls && !has_states {
                    issues.push(ValidationError {
                        path: ptr.join("attrs"),
                        message:
                            "'mathState' / 'mathTransition' have no effect without 'mathStates'"
                                .to_string(),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some(
                            "Add 'mathStates' or remove the state controls.".to_string(),
                        ),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
        }
        "3d" => {
            let has_def = attrs.map(|a| {
                a.contains_key("scene")
                    || a.contains_key("objects")
                    || a.contains_key("gltf")
                    || a.contains_key("src")
                    || a.contains_key("model")
                    || a.contains_key("primitive")
            }).unwrap_or(false) || content.is_some();
            if !has_def {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("Missing 3D scene definition for {} node", node_label),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some("Add 'attrs.src' (or 'attrs.gltf'), 'attrs.scene', 'attrs.primitive', or 'attrs.objects' with 3D model or shape parameters.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "rich-code" => {
            let has_code = attrs.and_then(|a| a.get("code")).is_some()
                || attrs.and_then(|a| a.get("codeSteps")).is_some()
                || content.is_some();
            if !has_code {
                issues.push(ValidationError {
                    path: ptr.to_rfc6902(),
                    message: format!("Missing code content for {} node", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Provide code content via 'attrs.code', 'attrs.codeSteps', or 'content'.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "narrator" => {
            let has_text = attrs
                .and_then(|a| a.get("text").and_then(|v| v.as_str()))
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
                || content.map(|s| !s.trim().is_empty()).unwrap_or(false);
            let src_val = attrs
                .and_then(|a| a.get("src").and_then(|v| v.as_str()))
                .map(str::trim)
                .unwrap_or("");
            let has_src = !src_val.is_empty();
            if !has_text && !has_src {
                issues.push(ValidationError {
                    path: ptr.to_rfc6902(),
                    message: format!("Missing text or audio source for {} node", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Provide 'attrs.text' (or node content) for TTS narration (omit 'attrs.src'), or set 'attrs.src' alone for a pre-recorded audio file.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if let Some(a) = attrs {
                if has_src {
                    let src_norm = src_val.replace('\\', "/").to_ascii_lowercase();
                    let file_name = src_norm.rsplit('/').next().unwrap_or(&src_norm);
                    let looks_like_preview_or_tts_cache =
                        (file_name.starts_with("preview-") && file_name.ends_with(".wav"))
                            || src_norm == "assets/tts"
                            || src_norm.starts_with("assets/tts/")
                            || src_norm.contains("/assets/tts/")
                            || file_name.strip_suffix(".wav").is_some_and(|stem| {
                                stem.rsplit_once("-hash_")
                                    .is_some_and(|(_, h)| {
                                        h.len() >= 8 && h.bytes().all(|b| b.is_ascii_hexdigit())
                                    })
                                    || (stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit()))
                            });
                    let has_tts_params = ["model", "voice", "pitch"].iter().any(|k| {
                        a.get(*k)
                            .map(|v| match v {
                                Value::String(s) => !s.trim().is_empty(),
                                Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
                                _ => !v.is_null(),
                            })
                            .unwrap_or(false)
                    });
                    if looks_like_preview_or_tts_cache {
                        issues.push(ValidationError {
                            path: format!("{}/attrs/src", ptr.to_rfc6902()),
                            message: format!(
                                "Narrator {} sets 'attrs.src' to a preview or generated TTS cache file ('{}'), which disables TTS synthesis",
                                node_label, src_val
                            ),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some("Remove 'attrs.src' so J2V synthesizes TTS from 'attrs.text' and caches it automatically in assets/tts/. `preview_voice` is only for auditioning voice/language selection.".to_string()),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    } else if has_tts_params {
                        issues.push(ValidationError {
                            path: format!("{}/attrs/src", ptr.to_rfc6902()),
                            message: format!(
                                "Narrator {} specifies both 'attrs.src' and TTS parameters (model/voice/pitch); 'attrs.src' bypasses TTS synthesis",
                                node_label
                            ),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some("For TTS narration, omit 'attrs.src' and provide only 'attrs.text' with 'model'/'voice'. Keep 'attrs.src' (and remove model/voice/pitch) only for pre-recorded audio files.".to_string()),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                }
                if a.contains_key("duration") {
                    issues.push(ValidationError {
                        path: format!("{}/attrs/duration", ptr.to_rfc6902()),
                        message: format!("Deprecated 'attrs.duration' on {node_label}"),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use 'attrs.speechDuration' for explicit speech duration override.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
                validate_narrator_voice(a, ptr, scene, scene_index, node_id, tag, issues);
                if let Some(pace) = a.get("pace").and_then(|v| v.as_f64()) {
                    if pace < 0.1 || pace > 5.0 {
                        issues.push(ValidationError {
                            path: format!("{}/attrs/pace", ptr.to_rfc6902()),
                            message: format!("Narrator pace {} out of range [0.1, 5.0] on {}", pace, node_label),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some("Keep pace within normal speech range 0.5 to 2.0 (1.0 is normal).".to_string()),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                }
                if let Some(pitch) = a.get("pitch").and_then(|v| v.as_f64()) {
                    if pitch < -1.0 || pitch > 1.0 {
                        issues.push(ValidationError {
                            path: format!("{}/attrs/pitch", ptr.to_rfc6902()),
                            message: format!("Narrator pitch {} out of recommended range [-1.0, 1.0] on {}", pitch, node_label),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some("Keep pitch adjustment within [-0.5, 0.5].".to_string()),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                }
            }
        }
        "counter" => {
            if let Some(a) = attrs {
                if a.contains_key("duration") {
                    issues.push(ValidationError {
                        path: format!("{}/attrs/duration", ptr.to_rfc6902()),
                        message: format!("Deprecated 'attrs.duration' on {node_label}"),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use 'attrs.rollDuration' for the count-up animation length (e.g. \"attrs\": {\"rollDuration\": \"1.2s\"}).".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
            if let Some(dur_val) = node_obj.get("duration").and_then(|v| v.as_str()) {
                if !dur_val.trim().starts_with("until:") && node_obj.get("animationOut").is_none() {
                    issues.push(ValidationError {
                        path: ptr.join("duration"),
                        message: format!("Node {node_label} specifies root 'duration: {dur_val}' which will unmount it from the stage"),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Did you mean 'attrs.rollDuration'? Set node 'duration: \"until:voice@end + 0.5s\"' or omit duration to keep the node on stage.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
        }
        "progress" => {
            if let Some(a) = attrs {
                if a.contains_key("duration") {
                    issues.push(ValidationError {
                        path: format!("{}/attrs/duration", ptr.to_rfc6902()),
                        message: format!("Deprecated 'attrs.duration' on {node_label}"),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use 'attrs.fillDuration' for the progress fill animation length (e.g. \"attrs\": {\"fillDuration\": \"1.5s\"}).".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
            if let Some(dur_val) = node_obj.get("duration").and_then(|v| v.as_str()) {
                if !dur_val.trim().starts_with("until:") && node_obj.get("animationOut").is_none() {
                    issues.push(ValidationError {
                        path: ptr.join("duration"),
                        message: format!("Node {node_label} specifies root 'duration: {dur_val}' which will unmount it from the stage"),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Did you mean 'attrs.fillDuration'? Set node 'duration: \"until:voice@end + 0.5s\"' or omit duration to keep the node on stage.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
        }
        "chart" => {
            if let Some(a) = attrs {
                if a.contains_key("duration") {
                    issues.push(ValidationError {
                        path: format!("{}/attrs/duration", ptr.to_rfc6902()),
                        message: format!("Deprecated 'attrs.duration' on {node_label}"),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use 'attrs.drawDuration' for the chart draw animation length.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
            if attrs.and_then(|a| a.get("src")).is_some() && attrs.and_then(|a| a.get("data")).is_none() {
                issues.push(ValidationError {
                    path: format!("{}/attrs/src", ptr.to_rfc6902()),
                    message: format!("{} attrs.src is not supported in the native engine", node_label),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some("Provide chart series inline using 'attrs.data': [{ label, value }, ...].".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "callout" => {
            let has_text = attrs
                .and_then(|a| a.get("text").and_then(|v| v.as_str()))
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
                || content.map(|s| !s.trim().is_empty()).unwrap_or(false);
            if !has_text {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("Missing required attribute 'text' for {} node", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Provide 'attrs.text' with the callout message: \"attrs\": {\"text\": \"Label\", \"target\": \"#box\"}.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            let has_target = attrs.and_then(|a| a.get("target")).is_some();
            let has_xy = attrs.and_then(|a| a.get("x")).is_some() && attrs.and_then(|a| a.get("y")).is_some();
            if !has_target && !has_xy {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("{} node requires either 'target' (e.g. \"target\": \"#box\") or both 'x' and 'y' coordinates", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Add 'attrs.target' to anchor to an element, or specify 'attrs.x' and 'attrs.y'.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "cursor" => {
            let has_waypoints = attrs
                .and_then(|a| a.get("waypoints").and_then(|v| v.as_array()))
                .map(|w| !w.is_empty())
                .unwrap_or(false);
            let has_target = attrs.and_then(|a| a.get("target")).is_some();
            let has_xy = attrs.and_then(|a| a.get("x")).is_some() || attrs.and_then(|a| a.get("y")).is_some();
            if !has_waypoints && !has_target && !has_xy {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("{} has no waypoints, target, or x/y coordinates defined", node_label),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some("Provide 'attrs.waypoints' with animation steps, or 'attrs.target' to anchor the cursor to an element.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        "presenter" => {
            let has_actions = attrs
                .and_then(|a| a.get("actions").and_then(|v| v.as_array()))
                .map(|w| !w.is_empty())
                .unwrap_or(false);
            if !has_actions {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("{} has no actions defined", node_label),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some("Provide 'attrs.actions' with presenter gestures (e.g. {\"do\": \"point\", \"target\": \"#card\"}).".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if let Some(arr) = attrs.and_then(|a| a.get("actions")).and_then(|v| v.as_array()) {
                let valid_verbs = [
                    "point", "tap", "trace", "circle", "box", "underline", "bracket", "cross",
                    "connect", "rest",
                ];
                let valid_tools = [
                    "pencil", "pointer", "default", "laser", "highlighter", "none",
                ];
                let tool_issue = |path: String, value: &str| ValidationError {
                    path,
                    message: format!("Unknown presenter tool '{value}' on {node_label}"),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some(
                        "Use one of: pencil, pointer, default, laser, highlighter, none.".to_string(),
                    ),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                };
                if let Some(node_tool) = attrs
                    .and_then(|a| a.get("tool"))
                    .and_then(|v| v.as_str())
                {
                    if !valid_tools.contains(&node_tool.trim().to_ascii_lowercase().as_str()) {
                        issues.push(tool_issue(format!("{}/tool", ptr.join("attrs")), node_tool));
                    }
                }
                for (a_idx, act) in arr.iter().enumerate() {
                    let base = format!("{}/attrs/actions/{}", ptr.to_rfc6902(), a_idx);
                    if let Some(do_val) = act.get("do").and_then(|v| v.as_str()) {
                        if !valid_verbs.contains(&do_val.trim().to_ascii_lowercase().as_str()) {
                            issues.push(ValidationError {
                                path: format!("{base}/do"),
                                message: format!("Unknown presenter verb '{do_val}' on {node_label}"),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some("Use one of: point, tap, trace, circle, box, underline, bracket, cross, connect, rest.".to_string()),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            });
                        }
                    }
                    if let Some(tool_val) = act.get("tool").and_then(|v| v.as_str()) {
                        if !valid_tools.contains(&tool_val.trim().to_ascii_lowercase().as_str()) {
                            issues.push(tool_issue(format!("{base}/tool"), tool_val));
                        }
                    }
                }
            }
        }
        "table" => {
            if let Some(ch) = children {
                for (c_idx, child_val) in ch.iter().enumerate() {
                    if let Some(ch_tag) = child_val.get("tag").and_then(|v| v.as_str()) {
                        if !matches!(ch_tag, "tr" | "thead" | "tbody" | "tfoot" | "caption" | "colgroup" | "col") {
                            issues.push(ValidationError {
                                path: format!("{}/children/{}", ptr.to_rfc6902(), c_idx),
                                message: format!("Direct children of {} must be 'tr', 'thead', 'tbody', 'tfoot', 'caption', 'colgroup', or 'col', but found '{}'", node_label, ch_tag),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some("Place row and section content inside 'tr' rows or table sections.".to_string()),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            });
                        }
                    }
                }
            }
        }
        "col" => {
            if let Some(a) = attrs {
                if a.contains_key("span") {
                    issues.push(ValidationError {
                        path: ptr.join("attrs/span"),
                        message: format!("Property 'span' on {} is inert in the native engine; column spanning should be configured via 'attrs.colspan' on table cells ('th' / 'td')", node_label),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use 'colspan' on cell elements instead or define individual 'col' entries for each column.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
        }
        "tr" => {
            if let Some(ch) = children {
                for (c_idx, child_val) in ch.iter().enumerate() {
                    if let Some(ch_tag) = child_val.get("tag").and_then(|v| v.as_str()) {
                        if ch_tag != "th" && ch_tag != "td" {
                            issues.push(ValidationError {
                                path: format!("{}/children/{}", ptr.to_rfc6902(), c_idx),
                                message: format!("Direct children of {} must be 'th' or 'td' cells, but found '{}'", node_label, ch_tag),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some("Wrap contents inside 'td' or 'th' cells.".to_string()),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            });
                        }
                    }
                }
            }
        }
        "particles" => {
            if content.is_some() {
                issues.push(ValidationError {
                    path: ptr.join("content"),
                    message: format!("{} is canvas-rendered and cannot have content.", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Remove 'content' from 'particles' node.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if children.map(|c| !c.is_empty()).unwrap_or(false) {
                issues.push(ValidationError {
                    path: ptr.join("children"),
                    message: format!("{} is canvas-rendered and cannot have children.", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Remove 'children' from 'particles' node.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if let Some(attrs_obj) = attrs {
                if let Some(shapes_val) = attrs_obj.get("shapes").and_then(|v| v.as_array()) {
                    for s in shapes_val {
                        if let Some(shape_str) = s.as_str() {
                            if shape_str != "rect" && shape_str != "circle" {
                                issues.push(ValidationError {
                                    path: ptr.join("attrs/shapes"),
                                    message: format!("Unknown particle shape \"{}\". Use \"rect\" and/or \"circle\".", shape_str),
                                    severity: ValidationSeverity::Error,
                                    suggestion: Some("Use [\"rect\"] or [\"circle\"].".to_string()),
                                    scene: scene.map(|s| s.to_string()),
                                    scene_index,
                                    node_id: node_id.map(|s| s.to_string()),
                                    node_tag: Some(tag.to_string()),
                                    file: None,
                                });
                                break;
                            }
                        }
                    }
                }
                if let Some(preset_val) = attrs_obj.get("preset").and_then(|v| v.as_str()) {
                    let known_presets = ["confetti", "sparkles", "snow", "embers", "bubbles"];
                    if !known_presets.contains(&preset_val) {
                        issues.push(ValidationError {
                            path: ptr.join("attrs/preset"),
                            message: format!("Unknown particle preset \"{}\". Supported presets: confetti, sparkles, snow, embers, bubbles.", preset_val),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some("Use one of: confetti, sparkles, snow, embers, bubbles.".to_string()),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                }
            }
        }
        "terminal" => {
            if content.is_some() {
                issues.push(ValidationError {
                    path: ptr.join("content"),
                    message: format!("{} renders its own screen and cannot have content.", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Remove 'content' from 'terminal' node.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if children.map(|c| !c.is_empty()).unwrap_or(false) {
                issues.push(ValidationError {
                    path: ptr.join("children"),
                    message: format!("{} renders its own screen and cannot have children.", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Remove 'children' from 'terminal' node.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            let has_src = attrs.and_then(|a| a.get("src")).and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
            let has_events = attrs.and_then(|a| a.get("events")).and_then(|v| v.as_array()).map(|arr| !arr.is_empty()).unwrap_or(false);
            let has_commands = attrs.and_then(|a| a.get("commands")).and_then(|v| v.as_array()).map(|arr| !arr.is_empty()).unwrap_or(false);

            if !has_src && !has_events && !has_commands {
                issues.push(ValidationError {
                    path: ptr.join("attrs"),
                    message: format!("{} needs at least one of attrs.src (.cast file), attrs.events (inline [time, code, data] tuples), or attrs.commands (scripted [{{ cmd, output }}]).", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Add 'attrs.commands' with scripted commands, 'attrs.events' with asciicast tuples, or 'attrs.src' with a .cast URL.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            if let Some(cmd_arr) = attrs.and_then(|a| a.get("commands")).and_then(|v| v.as_array()) {
                for (c_i, c_val) in cmd_arr.iter().enumerate() {
                    let cmd_str = c_val.as_object().and_then(|o| o.get("cmd")).and_then(|v| v.as_str());
                    if cmd_str.map(|s| s.is_empty()).unwrap_or(true) {
                        issues.push(ValidationError {
                            path: format!("{}/commands/{}/cmd", ptr.join("attrs"), c_i),
                            message: format!("Each command in {} needs a non-empty 'cmd' string.", node_label),
                            severity: ValidationSeverity::Error,
                            suggestion: Some("Add \"cmd\": \"git status\" to the command object.".to_string()),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                }
            }
        }
        "icon" => {
            if let Some(c) = content {
                if !c.trim().is_empty() {
                    issues.push(ValidationError {
                        path: ptr.join("content"),
                        message: format!("{} ignores 'content'; use attrs.name.", node_label),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Remove 'content' from 'icon' node.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
            if children.map(|c| !c.is_empty()).unwrap_or(false) {
                issues.push(ValidationError {
                    path: ptr.join("children"),
                    message: format!("{} is a leaf node and cannot have children.", node_label),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Remove 'children' from 'icon' node; put siblings in a container.".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
            let set_raw = attrs
                .and_then(|a| a.get("set"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let name_raw = attrs
                .and_then(|a| a.get("name"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let variant_raw = attrs
                .and_then(|a| a.get("variant"))
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());

            // Unknown attrs keys.
            if let Some(attrs_obj) = attrs {
                let known = ["set", "name", "variant", "size", "color", "strokeWidth", "draw", "step", "progress"];
                for key in attrs_obj.keys() {
                    if !known.contains(&key.as_str())
                        && !crate::validator::fuzzy::KNOWN_CSS_PROPERTIES.contains(&key.as_str())
                    {
                        let suggestion = crate::validator::fuzzy::find_best_match(
                            key,
                            &known,
                            2,
                        );
                        issues.push(ValidationError {
                            path: format!("{}/{}", ptr.join("attrs"), key),
                            message: format!("Unknown attribute '{key}' for {node_label}."),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some(match suggestion {
                                Some(s) => format!("Did you mean '{s}'?"),
                                None => "Valid: set, name, variant, size, color, strokeWidth, draw, step, progress.".to_string(),
                            }),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: Some(tag.to_string()),
                            file: None,
                        });
                    }
                }
            }

            match (set_raw, name_raw) {
                (set_opt, None) => {
                    let _ = set_opt;
                    issues.push(ValidationError {
                        path: ptr.join("attrs/name"),
                        message: format!("{node_label} requires attrs.name."),
                        severity: ValidationSeverity::Error,
                        suggestion: Some("Add e.g. 'attrs': { 'set': 'lucide', 'name': 'terminal' }.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
                (set_opt, Some(name)) => {
                    let set_input = set_opt.unwrap_or("lucide");
                    match j2v_icons::resolve_set(set_input) {
                        None => {
                            let known: Vec<&str> = j2v_icons::sets().iter().map(|m| m.id).collect();
                            issues.push(ValidationError {
                                path: ptr.join("attrs/set"),
                                message: format!("Unknown icon set \"{set_input}\"."),
                                severity: ValidationSeverity::Error,
                                suggestion: Some(format!("Known sets: {}. Omit to default to lucide.", known.join(", "))),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            });
                        }
                        Some(meta) => {
                            if let Some(v) = variant_raw {
                                if j2v_icons::resolve_variant(meta, Some(v)).is_none() {
                                    issues.push(ValidationError {
                                        path: ptr.join("attrs/variant"),
                                        message: format!("Unknown variant \"{v}\" for set \"{}\".", meta.id),
                                        severity: ValidationSeverity::Error,
                                        suggestion: Some(format!("Valid: {}.", meta.variants.join(", "))),
                                        scene: scene.map(|s| s.to_string()),
                                        scene_index,
                                        node_id: node_id.map(|s| s.to_string()),
                                        node_tag: Some(tag.to_string()),
                                        file: None,
                                    });
                                }
                            }
                            // Name lookup (variant-aware when valid).
                            let variant_ok = variant_raw.map(|v| j2v_icons::resolve_variant(meta, Some(v)).is_some()).unwrap_or(true);
                            if variant_ok {
                                let lookup_variant = variant_raw.and_then(|v| j2v_icons::resolve_variant(meta, Some(v)).map(|s| s.to_string()));
                                if j2v_icons::get(meta.id, name, lookup_variant.as_deref()).is_err() {
                                    let suggestions = j2v_icons::suggest(meta.id, name, 3);
                                    let hint = if suggestions.is_empty() {
                                        format!("Search with the search_icons MCP tool (e.g. query=\"{name}\").")
                                    } else {
                                        format!("Did you mean: {}?", suggestions.join(", "))
                                    };
                                    issues.push(ValidationError {
                                        path: ptr.join("attrs/name"),
                                        message: format!("Unknown icon \"{name}\" in set \"{}\".", meta.id),
                                        severity: ValidationSeverity::Error,
                                        suggestion: Some(hint),
                                        scene: scene.map(|s| s.to_string()),
                                        scene_index,
                                        node_id: node_id.map(|s| s.to_string()),
                                        node_tag: Some(tag.to_string()),
                                        file: None,
                                    });
                                }
                            }
                        }
                    }
                }
            }

            // strokeWidth on fill sets.
            if let Some(sw) = attrs.and_then(|a| a.get("strokeWidth")) {
                let is_num = sw.as_f64().is_some()
                    || sw.as_str().and_then(|s| s.trim().parse::<f64>().ok()).is_some();
                if !is_num {
                    issues.push(ValidationError {
                        path: ptr.join("attrs/strokeWidth"),
                        message: format!("{node_label} attrs.strokeWidth must be a number."),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use e.g. 1.75.".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                } else if let Some(set) = set_raw {
                    if let Some(meta) = j2v_icons::resolve_set(set) {
                        let fill_only = meta.variants == ["brand"]
                            || (meta.id == "material")
                            || variant_raw == Some("filled");
                        if fill_only {
                            issues.push(ValidationError {
                                path: ptr.join("attrs/strokeWidth"),
                                message: format!("strokeWidth is ignored for fill icons ({}).", meta.id),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some("Remove strokeWidth; fill icons use color only.".to_string()),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: Some(tag.to_string()),
                                file: None,
                            });
                        }
                    }
                }
            }

            // size <= 0.
            if let Some(size_val) = attrs.and_then(|a| a.get("size")) {
                let size_num = size_val.as_f64().or_else(|| {
                    size_val.as_str().and_then(|s| s.trim().trim_end_matches("px").trim().parse::<f64>().ok())
                });
                if size_num.map(|n| n <= 0.0 || !n.is_finite()).unwrap_or(true) {
                    issues.push(ValidationError {
                        path: ptr.join("attrs/size"),
                        message: format!("{node_label} attrs.size must be a positive number."),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use e.g. 24 or \"32px\".".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }

            // Unparseable color (not brand/currentColor/CSS).
            if let Some(c) = attrs.and_then(|a| a.get("color")).and_then(|v| v.as_str()) {
                let t = c.trim();
                if !t.eq_ignore_ascii_case("brand")
                    && !t.eq_ignore_ascii_case("currentcolor")
                    && crate::values::Color::parse(t).is_none()
                    && !t.starts_with("${")
                    && !t.starts_with('$')
                {
                    issues.push(ValidationError {
                        path: ptr.join("attrs/color"),
                        message: format!("{node_label} attrs.color \"{t}\" is not a valid color; falling back to CSS color."),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Use a #hex color, a palette variable like ${accent}, or \"brand\".".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: Some(tag.to_string()),
                        file: None,
                    });
                }
            }
        }
        "diagram" | "flow" => {
            validate_diagram_node(
                attrs,
                ptr,
                &node_label,
                scene,
                scene_index,
                node_id,
                tag,
                issues,
            );
        }
        "shader" => {
            let has_src = attrs.and_then(|a| a.get("src")).is_some();
            let has_glsl = attrs.and_then(|a| a.get("glsl")).is_some();
            let has_content = content.map(|c| !c.trim().is_empty()).unwrap_or(false);

            if !has_src && !has_glsl && !has_content {
                issues.push(ValidationError {
                    path: ptr.to_rfc6902(),
                    message: format!("'shader' node requires 'attrs.src', 'attrs.glsl', or inline 'content' with GLSL code"),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Provide 'attrs.src': \"shaders/effect.glsl\" or 'content': \"void mainImage(...) { ... }\"".to_string()),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        _ => {}
    }

    // 4. Content + children mutual exclusion
    if let (Some(c), Some(ch)) = (content, children) {
        if !c.trim().is_empty() && !ch.is_empty() {
            issues.push(ValidationError {
                path: ptr.to_rfc6902(),
                message: format!("Node {} specifies both 'content' and 'children'", node_label),
                severity: ValidationSeverity::Warning,
                suggestion: Some("Remove 'content' or 'children' to eliminate ambiguity. When both are present, 'children' take precedence.".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(tag.to_string()),
                file: None,
            });
        }
    }

    // 5. Validate style
    if let Some(style_val) = node_obj.get("style") {
        let style_ptr = {
            let mut p = ptr.clone();
            p.push("style");
            p
        };
        validate_style_object(style_val, &style_ptr, scene, scene_index, node_id, Some(tag), issues);
    }

    // 6. Recursively validate children
    if let Some(ch) = children {
        let mut child_ptr = ptr.clone();
        child_ptr.push("children");
        for (i, child_val) in ch.iter().enumerate() {
            child_ptr.push_index(i);
            validate_node(child_val, &child_ptr, scene, scene_index, issues);
            child_ptr.pop();
        }
    }
}

fn validate_math_formula(
    formula: &str,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    let math_path = ptr.to_rfc6902();
    let mut push = |message: String, suggestion: Option<&str>, severity: ValidationSeverity| {
        issues.push(ValidationError {
            path: math_path.clone(),
            message,
            severity,
            suggestion: suggestion.map(str::to_string),
            scene: scene.map(|s| s.to_string()),
            scene_index,
            node_id: node_id.map(|s| s.to_string()),
            node_tag: Some(tag.to_string()),
            file: None,
        });
    };

    if formula.len() > 16 * 1024 {
        push(
            "Math formula exceeds 16 KiB".to_string(),
            Some("Shorten the formula or split it across multiple math nodes."),
            ValidationSeverity::Error,
        );
    }
    if formula.contains('\0') {
        push(
            "Math formula contains an interior NUL".to_string(),
            Some("Remove the NUL character from the formula string."),
            ValidationSeverity::Error,
        );
    }
    if formula.contains("frac(") {
        push(
            "LaTeX fractions use braces, not function-call syntax".to_string(),
            Some("Use '\\frac{numerator}{denominator}'."),
            ValidationSeverity::Warning,
        );
    }

    let mut depth = 0i32;
    let mut escaped = false;
    for ch in formula.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth < 0 {
                    break;
                }
            }
            _ => {}
        }
    }
    if depth != 0 {
        push(
            "Unbalanced braces in LaTeX formula".to_string(),
            Some("Every '{' must have a matching '}'."),
            ValidationSeverity::Error,
        );
    }

    if let Some(reason) = validate_latex_environments(formula) {
        push(
            reason,
            Some("Make sure each '\\begin{name}' has a matching '\\end{name}'."),
            ValidationSeverity::Error,
        );
    }
}

fn is_math_dynamic_expr(value: &str) -> bool {
    let trimmed = value.trim_start();
    trimmed.starts_with("={{") || value.contains("${") || value.contains("{{")
}

fn validate_latex_environments(formula: &str) -> Option<String> {
    let mut stack: Vec<&str> = Vec::new();
    let mut cursor = 0usize;
    while cursor < formula.len() {
        let rest = &formula[cursor..];
        let begin = rest.find("\\begin{");
        let end = rest.find("\\end{");
        let (position, is_begin) = match (begin, end) {
            (Some(begin), Some(end)) if begin <= end => (begin, true),
            (Some(_), Some(end)) | (None, Some(end)) => (end, false),
            (Some(begin), None) => (begin, true),
            (None, None) => break,
        };
        let absolute = cursor + position;
        // Skip `\\begin{` / `\\end{` when the backslash is actually the second
        // half of a LaTeX `\\` line break (odd count of preceding backslashes).
        let preceding_backslashes = formula[..absolute]
            .bytes()
            .rev()
            .take_while(|&b| b == b'\\')
            .count();
        if preceding_backslashes % 2 == 1 {
            cursor = absolute + 1;
            continue;
        }
        let open = if is_begin { "\\begin{" } else { "\\end{" };
        let name_start = absolute + open.len();
        let Some(relative_close) = formula[name_start..].find('}') else {
            return Some("Unterminated LaTeX environment command".to_string());
        };
        let name_end = name_start + relative_close;
        let name = &formula[name_start..name_end];
        if is_begin {
            stack.push(name);
        } else if stack.pop() != Some(name) {
            return Some(format!("Mismatched LaTeX environment '\\end{{{name}}}'"));
        }
        cursor = name_end + 1;
    }
    if let Some(name) = stack.last() {
        Some(format!("Unclosed LaTeX environment '{name}'"))
    } else {
        None
    }
}

fn validate_math_transition(
    value: &Value,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    let valid_kind = |kind: &str| {
        matches!(
            kind.to_ascii_lowercase().as_str(),
            "morph"
                | "glyph"
                | "path"
                | "crossfade"
                | "fade"
                | "slide"
                | "fade-slide"
                | "fadeslide"
                | "none"
                | "snap"
                | "step"
        )
    };
    let mut push_err = |path: &str, message: String, suggestion: Option<&str>| {
        issues.push(ValidationError {
            path: format!("{}/attrs/{}", ptr.to_rfc6902(), path),
            message,
            severity: ValidationSeverity::Error,
            suggestion: suggestion.map(str::to_string),
            scene: scene.map(|s| s.to_string()),
            scene_index,
            node_id: node_id.map(|s| s.to_string()),
            node_tag: Some(tag.to_string()),
            file: None,
        });
    };

    if let Some(kind) = value.as_str() {
        if !valid_kind(kind) {
            push_err(
                "mathTransition",
                format!("Unknown math transition '{kind}'"),
                Some("Use 'morph', 'crossfade', 'slide', or 'none'."),
            );
        }
    } else if let Some(object) = value.as_object() {
        if let Some(kind) = object.get("type").or_else(|| object.get("preset")) {
            if let Some(kind) = kind.as_str() {
                if !is_math_dynamic_expr(kind) && !valid_kind(kind) {
                    push_err(
                        "mathTransition/type",
                        format!("Unknown math transition '{kind}'"),
                        Some("Use 'morph', 'crossfade', 'slide', or 'none'."),
                    );
                }
            } else {
                push_err(
                    "mathTransition/type",
                    "'mathTransition.type' must be a string".to_string(),
                    None,
                );
            }
        }
        if let Some(direction) = object.get("direction") {
            let is_dynamic = direction.as_str().is_some_and(is_math_dynamic_expr);
            if !is_dynamic
                && !direction.as_str().is_some_and(|direction| {
                    matches!(
                        direction.to_ascii_lowercase().as_str(),
                        "left" | "right" | "up" | "down"
                    )
                })
            {
                push_err(
                    "mathTransition/direction",
                    "'mathTransition.direction' must be left, right, up, or down".to_string(),
                    None,
                );
            }
        }
        if let Some(distance) = object.get("distance") {
            let valid = distance.as_f64().is_some_and(|d| d.is_finite() && d >= 0.0)
                || distance.as_str().is_some_and(|s| {
                    is_math_dynamic_expr(s)
                        || s.parse::<f64>().is_ok_and(|d| d.is_finite() && d >= 0.0)
                });
            if !valid {
                push_err(
                    "mathTransition/distance",
                    "'mathTransition.distance' must be a finite non-negative number".to_string(),
                    None,
                );
            }
        }
    } else {
        push_err(
            "mathTransition",
            "'mathTransition' must be a string or object".to_string(),
            None,
        );
    }
}

fn validate_narrator_voice(
    attrs: &serde_json::Map<String, Value>,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    // Strict `model` format check: "service:model" (model names may contain
    // colons, e.g. "bulbul:v4-flash", so split on the first colon only).
    if let Some(model) = attrs.get("model").and_then(|v| v.as_str()) {
        let m = model.trim();
        if !m.is_empty() && crate::project::TtsConfig::split_model_value(m).is_none() {
            issues.push(ValidationError {
                path: format!("{}/attrs/model", ptr.to_rfc6902()),
                message: format!(
                    "Narrator model '{}' must be strict 'service:model' (e.g. 'sarvam:bulbul:v4-flash')",
                    model
                ),
                severity: ValidationSeverity::Error,
                suggestion: Some(
                    "Set attrs.model to 'service:model' or omit it to use tts.defaultModel.".to_string(),
                ),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(tag.to_string()),
                file: None,
            });
            return;
        }
    }

    let voice = attrs.get("voice").and_then(|v| v.as_str());
    let lang = attrs.get("lang").or_else(|| attrs.get("language")).and_then(|v| v.as_str());

    let Some(voice) = voice else { return; };
    let voice_clean = voice.trim();
    if voice_clean.is_empty() {
        return;
    }

    // Voice catalog derived from the built-in default TTS config
    // (`data/default-tts.json`) so validation stays in sync with `j2v voices`.
    static DEFAULT_TTS: std::sync::LazyLock<crate::project::TtsConfig> =
        std::sync::LazyLock::new(crate::project::default_tts_config);

    // When the node pins `model="service:model"`, validate the voice against
    // that model's catalog only. A voice from another model (e.g. `M1` with
    // `model="sarvam:bulbul:v4-flash"`) warns instead of silently passing.
    let scoped = attrs
        .get("model")
        .and_then(|v| v.as_str())
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .and_then(|m| crate::project::TtsConfig::split_model_value(&m));

    if let Some((svc_id, model_name)) = scoped {
        if let Some(model) = DEFAULT_TTS
            .services
            .get(&svc_id)
            .and_then(|svc| svc.models.iter().find(|m| m.name == model_name))
        {
            if !model.voices.is_empty()
                && !model
                    .voices
                    .iter()
                    .any(|v| v.id.eq_ignore_ascii_case(voice_clean))
            {
                issues.push(ValidationError {
                    path: format!("{}/attrs/voice", ptr.to_rfc6902()),
                    message: format!(
                        "Voice '{}' is not listed in the '{}:{}' catalog; passing it through as a custom voice id",
                        voice_clean, svc_id, model_name
                    ),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some(format!(
                        "Pick a catalog voice via `j2v voices --service {} --model {}`.",
                        svc_id, model_name
                    )),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(tag.to_string()),
                    file: None,
                });
            }
        }
        return;
    }

    let mut supported_langs: Option<Vec<String>> = None;
    for svc in DEFAULT_TTS.services.values() {
        for model in &svc.models {
            if model.voices.iter().any(|v| v.id.eq_ignore_ascii_case(voice_clean)) {
                supported_langs = Some(
                    model.voices
                        .iter()
                        .find(|v| v.id.eq_ignore_ascii_case(voice_clean))
                        .map(|v| v.languages.clone())
                        .unwrap_or_default(),
                );
                break;
            }
        }
        if supported_langs.is_some() {
            break;
        }
    }

    let Some(supported_langs) = supported_langs else {
        // Unknown/custom voice ids (e.g. cloned ElevenLabs voices) pass through.
        return;
    };
    if supported_langs.is_empty() {
        return;
    }

    if let Some(lang) = lang {
        let l_clean = lang.trim().replace('_', "-").to_lowercase();
        let base_lang = l_clean.split('-').next().unwrap_or(&l_clean).to_string();
        let supported = supported_langs.iter().any(|sl| {
            let s_norm = sl.trim().replace('_', "-").to_lowercase();
            let s_base = s_norm.split('-').next().unwrap_or(&s_norm).to_string();
            s_norm == "*" || s_norm == l_clean || s_base == base_lang
        });
        if !supported {
            let suggestion = if l_clean.starts_with("en") {
                "Use bilingual voices 'shubh_enhi_ads' or 'simran_enhi_customer' for English/Hinglish narration, or 'simran_en_customer' for pure English."
            } else if l_clean.starts_with("hi") {
                "Use Hindi voices 'shubh_hi_customer', 'aparna_hi_customer', or bilingual 'shubh_enhi_ads'."
            } else {
                "Choose a voice matching the target language code, or use a bulbul:v3 voice like 'shubh' which supports all 11 Indian languages."
            };
            issues.push(ValidationError {
                path: format!("{}/attrs/voice", ptr.to_rfc6902()),
                message: format!("Voice '{}' does not support language '{}'", voice_clean, lang),
                severity: ValidationSeverity::Error,
                suggestion: Some(suggestion.to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(tag.to_string()),
                file: None,
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_diagram_node(
    attrs: Option<&serde_json::Map<String, Value>>,
    ptr: &JsonPointer,
    node_label: &str,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    let make_issue = |path: String, message: String, severity: ValidationSeverity, suggestion: Option<String>| ValidationError {
        path,
        message,
        severity,
        suggestion,
        scene: scene.map(|s| s.to_string()),
        scene_index,
        node_id: node_id.map(|s| s.to_string()),
        node_tag: Some(tag.to_string()),
        file: None,
    };

    let Some(attrs_obj) = attrs else {
        issues.push(make_issue(
            ptr.join("attrs"),
            format!("Missing required attribute 'nodes' for {} node", node_label),
            ValidationSeverity::Error,
            Some("Provide 'attrs.nodes' as a non-empty array of { \"id\": ..., \"label\": ... }.".to_string()),
        ));
        return;
    };

    if let Some(layout) = attrs_obj.get("layout").and_then(|v| v.as_str()) {
        let l = layout.trim().to_ascii_lowercase();
        if !matches!(
            l.as_str(),
            "layered"
                | "stack"
                | "osi"
                | "layers"
                | "sequence"
                | "seq"
                | "uml"
                | "waterfall"
                | "timeline"
                | "gantt"
                | "mindmap"
                | "radial"
        ) {
            issues.push(make_issue(
                format!("{}/attrs/layout", ptr.to_rfc6902()),
                format!("Unknown diagram layout '{}' on {}", layout, node_label),
                ValidationSeverity::Warning,
                Some("Supported values: 'layered' (default), 'stack', 'sequence', 'waterfall', 'mindmap', or 'radial'.".to_string()),
            ));
        }
    }

    if let Some(dir) = attrs_obj.get("direction").and_then(|v| v.as_str()) {
        let u = dir.trim().to_ascii_uppercase();
        if !matches!(
            u.as_str(),
            "LR" | "TB" | "TD" | "BT" | "HORIZONTAL" | "VERTICAL" | "BILATERAL" | "RADIAL"
        ) {
            issues.push(make_issue(
                format!("{}/attrs/direction", ptr.to_rfc6902()),
                format!("Unknown diagram direction '{}' on {}", dir, node_label),
                ValidationSeverity::Warning,
                Some("Supported values: 'LR' (default), 'TB', 'BT', 'bilateral', or 'radial'.".to_string()),
            ));
        }
    }

    if let Some(es) = attrs_obj.get("edgeStyle").and_then(|v| v.as_str()) {
        let l = es.trim().to_ascii_lowercase();
        if !matches!(l.as_str(), "curved" | "orthogonal" | "ortho" | "elbow" | "straight" | "line") {
            issues.push(make_issue(
                format!("{}/attrs/edgeStyle", ptr.to_rfc6902()),
                format!("Unknown diagram edgeStyle '{}' on {}", es, node_label),
                ValidationSeverity::Warning,
                Some("Supported values: 'curved' (default), 'orthogonal', or 'straight'.".to_string()),
            ));
        }
    }

    if let Some(th) = attrs_obj.get("theme").and_then(|v| v.as_str()) {
        let l = th.trim().to_ascii_lowercase();
        if !matches!(l.as_str(), "card" | "minimal" | "pill") {
            issues.push(make_issue(
                format!("{}/attrs/theme", ptr.to_rfc6902()),
                format!("Unknown diagram theme '{}' on {}", th, node_label),
                ValidationSeverity::Warning,
                Some("Supported values: 'card' (default), 'minimal', or 'pill'.".to_string()),
            ));
        }
    }

    let mut diagram_node_ids = std::collections::HashSet::new();
    match attrs_obj.get("nodes").and_then(|v| v.as_array()) {
        None => {
            issues.push(make_issue(
                format!("{}/attrs/nodes", ptr.to_rfc6902()),
                format!("Missing required 'attrs.nodes' array on {}", node_label),
                ValidationSeverity::Error,
                Some("Add 'attrs.nodes': [{ \"id\": \"api\", \"label\": \"API\" }].".to_string()),
            ));
        }
        Some(nodes_arr) if nodes_arr.is_empty() => {
            issues.push(make_issue(
                format!("{}/attrs/nodes", ptr.to_rfc6902()),
                format!("'attrs.nodes' on {} must contain at least one node", node_label),
                ValidationSeverity::Error,
                Some("Add at least one node object with 'id' and 'label'.".to_string()),
            ));
        }
        Some(nodes_arr) => {
            for (idx, item) in nodes_arr.iter().enumerate() {
                let item_ptr = format!("{}/attrs/nodes/{}", ptr.to_rfc6902(), idx);
                let Some(obj) = item.as_object() else {
                    issues.push(make_issue(
                        item_ptr,
                        format!("Diagram node entry at index {} must be an object", idx),
                        ValidationSeverity::Error,
                        Some("Use { \"id\": \"...\", \"label\": \"...\" }.".to_string()),
                    ));
                    continue;
                };
                match obj.get("id").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    None => {
                        issues.push(make_issue(
                            format!("{}/id", item_ptr),
                            format!("Diagram node at index {} is missing a non-empty 'id'", idx),
                            ValidationSeverity::Error,
                            Some("Add a unique string 'id' to each diagram node.".to_string()),
                        ));
                    }
                    Some(id) => {
                        if !diagram_node_ids.insert(id) {
                            issues.push(make_issue(
                                format!("{}/id", item_ptr),
                                format!("Duplicate diagram node id '{}' in {}", id, node_label),
                                ValidationSeverity::Error,
                                Some("Each node in 'attrs.nodes' must have a unique 'id'.".to_string()),
                            ));
                        }
                    }
                }
                if obj.get("label").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).is_none() {
                    issues.push(make_issue(
                        format!("{}/label", item_ptr),
                        format!("Diagram node at index {} is missing 'label'", idx),
                        ValidationSeverity::Warning,
                        Some("Provide a display 'label' string.".to_string()),
                    ));
                }
                if let Some(icon) = obj.get("icon").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    let (pfx, short_name) = j2v_icons::split_set_prefix(icon);
                    let set = pfx.unwrap_or("lucide");
                    if j2v_icons::get(set, short_name, None).is_err() {
                        issues.push(make_issue(
                            format!("{}/icon", item_ptr),
                            format!("Unknown icon '{}' in diagram node on {}", icon, node_label),
                            ValidationSeverity::Warning,
                            Some("Use a valid icon name like 'lucide:server' or 'lucide:database'.".to_string()),
                        ));
                    }
                }
            }
        }
    }

    if let Some(edges_arr) = attrs_obj.get("edges").and_then(|v| v.as_array()) {
        for (idx, item) in edges_arr.iter().enumerate() {
            let item_ptr = format!("{}/attrs/edges/{}", ptr.to_rfc6902(), idx);
            let Some(obj) = item.as_object() else {
                issues.push(make_issue(
                    item_ptr,
                    format!("Diagram edge at index {} must be an object", idx),
                    ValidationSeverity::Error,
                    Some("Use { \"from\": \"a\", \"to\": \"b\" }.".to_string()),
                ));
                continue;
            };
            for endpoint in ["from", "to"] {
                match obj.get(endpoint).and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()) {
                    None => {
                        issues.push(make_issue(
                            format!("{}/{}", item_ptr, endpoint),
                            format!("Diagram edge at index {} is missing '{}'", idx, endpoint),
                            ValidationSeverity::Error,
                            Some("Specify both 'from' and 'to' node IDs.".to_string()),
                        ));
                    }
                    Some(target_id) if !diagram_node_ids.is_empty() && !diagram_node_ids.contains(target_id) => {
                        issues.push(make_issue(
                            format!("{}/{}", item_ptr, endpoint),
                            format!("Diagram edge '{}' references unknown node '{}'", endpoint, target_id),
                            ValidationSeverity::Error,
                            Some("Reference an existing node 'id' declared in 'attrs.nodes'.".to_string()),
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(steps_arr) = attrs_obj.get("steps").and_then(|v| v.as_array()) {
        for (s_idx, step) in steps_arr.iter().enumerate() {
            let Some(step_obj) = step.as_object() else {
                continue;
            };
            for field in ["reveal", "highlight"] {
                if let Some(list) = step_obj.get(field).and_then(|v| v.as_array()) {
                    for (t_idx, tok_val) in list.iter().enumerate() {
                        let Some(raw) = tok_val.as_str() else {
                            continue;
                        };
                        let tok = raw.trim().trim_start_matches('#').trim();
                        if tok.is_empty() || diagram_node_ids.is_empty() {
                            continue;
                        }
                        if let Some((a, b)) = tok.split_once("->") {
                            let a = a.trim();
                            let b_raw = b.trim();
                            let b = b_raw.split_once('#').map(|(id, _)| id.trim()).unwrap_or(b_raw);
                            if !diagram_node_ids.contains(a) || !diagram_node_ids.contains(b) {
                                issues.push(make_issue(
                                    format!("{}/attrs/steps/{}/{}/{}", ptr.to_rfc6902(), s_idx, field, t_idx),
                                    format!("Diagram step '{}' references unknown edge '{}'", field, tok),
                                    ValidationSeverity::Warning,
                                    Some("Use 'from->to' with node IDs declared in 'attrs.nodes'.".to_string()),
                                ));
                            }
                        } else if !diagram_node_ids.contains(tok) {
                            issues.push(make_issue(
                                format!("{}/attrs/steps/{}/{}/{}", ptr.to_rfc6902(), s_idx, field, t_idx),
                                format!("Diagram step '{}' references unknown node '{}'", field, tok),
                                ValidationSeverity::Warning,
                                Some("Reference a node ID declared in 'attrs.nodes'.".to_string()),
                            ));
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod diagram_validator_tests {
    use serde_json::json;

    #[test]
    fn test_diagram_node_validation_accepts_valid_and_rejects_broken_refs() {
        let valid = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [{
                    "tag": "diagram",
                    "id": "arch",
                    "attrs": {
                        "direction": "LR",
                        "edgeStyle": "curved",
                        "theme": "card",
                        "nodes": [
                            {"id": "client", "label": "Client", "icon": "lucide:smartphone"},
                            {"id": "api", "label": "API", "icon": "lucide:server"}
                        ],
                        "edges": [
                            {"from": "client", "to": "api", "label": "REST"}
                        ],
                        "steps": [
                            {"at": "0.5s", "reveal": ["client", "client->api", "api"]}
                        ]
                    }
                }]
            }]
        });
        let ok_report = crate::validate_project_value(&valid);
        assert!(ok_report.errors.is_empty(), "unexpected errors: {:?}", ok_report.errors);

        let invalid = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [{
                    "tag": "flow",
                    "id": "arch",
                    "attrs": {
                        "nodes": [{"id": "client", "label": "Client"}],
                        "edges": [{"from": "client", "to": "ghost"}]
                    }
                }]
            }]
        });
        let err_report = crate::validate_project_value(&invalid);
        assert!(
            err_report.errors.iter().any(|e| e.path == "/scenes/0/nodes/0/attrs/edges/0/to"),
            "expected edge error, got: {:?}",
            err_report.errors
        );
    }
}

#[cfg(test)]
mod phase3_tag_tests {
    use serde_json::json;

    fn project_with_tags(tags: &[&str]) -> serde_json::Value {
        json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": tags.iter().map(|t| json!({"tag": t})).collect::<Vec<_>>()
            }]
        })
    }

    fn unknown_tag_warnings(report: &crate::validator::ValidationReport) -> Vec<String> {
        report
            .warnings
            .iter()
            .filter(|w| w.message.contains("Unknown node tag"))
            .map(|w| w.message.clone())
            .collect()
    }

    #[test]
    fn phase3_tags_are_known() {
        let promoted = [
            "label", "button", "fieldset", "legend", "form", "meter", "details", "summary",
            "dialog",
        ];
        for tag in promoted {
            assert!(
                super::super::fuzzy::KNOWN_TAGS.contains(&tag),
                "{tag} must be in KNOWN_TAGS"
            );
        }
        let report = crate::validate_project_value(&project_with_tags(&promoted));
        assert_eq!(
            unknown_tag_warnings(&report),
            Vec::<String>::new(),
            "phase 3 tags must validate cleanly: {:?}",
            report.warnings
        );
    }

    #[test]
    fn phase4_tags_are_known() {
        assert_eq!(super::super::fuzzy::KNOWN_TAGS.len(), 118);
        let promoted = ["input", "textarea", "select", "option", "optgroup", "output"];
        for tag in promoted {
            assert!(
                super::super::fuzzy::KNOWN_TAGS.contains(&tag),
                "{tag} must be in KNOWN_TAGS (Phase 4)"
            );
        }
        let report = crate::validate_project_value(&project_with_tags(&promoted));
        assert_eq!(
            unknown_tag_warnings(&report),
            Vec::<String>::new(),
            "phase 4 tags must validate cleanly: {:?}",
            report.warnings
        );
    }

    #[test]
    fn excluded_tags_stay_unknown() {
        let not_yet = [
            "ruby", "rt", "rp", "map", "area", "track", "iframe", "embed", "object", "picture",
            "source", "canvas", "datalist", "selectedcontent",
        ];
        for tag in not_yet {
            assert!(
                !super::super::fuzzy::KNOWN_TAGS.contains(&tag),
                "{tag} must NOT be in KNOWN_TAGS (excluded)"
            );
        }
        let report = crate::validate_project_value(&project_with_tags(&not_yet));
        assert_eq!(
            unknown_tag_warnings(&report).len(),
            not_yet.len(),
            "each excluded tag should warn as unknown: {:?}",
            report.warnings
        );
    }

    #[test]
    fn narrator_src_with_tts_params_or_preview_path_warns() {
        // Preview/cache file path in narrator.attrs.src warns clearly.
        let preview_proj = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [{
                    "tag": "narrator",
                    "id": "vo",
                    "attrs": {
                        "text": "Hello world",
                        "src": ".j2v/preview-M1-0123abcd.wav",
                        "model": "supertonic-local:supertonic-3",
                        "voice": "M1"
                    }
                }]
            }]
        });
        let rep = crate::validate_project_value(&preview_proj);
        assert!(
            rep.warnings.iter().any(|w| w.path == "/scenes/0/nodes/0/attrs/src" && w.message.contains("preview or generated TTS cache")),
            "expected preview warning, got: {:?}",
            rep.warnings
        );

        // Combining non-preview src + TTS model/voice warns.
        let combo_proj = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [{
                    "tag": "narrator",
                    "id": "vo",
                    "attrs": {
                        "text": "Hello world",
                        "src": "audio/recorded.wav",
                        "model": "supertonic-local:supertonic-3",
                        "voice": "M1"
                    }
                }]
            }]
        });
        let rep2 = crate::validate_project_value(&combo_proj);
        assert!(
            rep2.warnings.iter().any(|w| w.path == "/scenes/0/nodes/0/attrs/src" && w.message.contains("bypasses TTS synthesis")),
            "expected combo warning, got: {:?}",
            rep2.warnings
        );

        // Pure pre-recorded src + transcript text (no model/voice/pitch) stays warning-free.
        let prerecorded = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [{
                    "tag": "narrator",
                    "id": "vo",
                    "attrs": {
                        "text": "Hello world",
                        "src": "audio/studio-recording.wav"
                    }
                }]
            }]
        });
        let rep3 = crate::validate_project_value(&prerecorded);
        assert!(
            !rep3.warnings.iter().any(|w| w.path.ends_with("/attrs/src")),
            "pre-recorded src + transcript should not warn: {:?}",
            rep3.warnings
        );
    }

    #[test]
    fn narrator_src_cache_warning_is_case_insensitive() {
        let legacy_hex = "0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF0123456789ABCDEF";
        let cases = [
            "PREVIEW-M1-0123ABCD.WAV".to_string(),
            "vo1-HASH_0123456789ABCDEF.WAV".to_string(),
            "ASSETS/TTS/vo1.WAV".to_string(),
            "proj\\Assets\\TTS\\vo1.wav".to_string(),
            format!("{}.WAV", legacy_hex),
        ];
        for src in cases {
            let proj = json!({
                "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
                "scenes": [{
                    "id": "s",
                    "duration": "5s",
                    "nodes": [{
                        "tag": "narrator",
                        "id": "vo",
                        "attrs": {
                            "text": "Hello world",
                            "src": src
                        }
                    }]
                }]
            });
            let rep = crate::validate_project_value(&proj);
            assert!(
                rep.warnings.iter().any(|w| {
                    w.path == "/scenes/0/nodes/0/attrs/src"
                        && w.message.contains("preview or generated TTS cache")
                }),
                "expected case-insensitive cache warning for '{}', got: {:?}",
                src,
                rep.warnings
            );
        }
    }
}
