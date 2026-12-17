use std::collections::HashMap;
use serde_json::Value;

use super::fuzzy::{find_best_match, KNOWN_ANIMATION_PRESETS, KNOWN_EASINGS};
use super::issue::{format_node_label, ValidationError, ValidationSeverity};
use super::pointer::JsonPointer;
use crate::easing::{spring_out_of_range_note, EasingSpec};

/// Extracts the base referenced node ID from an `until:<id>` string.
pub fn parse_until_ref_id(duration: &str) -> Option<&str> {
    if !duration.starts_with("until:") {
        return None;
    }
    let body = duration[6..].trim();
    let pipe_idx = body.find('|').unwrap_or(body.len());
    let target_expr = body[..pipe_idx].trim();

    let id = if let Some(idx) = target_expr.find('@') {
        target_expr[..idx].trim()
    } else if let Some(idx) = target_expr.find(" + ").or_else(|| target_expr.find(" - ")) {
        target_expr[..idx].trim()
    } else {
        target_expr.trim()
    };

    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

/// Extracts `(target_id)` from a word-level time string
/// (`"vo@word:hello#2~end +0.2s"`, `"until:vo@word:\"x\"~end|0.4s"`).
/// Returns `None` when the string has no `@word:` anchor.
pub fn parse_word_ref_target(time_str: &str) -> Option<&str> {
    let mut s = time_str.trim();
    if let Some(body) = s.strip_prefix("until:") {
        s = body.trim();
    }
    // Cut the `|min` fallback and any trailing offset: the ref id is the
    // text before the `@` that begins `@word:`.
    if let Some(pipe) = s.find('|') {
        s = s[..pipe].trim();
    }
    let lower = s.to_ascii_lowercase();
    let marker = lower.find("@word:")
        .or_else(|| lower.find("@phrase:"))
        .or_else(|| lower.find("@after:"))?;
    let id = s[..marker].trim();
    if id.is_empty() || id.contains(['@', ' ', '"', '\'']) {
        return None;
    }
    Some(id)
}

/// Extracts the referenced node ID from a relative time string (e.g., "title@end + 0.5s").
pub fn parse_relative_ref_id(time_str: &str) -> Option<&str> {
    let s = time_str.trim();
    if let Some(at_idx) = s.find('@') {
        let id = s[..at_idx].trim();
        if !id.is_empty() && id != "start" && id != "end" {
            return Some(id);
        }
    }
    None
}

/// Checks if a time string has a valid format and units.
pub fn check_time_string(
    time_str: &str,
    prop_ptr: &str,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let s = time_str.trim();
    if s.is_empty() {
        return;
    }

    // until: is handled separately
    if s.starts_with("until:") {
        return;
    }

    // Relative reference: e.g. "title@end + 0.5s"
    if s.contains('@') {
        return;
    }

    // Direct number: "1.5", "0"
    if s.parse::<f64>().is_ok() {
        return;
    }

    // Percent: "50%"
    if let Some(p) = s.strip_suffix('%') {
        if p.trim().parse::<f64>().is_ok() {
            return;
        }
    }

    // Seconds: "1.5s"
    if let Some(sec) = s.strip_suffix('s') {
        if sec.trim().parse::<f64>().is_ok() {
            return;
        }
    }

    // Milliseconds: "500ms"
    if let Some(ms) = s.strip_suffix("ms") {
        if ms.trim().parse::<f64>().is_ok() {
            return;
        }
    }

    // Frames: "30f" or "f30"
    if let Some(f) = s.strip_suffix('f') {
        if f.trim().parse::<f64>().is_ok() {
            return;
        }
    }
    if let Some(f) = s.strip_prefix('f') {
        if f.trim().parse::<f64>().is_ok() {
            return;
        }
    }

    // Timecode: "00:02.5" or "01:15"
    if s.contains(':') {
        return;
    }

    // Keywords
    if s == "start" || s == "end" || s == "center" {
        return;
    }

    // If none matched, report malformed time
    let message = if node_tag.is_some() || node_id.is_some() {
        format!("Malformed time value \"{}\" on {}", s, format_node_label(node_tag, node_id))
    } else {
        format!("Malformed time value \"{}\"", s)
    };
    issues.push(ValidationError {
        path: prop_ptr.to_string(),
        message,
        severity: ValidationSeverity::Error,
        suggestion: Some("Supported time formats: \"1.5s\", \"500ms\", \"30f\", \"50%\", or \"00:02.5\".".to_string()),
        scene: scene.map(|s| s.to_string()),
        scene_index,
        node_id: node_id.map(|s| s.to_string()),
        node_tag: node_tag.map(|s| s.to_string()),
        file: None,
    });
}

pub struct SceneNodeInfo<'a> {
    pub id: Option<&'a str>,
    pub tag: &'a str,
    pub path: String,
    pub val: &'a Value,
}

pub fn collect_scene_nodes<'a>(
    node_val: &'a Value,
    ptr: &mut JsonPointer,
    nodes: &mut Vec<SceneNodeInfo<'a>>,
) {
    if let Some(obj) = node_val.as_object() {
        let tag = obj.get("tag").and_then(|v| v.as_str()).unwrap_or("div");
        let id = obj.get("id").and_then(|v| v.as_str());

        nodes.push(SceneNodeInfo {
            id,
            tag,
            path: ptr.to_rfc6902(),
            val: node_val,
        });

        if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
            ptr.push("children");
            for (i, child) in children.iter().enumerate() {
                ptr.push_index(i);
                collect_scene_nodes(child, ptr, nodes);
                ptr.pop();
            }
            ptr.pop();
        }
    }
}

/// Validates that a `@word:` anchor targets a `narrator` node (word
/// anchors are meaningless on any other tag; the timeline resolver rejects
/// them with [`TimelineError::WordAnchor`]). Unknown ids are skipped — the
/// reference-existence checks above already report those.
#[allow(clippy::too_many_arguments)]
fn check_word_ref_target(
    time_str: &str,
    prop_ptr: String,
    id_to_tag: &HashMap<&str, &str>,
    scene: &str,
    scene_index: usize,
    node_id: Option<&str>,
    node_tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    let Some(target) = parse_word_ref_target(time_str) else {
        return;
    };
    match id_to_tag.get(target) {
        Some(tag) if *tag == "narrator" => {}
        Some(tag) => issues.push(ValidationError {
            path: prop_ptr,
            message: format!(
                "Word-level anchor '@word:' in {} targets '{}' ('{}' node), but word anchors only apply to 'narrator' nodes",
                format_node_label(Some(node_tag), node_id), target, tag
            ),
            severity: ValidationSeverity::Error,
            suggestion: Some(
                "Point this reference at a 'narrator' id, or use a start/end anchor instead.".to_string(),
            ),
            scene: Some(scene.to_string()),
            scene_index: Some(scene_index),
            node_id: node_id.map(|s| s.to_string()),
            node_tag: Some(node_tag.to_string()),
            file: None,
        }),
        None => {}
    }
}

/// Validates that `@in:end` / `@out:start` anchors target a node carrying the
/// matching animation. The resolver falls back to `@start` / `@end` when the
/// animation is absent — this warns so the fallback is never silent.
/// Unknown ids are skipped: the reference-existence checks report those.
#[allow(clippy::too_many_arguments)]
fn check_animation_anchor_target(
    time_str: &str,
    prop_ptr: String,
    nodes: &[SceneNodeInfo],
    scene_id: &str,
    scene_index: usize,
    node_id: Option<&str>,
    node_tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    let lower = time_str.to_ascii_lowercase();
    for (needle, field, fallback) in [
        ("@in:end", "animationIn", "@start"),
        ("@out:start", "animationOut", "@end"),
    ] {
        let mut search_from = 0;
        while let Some(rel) = lower[search_from..].find(needle) {
            let at = search_from + rel;
            search_from = at + needle.len();
            // Target id = token before '@' (handles "until:card@in:end | 0.4s").
            let before = time_str[..at].trim();
            let token = before
                .rsplit(|c| c == ' ' || c == '\t' || c == ',' || c == '|')
                .next()
                .unwrap_or("")
                .trim();
            let target = token.strip_prefix("until:").unwrap_or(token);
            if target.is_empty() {
                continue;
            }
            let Some(node) = nodes.iter().find(|n| n.id == Some(target)) else {
                continue;
            };
            let has_anim = node
                .val
                .as_object()
                .and_then(|o| o.get(field))
                .and_then(|v| v.as_object())
                .is_some();
            if !has_anim {
                issues.push(ValidationError {
                    path: prop_ptr.clone(),
                    message: format!(
                        "'{}' on {} targets '{}', which has no '{}'; resolves as '{}{}'",
                        needle,
                        format_node_label(Some(node_tag), node_id),
                        target,
                        field,
                        target,
                        fallback
                    ),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some(format!(
                        "Add '{}' to '{}' or anchor to '{}{}' explicitly.",
                        field, target, target, fallback
                    )),
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: Some(node_tag.to_string()),
                    file: None,
                });
            }
        }
    }
}

/// Validates a nested timeline expression inside `cursor.attrs.waypoints[*].time`
/// or `presenter.attrs.actions[*].{at,until}` using the same reference checks
/// as `node.triggerBy`: unknown-id existence, `@word:` narrator-targeting,
/// and `@in:end`/`@out:start` animation guards.
#[allow(clippy::too_many_arguments)]
fn validate_nested_time_ref(
    time_str: &str,
    prop_ptr: String,
    id_to_tag: &HashMap<&str, &str>,
    nodes: &[SceneNodeInfo],
    defined_ids: &HashMap<&str, (String, usize)>,
    defined_id_keys: &[&str],
    scene_id: &str,
    scene_index: usize,
    node_id: Option<&str>,
    node_tag: &str,
    issues: &mut Vec<ValidationError>,
) {
    check_time_string(
        time_str,
        &prop_ptr,
        Some(scene_id),
        Some(scene_index),
        node_id,
        Some(node_tag),
        issues,
    );
    let ref_id_opt = if time_str.trim().starts_with("until:") {
        parse_until_ref_id(time_str)
    } else {
        parse_relative_ref_id(time_str)
    };
    if let Some(ref_id) = ref_id_opt {
        if !defined_ids.contains_key(ref_id) {
            let suggestion = if let Some(best) = find_best_match(ref_id, defined_id_keys, 3) {
                Some(format!("Did you mean '{}'? Available IDs in this scene: {:?}", best, defined_id_keys))
            } else {
                Some(format!("Node '{}' is not defined in scene '{}'. Available IDs: {:?}", ref_id, scene_id, defined_id_keys))
            };
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!(
                    "Unknown reference '{}' in '{}' of {}",
                    ref_id,
                    prop_ptr.rsplit('/').next().unwrap_or(&prop_ptr),
                    format_node_label(Some(node_tag), node_id)
                ),
                severity: ValidationSeverity::Error,
                suggestion,
                scene: Some(scene_id.to_string()),
                scene_index: Some(scene_index),
                node_id: node_id.map(|s| s.to_string()),
                node_tag: Some(node_tag.to_string()),
                file: None,
            });
        }
    }
    check_word_ref_target(
        time_str,
        prop_ptr.clone(),
        id_to_tag,
        scene_id,
        scene_index,
        node_id,
        node_tag,
        issues,
    );
    check_animation_anchor_target(
        time_str,
        prop_ptr,
        nodes,
        scene_id,
        scene_index,
        node_id,
        node_tag,
        issues,
    );
}

pub fn validate_scene_timeline_and_refs(
    scene_val: &Value,
    scene_ptr: &JsonPointer,
    scene_index: usize,
    issues: &mut Vec<ValidationError>,
) {
    let scene_obj = match scene_val.as_object() {
        Some(obj) => obj,
        None => return,
    };

    let scene_id = scene_obj.get("id").and_then(|v| v.as_str()).unwrap_or("untitled");

    // Check scene duration if present
    if let Some(dur_str) = scene_obj.get("duration").and_then(|v| v.as_str()) {
        check_time_string(dur_str, &scene_ptr.join("duration"), Some(scene_id), Some(scene_index), None, None, issues);
    }

    // Check scene transition if present
    if let Some(trans_obj) = scene_obj.get("transition").and_then(|v| v.as_object()) {
        let trans_ptr = scene_ptr.join("transition");
        if let Some(preset) = trans_obj.get("preset").and_then(|v| v.as_str()) {
            if !super::fuzzy::KNOWN_TRANSITION_PRESETS.contains(&preset) {
                let suggestion = if let Some(best) = find_best_match(preset, super::fuzzy::KNOWN_TRANSITION_PRESETS, 3) {
                    Some(format!("Did you mean '{}'?", best))
                } else {
                    Some("Supported transition presets include: 'fade', 'wipeLeft', 'slideUp', 'diagonalWipe', 'glitch', 'zoomIn', 'paintBrush', 'pageTurn', 'shader', etc.".to_string())
                };

                issues.push(ValidationError {
                    path: format!("{}/preset", trans_ptr),
                    message: format!("Unknown transition preset '{}'", preset),
                    severity: ValidationSeverity::Warning,
                    suggestion,
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            } else if preset == "shader" {
                if let Some(named) = trans_obj.get("glTransition").and_then(|v| v.as_str()) {
                    let norm_named: String = named.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
                    let matched = super::fuzzy::KNOWN_BUNDLED_GL_TRANSITIONS.iter().any(|b| {
                        let norm_b: String = b.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
                        norm_b == norm_named
                    });
                    if !matched {
                        let suggestion = find_best_match(named, super::fuzzy::KNOWN_BUNDLED_GL_TRANSITIONS, 3)
                            .map(|b| format!("Did you mean '{}'?", b));
                        issues.push(ValidationError {
                            path: format!("{}/glTransition", trans_ptr),
                            message: format!("Unknown bundled GL-Transition '{}'", named),
                            severity: ValidationSeverity::Warning,
                            suggestion,
                            scene: Some(scene_id.to_string()),
                            scene_index: Some(scene_index),
                            node_id: None,
                            node_tag: None,
                            file: None,
                        });
                    }
                } else if trans_obj.get("src").is_none() && trans_obj.get("glsl").is_none() {
                    issues.push(ValidationError {
                        path: trans_ptr.to_string(),
                        message: "Transition with preset 'shader' requires 'glTransition', 'src', or 'glsl'".to_string(),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some("Specify 'glTransition' (e.g. 'crosszoom', 'burn', 'swirl') or a custom shader file via 'src'".to_string()),
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: None,
                        node_tag: None,
                        file: None,
                    });
                }
            }
        }
        if let Some(dur) = trans_obj.get("duration").and_then(|v| v.as_str()) {
            check_time_string(dur, &format!("{}/duration", trans_ptr), Some(scene_id), Some(scene_index), None, None, issues);
        }
        if let Some(easing) = trans_obj.get("easing").and_then(|v| v.as_str()) {
            validate_easing_str(
                easing,
                format!("{}/easing", trans_ptr),
                "scene transition",
                scene_id,
                scene_index,
                None,
                None,
                issues,
                true,
            );
        }
    }

    // Collect all nodes in this scene
    let mut collected = Vec::new();
    if let Some(nodes_arr) = scene_obj.get("nodes").and_then(|v| v.as_array()) {
        let mut ptr = scene_ptr.clone();
        ptr.push("nodes");
        for (i, node_val) in nodes_arr.iter().enumerate() {
            ptr.push_index(i);
            collect_scene_nodes(node_val, &mut ptr, &mut collected);
            ptr.pop();
        }
    }

    // 1. Check for duplicate IDs in scene
    let mut defined_ids: HashMap<&str, (String, usize)> = HashMap::new(); // id -> (path, count)
    for node in &collected {
        if let Some(id) = node.id {
            if let Some(prev) = defined_ids.get_mut(id) {
                prev.1 += 1;
                issues.push(ValidationError {
                    path: format!("{}/id", node.path),
                    message: format!("Duplicate node ID '{}' in scene '{}'", id, scene_id),
                    severity: ValidationSeverity::Error,
                    suggestion: Some(format!("Each node in a scene must have a unique 'id'. Rename '{}' to a unique identifier.", id)),
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: Some(id.to_string()),
                    node_tag: Some(node.tag.to_string()),
                    file: None,
                });
            } else {
                defined_ids.insert(id, (node.path.clone(), 1));
            }
        }
    }

    // 1b. Check for overlapping narrator nodes in this scene
    let narrators: Vec<&SceneNodeInfo> = collected.iter().filter(|n| n.tag == "narrator").collect();
    if narrators.len() > 1 {
        struct NarratorTiming<'a> {
            id: &'a str,
            path: &'a str,
            start: Option<f64>,
            duration: f64,
            chains_from: Option<&'a str>,
        }

        let mut timings = Vec::new();
        for n in &narrators {
            let id = n.id.unwrap_or("narrator");
            let obj = n.val.as_object();
            let raw_start = obj.and_then(|o| o.get("start")).and_then(|v| v.as_str());
            let start_num = obj.and_then(|o| o.get("start")).and_then(|v| v.as_f64());

            // Check triggerBy / trigger_by as well
            let trigger_by_str = obj
                .and_then(|o| o.get("triggerBy").or_else(|| o.get("trigger_by")));
            let trigger_by_refs: Vec<&str> = match trigger_by_str {
                Some(serde_json::Value::String(s)) => vec![s.as_str()],
                Some(serde_json::Value::Array(arr)) => arr.iter().filter_map(|x| x.as_str()).collect(),
                _ => Vec::new(),
            };

            // Check if chained from another narrator e.g. "vo1@end" via start or triggerBy
            let chains_from = raw_start
                .and_then(|s| {
                    if s.contains("@end") {
                        parse_relative_ref_id(s)
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    trigger_by_refs.iter().find_map(|s| {
                        if s.contains("@end") {
                            parse_relative_ref_id(s)
                        } else {
                            None
                        }
                    })
                });

            let parsed_start = if let Some(n) = start_num {
                Some(n)
            } else if let Some(s) = raw_start {
                if let Ok(val) = s.trim().trim_end_matches('s').parse::<f64>() {
                    Some(val)
                } else if s.trim() == "start" {
                    Some(0.0)
                } else {
                    None
                }
            } else if chains_from.is_some() || !trigger_by_refs.is_empty() {
                None // Start is dynamically resolved via triggerBy / chains_from at runtime
            } else {
                Some(0.0) // default start is 0s
            };

            // Estimate duration from attrs.text or content when no real/explicit duration is set.
            let text = obj.and_then(|o| {
                o.get("attrs")
                    .and_then(|a| a.get("text"))
                    .and_then(|v| v.as_str())
                    .or_else(|| o.get("content").and_then(|v| v.as_str()))
            }).unwrap_or("");
            let pace = obj.and_then(|o| {
                o.get("attrs")
                    .and_then(|a| a.get("pace").or_else(|| a.get("speed")))
                    .and_then(|v| v.as_f64())
            }).unwrap_or(1.0);
            let word_count = text.split_whitespace().count().max(1) as f64;
            let est_dur = ((word_count / (2.5 * pace.max(0.1))) + 0.6).max(0.5);

            let parse_dur_val = |v: &serde_json::Value| -> Option<f64> {
                if let Some(n) = v.as_f64() {
                    Some(n)
                } else if let Some(s) = v.as_str() {
                    s.trim().trim_end_matches('s').parse::<f64>().ok()
                } else {
                    None
                }
            };
            let explicit_dur = obj.and_then(|o| o.get("duration")).and_then(parse_dur_val);
            let measured_dur = obj
                .and_then(|o| o.get("attrs"))
                .and_then(|a| {
                    a.get("_tts_duration")
                        .and_then(parse_dur_val)
                        .or_else(|| a.get("speechDuration").and_then(parse_dur_val))
                });

            timings.push(NarratorTiming {
                id,
                path: &n.path,
                start: parsed_start,
                duration: explicit_dur.or(measured_dur).unwrap_or(est_dur),
                chains_from,
            });
        }

        for i in 0..timings.len() {
            for j in (i + 1)..timings.len() {
                let a = &timings[i];
                let b = &timings[j];

                // If B explicitly chains from A via @end (or A from B), they don't overlap
                if a.chains_from == Some(b.id) || b.chains_from == Some(a.id) {
                    continue;
                }

                let overlaps = match (a.start, b.start) {
                    (Some(sa), Some(sb)) => {
                        let ea = sa + a.duration;
                        let eb = sb + b.duration;
                        sa < eb - 1e-4 && sb < ea - 1e-4
                    }
                    _ => {
                        a.chains_from.is_none() && b.chains_from.is_none()
                    }
                };

                if overlaps {
                    issues.push(ValidationError {
                        path: format!("{}/start", b.path),
                        message: format!(
                            "Overlapping narrator nodes '{}' and '{}' in scene '{}'. Multiple narrations will play simultaneously.",
                            a.id, b.id, scene_id
                        ),
                        severity: ValidationSeverity::Warning,
                        suggestion: Some(format!(
                            "Sequence narrator nodes using 'triggerBy' or 'start: \"{}@end\"' so narrations do not overlap.",
                            a.id
                        )),
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: Some(b.id.to_string()),
                        node_tag: Some("narrator".to_string()),
                        file: None,
                    });
                }
            }
        }
    }

    let defined_id_keys: Vec<&str> = defined_ids.keys().copied().collect();
    let id_to_tag: HashMap<&str, &str> =
        collected.iter().filter_map(|n| n.id.map(|id| (id, n.tag))).collect();

    // 2. Validate timing and relative references for each node
    for node in &collected {
        let node_label = format_node_label(Some(node.tag), node.id);
        let obj = match node.val.as_object() {
            Some(o) => o,
            None => continue,
        };

        // Validate start
        if let Some(start_str) = obj.get("start").and_then(|v| v.as_str()) {
            let start_ptr = format!("{}/start", node.path);
            check_time_string(start_str, &start_ptr, Some(scene_id), Some(scene_index), node.id, Some(node.tag), issues);

            if let Some(ref_id) = parse_relative_ref_id(start_str) {
                if !defined_ids.contains_key(ref_id) {
                    let suggestion = if let Some(best) = find_best_match(ref_id, &defined_id_keys, 3) {
                        Some(format!("Did you mean '{}'? Available IDs in this scene: {:?}", best, defined_id_keys))
                    } else {
                        Some(format!("Node '{}' is not defined in scene '{}'. Available IDs: {:?}", ref_id, scene_id, defined_id_keys))
                    };

                    issues.push(ValidationError {
                        path: start_ptr.clone(),
                        message: format!("Unknown reference '{}' in 'start' time of {}", ref_id, node_label),
                        severity: ValidationSeverity::Error,
                        suggestion,
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: node.id.map(|s| s.to_string()),
                        node_tag: Some(node.tag.to_string()),
                        file: None,
                    });
                }
            }
            check_word_ref_target(
                start_str,
                start_ptr.clone(),
                &id_to_tag,
                scene_id,
                scene_index,
                node.id,
                node.tag,
                issues,
            );
            check_animation_anchor_target(
                start_str,
                start_ptr,
                &collected,
                scene_id,
                scene_index,
                node.id,
                node.tag,
                issues,
            );
        }

        // Validate duration and until:
        if let Some(dur_str) = obj.get("duration").and_then(|v| v.as_str()) {
            let dur_ptr = format!("{}/duration", node.path);
            check_time_string(dur_str, &dur_ptr, Some(scene_id), Some(scene_index), node.id, Some(node.tag), issues);

            if let Some(until_id) = parse_until_ref_id(dur_str) {
                if !defined_ids.contains_key(until_id) {
                    let suggestion = if let Some(best) = find_best_match(until_id, &defined_id_keys, 3) {
                        Some(format!("Did you mean '{}'? Available IDs in scene: {:?}", best, defined_id_keys))
                    } else {
                        Some(format!("Target node '{}' referenced in 'until:' does not exist in scene '{}'.", until_id, scene_id))
                    };

                    issues.push(ValidationError {
                        path: dur_ptr.clone(),
                        message: format!("Unknown target node '{}' in duration '{}' of {}", until_id, dur_str, node_label),
                        severity: ValidationSeverity::Error,
                        suggestion,
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: node.id.map(|s| s.to_string()),
                        node_tag: Some(node.tag.to_string()),
                        file: None,
                    });
                }
            }
            check_word_ref_target(
                dur_str,
                dur_ptr.clone(),
                &id_to_tag,
                scene_id,
                scene_index,
                node.id,
                node.tag,
                issues,
            );
            check_animation_anchor_target(
                dur_str,
                dur_ptr,
                &collected,
                scene_id,
                scene_index,
                node.id,
                node.tag,
                issues,
            );
        }

        // Validate triggerBy
        if let Some(trigger_val) = obj.get("triggerBy") {
            let trigger_ptr = format!("{}/triggerBy", node.path);
            let check_ref = |ref_name: &str, issues: &mut Vec<ValidationError>| {
                let target_id = parse_relative_ref_id(ref_name).unwrap_or_else(|| {
                    let s = ref_name.trim();
                    if let Some(idx) = s.find('@') {
                        s[..idx].trim()
                    } else if let Some(idx) = s.find(" + ").or_else(|| s.find(" - ")) {
                        s[..idx].trim()
                    } else {
                        s
                    }
                });

                if !target_id.is_empty() && !defined_ids.contains_key(target_id) {
                    let suggestion = if let Some(best) = find_best_match(target_id, &defined_id_keys, 3) {
                        Some(format!("Did you mean '{}'? Available IDs in scene: {:?}", best, defined_id_keys))
                    } else {
                        Some(format!("Referenced node ID '{}' not found in scene '{}'.", target_id, scene_id))
                    };

                    issues.push(ValidationError {
                        path: trigger_ptr.clone(),
                        message: format!("Unknown node ID '{}' in triggerBy of {}", target_id, node_label),
                        severity: ValidationSeverity::Error,
                        suggestion,
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: node.id.map(|s| s.to_string()),
                        node_tag: Some(node.tag.to_string()),
                        file: None,
                    });
                }
            };

            if let Some(s) = trigger_val.as_str() {
                check_ref(s, issues);
                check_word_ref_target(
                    s,
                    trigger_ptr.clone(),
                    &id_to_tag,
                    scene_id,
                    scene_index,
                    node.id,
                    node.tag,
                    issues,
                );
                check_animation_anchor_target(
                    s,
                    trigger_ptr.clone(),
                    &collected,
                    scene_id,
                    scene_index,
                    node.id,
                    node.tag,
                    issues,
                );
            } else if let Some(arr) = trigger_val.as_array() {
                for item in arr {
                    if let Some(s) = item.as_str() {
                        check_ref(s, issues);
                        check_word_ref_target(
                            s,
                            trigger_ptr.clone(),
                            &id_to_tag,
                            scene_id,
                            scene_index,
                            node.id,
                            node.tag,
                            issues,
                        );
                        check_animation_anchor_target(
                            s,
                            trigger_ptr.clone(),
                            &collected,
                            scene_id,
                            scene_index,
                            node.id,
                            node.tag,
                            issues,
                        );
                    }
                }
            }
        }

        // Validate audio `attrs.syncTo` (typing SFX target must exist).
        if node.tag == "audio" {
            if let Some(sync_to) = obj
                .get("attrs")
                .and_then(|v| v.as_object())
                .and_then(|a| a.get("syncTo"))
                .and_then(|v| v.as_str())
            {
                let sync_to = sync_to.trim();
                if !sync_to.is_empty() && !defined_ids.contains_key(sync_to) {
                    let suggestion = if let Some(best) = find_best_match(sync_to, &defined_id_keys, 3) {
                        Some(format!("Did you mean '{}'? Available IDs in scene: {:?}", best, defined_id_keys))
                    } else {
                        Some(format!("Target node '{}' referenced in 'syncTo' does not exist in scene '{}'.", sync_to, scene_id))
                    };
                    issues.push(ValidationError {
                        path: format!("{}/attrs/syncTo", node.path),
                        message: format!("Unknown target node '{}' in 'syncTo' of {}", sync_to, node_label),
                        severity: ValidationSeverity::Error,
                        suggestion,
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: node.id.map(|s| s.to_string()),
                        node_tag: Some(node.tag.to_string()),
                        file: None,
                    });
                }
            }
        }

        // Validate animationIn / animationOut
        for anim_field in &["animationIn", "animationOut"] {
            if let Some(anim_obj) = obj.get(*anim_field).and_then(|v| v.as_object()) {
                let anim_ptr = format!("{}/{}", node.path, anim_field);

                if let Some(preset) = anim_obj.get("preset").and_then(|v| v.as_str()) {
                    if !KNOWN_ANIMATION_PRESETS.contains(&preset) {
                        let suggestion = if let Some(best) = find_best_match(preset, KNOWN_ANIMATION_PRESETS, 3) {
                            Some(format!("Did you mean '{}'?", best))
                        } else {
                            Some("Supported animation presets include: 'fadeIn', 'fadeInUp', 'slideInLeft', 'popIn', 'zoomIn', 'rotateIn', 'typewriter', etc.".to_string())
                        };

                        issues.push(ValidationError {
                            path: format!("{}/preset", anim_ptr),
                            message: format!("Unknown animation preset '{}' on {}", preset, node_label),
                            severity: ValidationSeverity::Warning,
                            suggestion,
                            scene: Some(scene_id.to_string()),
                            scene_index: Some(scene_index),
                            node_id: node.id.map(|s| s.to_string()),
                            node_tag: Some(node.tag.to_string()),
                            file: None,
                        });
                    }

                    // Check typing preset on non-rich-code tag
                    if preset == "typing" && node.tag != "rich-code" {
                        issues.push(ValidationError {
                            path: format!("{}/preset", anim_ptr),
                            message: format!("Preset 'typing' is only supported on 'rich-code' nodes; on {} it is inert", node_label),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some("Use 'typewriter' for text wipe animations on typography nodes.".to_string()),
                            scene: Some(scene_id.to_string()),
                            scene_index: Some(scene_index),
                            node_id: node.id.map(|s| s.to_string()),
                            node_tag: Some(node.tag.to_string()),
                            file: None,
                        });
                    }
                }

                if let Some(easing) = anim_obj.get("easing").and_then(|v| v.as_str()) {
                    validate_easing_str(
                        easing,
                        format!("{}/easing", anim_ptr),
                        &node_label,
                        scene_id,
                        scene_index,
                        node.id.map(|s| s.to_string()),
                        Some(node.tag.to_string()),
                        issues,
                        false,
                    );
                }
            }
        }

        // Validate animations[].easing
        if let Some(anims) = obj.get("animations").and_then(|v| v.as_array()) {
            for (idx, anim_val) in anims.iter().enumerate() {
                if let Some(anim_obj) = anim_val.as_object() {
                    if let Some(easing) = anim_obj.get("easing").and_then(|v| v.as_str()) {
                        validate_easing_str(
                            easing,
                            format!("{}/animations/{}/easing", node.path, idx),
                            &node_label,
                            scene_id,
                            scene_index,
                            node.id.map(|s| s.to_string()),
                            Some(node.tag.to_string()),
                            issues,
                            false,
                        );
                    }
                }
            }
        }

        // Validate node-level transition.easing (cut/blend overshoot guard)
        if let Some(trans_obj) = obj.get("transition").and_then(|v| v.as_object()) {
            if let Some(easing) = trans_obj.get("easing").and_then(|v| v.as_str()) {
                validate_easing_str(
                    easing,
                    format!("{}/transition/easing", node.path),
                    &node_label,
                    scene_id,
                    scene_index,
                    node.id.map(|s| s.to_string()),
                    Some(node.tag.to_string()),
                    issues,
                    true,
                );
            }
        }

        // Nested timeline refs: cursor waypoints + presenter actions.
        if let Some(attrs) = obj.get("attrs").and_then(|v| v.as_object()) {
            if node.tag == "cursor" {
                if let Some(wps) = attrs.get("waypoints").and_then(|v| v.as_array()) {
                    for (w_idx, wp) in wps.iter().enumerate() {
                        if let Some(t) = wp.get("time").and_then(|v| v.as_str()) {
                            validate_nested_time_ref(
                                t,
                                format!("{}/attrs/waypoints/{}/time", node.path, w_idx),
                                &id_to_tag,
                                &collected,
                                &defined_ids,
                                &defined_id_keys,
                                scene_id,
                                scene_index,
                                node.id,
                                node.tag,
                                issues,
                            );
                        }
                    }
                }
            }
            if node.tag == "presenter" {
                if let Some(actions) = attrs.get("actions").and_then(|v| v.as_array()) {
                    for (a_idx, act) in actions.iter().enumerate() {
                        for key in ["at", "until"] {
                            if let Some(t) = act.get(key).and_then(|v| v.as_str()) {
                                validate_nested_time_ref(
                                    t,
                                    format!("{}/attrs/actions/{}/{}", node.path, a_idx, key),
                                    &id_to_tag,
                                    &collected,
                                    &defined_ids,
                                    &defined_id_keys,
                                    scene_id,
                                    scene_index,
                                    node.id,
                                    node.tag,
                                    issues,
                                );
                            }
                        }
                    }
                }
            }
            if node.tag.eq_ignore_ascii_case("diagram") || node.tag.eq_ignore_ascii_case("flow") {
                if let Some(steps) = attrs.get("steps").and_then(|v| v.as_array()) {
                    for (s_idx, step) in steps.iter().enumerate() {
                        if let Some(t) = step.get("at").and_then(|v| v.as_str()) {
                            validate_nested_time_ref(
                                t,
                                format!("{}/attrs/steps/{}/at", node.path, s_idx),
                                &id_to_tag,
                                &collected,
                                &defined_ids,
                                &defined_id_keys,
                                scene_id,
                                scene_index,
                                node.id,
                                node.tag,
                                issues,
                            );
                        }
                    }
                }
            }
        }
    }

    validate_scene_beats(
        scene_obj,
        scene_ptr,
        scene_index,
        scene_id,
        &collected,
        &defined_ids,
        &defined_id_keys,
        &id_to_tag,
        issues,
    );
}

fn normalize_beat_target(raw: &str) -> &str {
    let s = raw.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    s.trim()
}

#[allow(clippy::too_many_arguments)]
fn validate_scene_beats(
    scene_obj: &serde_json::Map<String, Value>,
    scene_ptr: &JsonPointer,
    scene_index: usize,
    scene_id: &str,
    nodes: &[SceneNodeInfo],
    defined_ids: &HashMap<&str, (String, usize)>,
    defined_id_keys: &[&str],
    id_to_tag: &HashMap<&str, &str>,
    issues: &mut Vec<ValidationError>,
) {
    let Some(beats) = scene_obj.get("beats").and_then(|v| v.as_array()) else {
        return;
    };
    let scene_path = scene_ptr.to_rfc6902();
    for (b_idx, beat) in beats.iter().enumerate() {
        let beat_obj = match beat.as_object() {
            Some(o) => o,
            None => {
                issues.push(ValidationError {
                    path: format!("{}/beats/{}", scene_path, b_idx),
                    message: format!("Expected beats[{}] in scene '{}' to be an object", b_idx, scene_id),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Define each beat as {\"at\": \"0s\", \"show\": [\"#hero\"]}.".to_string()),
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
                continue;
            }
        };
        // `at` is required and is a full timeline expression.
        match beat_obj.get("at").and_then(|v| v.as_str()) {
            Some(at_str) => {
                validate_nested_time_ref(
                    at_str,
                    format!("{}/beats/{}/at", scene_path, b_idx),
                    id_to_tag,
                    nodes,
                    defined_ids,
                    defined_id_keys,
                    scene_id,
                    scene_index,
                    None,
                    "beats",
                    issues,
                );
            }
            None => {
                issues.push(ValidationError {
                    path: format!("{}/beats/{}/at", scene_path, b_idx),
                    message: format!("Missing required property 'at' on beats[{}] in scene '{}'", b_idx, scene_id),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Add a timeline expression like \"0s\" or \"vo@word:pipeline\".".to_string()),
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        }
        // `stagger` must be an absolute duration.
        if let Some(stag_val) = beat_obj.get("stagger") {
            if let Some(s) = stag_val.as_str() {
                let stag_path = format!("{}/beats/{}/stagger", scene_path, b_idx);
                check_time_string(
                    s,
                    &stag_path,
                    Some(scene_id),
                    Some(scene_index),
                    None,
                    Some("beats"),
                    issues,
                );
                if s.contains('@') || s.trim().starts_with("until:") {
                    issues.push(ValidationError {
                        path: stag_path,
                        message: format!("Beat stagger '{}' must be an absolute duration (e.g. \"80ms\")", s),
                        severity: ValidationSeverity::Error,
                        suggestion: Some("Use an absolute duration like \"80ms\" or \"0.2s\".".to_string()),
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: None,
                        node_tag: Some("beats".to_string()),
                        file: None,
                    });
                }
            } else if stag_val.as_f64().is_none() {
                issues.push(ValidationError {
                    path: format!("{}/beats/{}/stagger", scene_path, b_idx),
                    message: format!("Beat stagger on beats[{}] must be a duration string", b_idx),
                    severity: ValidationSeverity::Error,
                    suggestion: Some("Use an absolute duration like \"80ms\".".to_string()),
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: None,
                    node_tag: None,
                    file: None,
                });
            }
        }
        // `preset` becomes an `animationIn` preset; warn on typos.
        if let Some(preset) = beat_obj.get("preset").and_then(|v| v.as_str()) {
            if !KNOWN_ANIMATION_PRESETS.contains(&preset) {
                let suggestion = if let Some(best) = find_best_match(preset, KNOWN_ANIMATION_PRESETS, 3) {
                    Some(format!("Did you mean '{}'?", best))
                } else {
                    Some("Supported animation presets include: 'fadeIn', 'fadeInUp', 'popIn', 'slideInLeft', etc.".to_string())
                };
                issues.push(ValidationError {
                    path: format!("{}/beats/{}/preset", scene_path, b_idx),
                    message: format!("Unknown beat preset '{}' in scene '{}'", preset, scene_id),
                    severity: ValidationSeverity::Warning,
                    suggestion,
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: None,
                    node_tag: Some("beats".to_string()),
                    file: None,
                });
            }
        }
        // Target id lists with `#` normalization + explicit-timing conflict warnings.
        for field in ["show", "dim", "hide"] {
            let Some(arr) = beat_obj.get(field).and_then(|v| v.as_array()) else {
                continue;
            };
            for (t_idx, tok) in arr.iter().enumerate() {
                let Some(raw) = tok.as_str() else {
                    issues.push(ValidationError {
                        path: format!("{}/beats/{}/{}/{}", scene_path, b_idx, field, t_idx),
                        message: format!("Beat '{}' target must be a node id string", field),
                        severity: ValidationSeverity::Error,
                        suggestion: Some("Use \"#card-1\" or \"card-1\".".to_string()),
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: None,
                        node_tag: Some("beats".to_string()),
                        file: None,
                    });
                    continue;
                };
                let norm = normalize_beat_target(raw);
                if norm.is_empty() {
                    continue;
                }
                if !defined_ids.contains_key(norm) {
                    let suggestion = if let Some(best) = find_best_match(norm, defined_id_keys, 3) {
                        Some(format!("Did you mean '{}'? Available IDs in this scene: {:?}", best, defined_id_keys))
                    } else {
                        Some(format!("Node '{}' is not defined in scene '{}'. Available IDs: {:?}", norm, scene_id, defined_id_keys))
                    };
                    issues.push(ValidationError {
                        path: format!("{}/beats/{}/{}/{}", scene_path, b_idx, field, t_idx),
                        message: format!("Unknown beat target '{}' in '{}' of beats[{}]", raw, field, b_idx),
                        severity: ValidationSeverity::Error,
                        suggestion,
                        scene: Some(scene_id.to_string()),
                        scene_index: Some(scene_index),
                        node_id: None,
                        node_tag: Some("beats".to_string()),
                        file: None,
                    });
                    continue;
                }
                // Conflict warnings: explicit node timing wins over beat defaults.
                if let Some(info) = nodes.iter().find(|n| n.id == Some(norm)) {
                    let obj = info.val.as_object();
                    if field == "show" {
                        let has_start = obj
                            .and_then(|o| o.get("start"))
                            .is_some_and(|v| !v.is_null());
                        let has_trigger = obj
                            .and_then(|o| o.get("triggerBy"))
                            .is_some_and(|v| !v.is_null());
                        if has_start || has_trigger {
                            issues.push(ValidationError {
                                path: format!("{}/beats/{}/{}/{}", scene_path, b_idx, field, t_idx),
                                message: format!(
                                    "Beat 'show' target '{}' has an explicit {} which overrides the beat timing",
                                    norm,
                                    if has_trigger { "'triggerBy'" } else { "'start'" }
                                ),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some(
                                    "Remove the node-level timing to let the beat drive it, or remove the beat target to keep explicit timing.".to_string(),
                                ),
                                scene: Some(scene_id.to_string()),
                                scene_index: Some(scene_index),
                                node_id: Some(norm.to_string()),
                                node_tag: Some(info.tag.to_string()),
                                file: None,
                            });
                        }
                    }
                    if field == "hide" {
                        let has_end = obj
                            .and_then(|o| o.get("end"))
                            .is_some_and(|v| !v.is_null());
                        let has_dur = obj
                            .and_then(|o| o.get("duration"))
                            .is_some_and(|v| !v.is_null());
                        if has_end || has_dur {
                            issues.push(ValidationError {
                                path: format!("{}/beats/{}/{}/{}", scene_path, b_idx, field, t_idx),
                                message: format!(
                                    "Beat 'hide' target '{}' has an explicit {} which overrides the beat exit",
                                    norm,
                                    if has_end { "'end'" } else { "'duration'" }
                                ),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some(
                                    "Remove the node-level timing to let the beat drive it, or remove the beat target to keep explicit timing.".to_string(),
                                ),
                                scene: Some(scene_id.to_string()),
                                scene_index: Some(scene_index),
                                node_id: Some(norm.to_string()),
                                node_tag: Some(info.tag.to_string()),
                                file: None,
                            });
                        }
                    }
                }
            }
        }
    }
}

/// Shared easing validation: strict parse via [`EasingSpec`], fuzzy suggestions
/// for unknown names, clamp warnings for out-of-range spring args, and an
/// overshoot guard for transitions.
#[allow(clippy::too_many_arguments)]
fn validate_easing_str(
    easing: &str,
    path: String,
    node_label: &str,
    scene_id: &str,
    scene_index: usize,
    node_id: Option<String>,
    node_tag: Option<String>,
    issues: &mut Vec<ValidationError>,
    is_transition: bool,
) {
    match EasingSpec::parse(easing) {
        Ok(EasingSpec::Named(name)) => {
            if !KNOWN_EASINGS.contains(&name.as_str()) {
                let suggestion = if let Some(best) = find_best_match(easing, KNOWN_EASINGS, 3) {
                    Some(format!("Did you mean '{}'?", best))
                } else {
                    Some("Valid easings: 'linear', 'ease', 'easeIn', 'easeOut', 'easeInOut', 'spring', 'springSnappy', 'cubic-bezier(...)', 'steps(...)', or 'spring(stiffness: 120, damping: 14)'. Fallback is 'easeOut'.".to_string())
                };
                issues.push(ValidationError {
                    path: path.clone(),
                    message: format!("Unknown easing curve '{}' on {}", easing, node_label),
                    severity: ValidationSeverity::Warning,
                    suggestion,
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: node_id.clone(),
                    node_tag: node_tag.clone(),
                    file: None,
                });
            }
        }
        Ok(_) => {
            if let Some(note) = spring_out_of_range_note(easing) {
                issues.push(ValidationError {
                    path: path.clone(),
                    message: format!("Easing '{}' on {}: {}", easing, node_label, note),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some("Values are clamped at render time; adjust them to be within range to silence this warning.".to_string()),
                    scene: Some(scene_id.to_string()),
                    scene_index: Some(scene_index),
                    node_id: node_id.clone(),
                    node_tag: node_tag.clone(),
                    file: None,
                });
            }
        }
        Err(e) => {
            let suggestion = if let Some(param) = &e.param {
                if let Some(best) = find_best_match(param, KNOWN_EASINGS, 3) {
                    // Param names are not easing names; prefer the parser hint.
                    let _ = best;
                    None::<String>
                } else {
                    None
                }
            } else {
                None
            };
            let suggestion = suggestion.or_else(|| {
                if e.param.is_some() {
                    Some(format!("{} Valid spring params: stiffness(k), damping(c), mass(m), velocity(v). Example: 'spring(stiffness: 120, damping: 14)'.", e.reason))
                } else {
                    Some(format!("{}. Valid easings: 'linear', 'easeInOut', 'spring', 'springSnappy', 'cubic-bezier(0.25, 0.1, 0.25, 1)', 'steps(4)', or 'spring(120, 14)'. Fallback is 'easeOut'.", e.reason))
                }
            });
            issues.push(ValidationError {
                path: path.clone(),
                message: format!("Invalid easing '{}' on {}: {}", easing, node_label, e.reason),
                severity: ValidationSeverity::Warning,
                suggestion,
                scene: Some(scene_id.to_string()),
                scene_index: Some(scene_index),
                node_id: node_id.clone(),
                node_tag: node_tag.clone(),
                file: None,
            });
        }
    }
    if is_transition {
        let lower = easing.to_ascii_lowercase();
        if lower.contains("spring") || lower.contains("elastic") || lower.contains("back") {
            issues.push(ValidationError {
                path,
                message: format!("Easing '{}' on {} can overshoot outside 0..1; transition blends clamp progress, which may flatten the spring feel", easing, node_label),
                severity: ValidationSeverity::Warning,
                suggestion: Some("Prefer 'easeInOut' / 'easeOut' for transitions, or keep the spring and verify the cut in a strip test.".to_string()),
                scene: Some(scene_id.to_string()),
                scene_index: Some(scene_index),
                node_id,
                node_tag,
                file: None,
            });
        }
    }
}

#[cfg(test)]
mod nested_ref_tests {
    use serde_json::json;

    #[test]
    fn test_invalid_word_ref_in_presenter_action_reports_rfc6902_path() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [
                    {"tag": "narrator", "id": "vo", "attrs": {"text": "hello world"}},
                    {"tag": "presenter", "id": "p", "attrs": {
                        "actions": [{"at": "missing@word:hello", "do": "point", "target": "#card"}]
                    }}
                ]
            }]
        });
        let report = crate::validate_project_value(&project);
        let hit = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/1/attrs/actions/0/at");
        assert!(hit.is_some(), "expected RFC6902 error at actions/0/at, got: {:?}", report.errors);
    }

    #[test]
    fn test_invalid_word_ref_in_cursor_waypoint_reports_rfc6902_path() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [
                    {"tag": "narrator", "id": "vo", "attrs": {"text": "hello world"}},
                    {"tag": "cursor", "id": "cur", "attrs": {
                        "waypoints": [{"time": "missing@word:hello", "x": 10, "y": 20}]
                    }}
                ]
            }]
        });
        let report = crate::validate_project_value(&project);
        let hit = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/1/attrs/waypoints/0/time");
        assert!(hit.is_some(), "expected RFC6902 error at waypoints/0/time, got: {:?}", report.errors);
    }

    #[test]
    fn test_invalid_word_ref_in_diagram_step_reports_rfc6902_path() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "nodes": [
                    {"tag": "narrator", "id": "vo", "attrs": {"text": "hello world"}},
                    {"tag": "diagram", "id": "arch", "attrs": {
                        "nodes": [{"id": "api", "label": "API"}],
                        "steps": [{"at": "missing@word:hello", "reveal": ["api"]}]
                    }}
                ]
            }]
        });
        let report = crate::validate_project_value(&project);
        let hit = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/1/attrs/steps/0/at");
        assert!(hit.is_some(), "expected RFC6902 error at steps/0/at, got: {:?}", report.errors);
    }

    #[test]
    fn test_beats_at_unknown_ref_reports_rfc6902_path() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "beats": [{"at": "missing@word:hello", "show": ["#hero"]}],
                "nodes": [
                    {"tag": "narrator", "id": "vo", "attrs": {"text": "hello world"}},
                    {"tag": "div", "id": "hero"}
                ]
            }]
        });
        let report = crate::validate_project_value(&project);
        let hit = report.errors.iter().find(|e| e.path == "/scenes/0/beats/0/at");
        assert!(hit.is_some(), "expected RFC6902 error at beats/0/at, got: {:?}", report.errors);
    }

    #[test]
    fn test_beats_unknown_target_and_hash_normalization() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "beats": [
                    {"at": "1s", "show": ["#card-1"]},
                    {"at": "2s", "show": ["#ghost"]},
                    {"at": "2s", "hide": ["card-1"]}
                ],
                "nodes": [
                    {"tag": "div", "id": "card-1"}
                ]
            }]
        });
        let report = crate::validate_project_value(&project);
        // `#card-1` normalizes to `card-1` and passes.
        assert!(
            !report.errors.iter().any(|e| e.path == "/scenes/0/beats/0/show/0"),
            "hash-prefixed target should pass, got: {:?}",
            report.errors
        );
        // Unknown `ghost` errors with exact pointer.
        let hit = report.errors.iter().find(|e| e.path == "/scenes/0/beats/1/show/0");
        assert!(hit.is_some(), "expected unknown target error, got: {:?}", report.errors);
        // Bare `card-1` (no hash) also normalizes and passes.
        assert!(
            !report.errors.iter().any(|e| e.path == "/scenes/0/beats/2/hide/0"),
            "bare id should pass, got: {:?}",
            report.errors
        );
    }

    #[test]
    fn test_beats_stagger_must_be_absolute() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "beats": [{"at": "1s", "show": ["#a"], "stagger": "vo@start"}],
                "nodes": [{"tag": "div", "id": "a"}]
            }]
        });
        let report = crate::validate_project_value(&project);
        let hit = report.errors.iter().find(|e| e.path == "/scenes/0/beats/0/stagger");
        assert!(hit.is_some(), "expected stagger error, got: {:?}", report.errors);
    }

    #[test]
    fn test_beats_conflict_warnings_for_explicit_timing() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "6s",
                "beats": [
                    {"at": "1s", "show": ["#a"]},
                    {"at": "2s", "hide": ["#b"]}
                ],
                "nodes": [
                    {"tag": "div", "id": "a", "start": "2s"},
                    {"tag": "div", "id": "b", "duration": "1s"}
                ]
            }]
        });
        let report = crate::validate_project_value(&project);
        let all: Vec<_> = report.errors.iter().chain(report.warnings.iter()).collect();
        let show_warn = all.iter().find(|e| e.path == "/scenes/0/beats/0/show/0");
        assert!(show_warn.is_some(), "expected show conflict warning, got errors: {:?} warnings: {:?}", report.errors, report.warnings);
        assert_eq!(show_warn.unwrap().severity, crate::validator::ValidationSeverity::Warning);
        let hide_warn = all.iter().find(|e| e.path == "/scenes/0/beats/1/hide/0");
        assert!(hide_warn.is_some(), "expected hide conflict warning, got errors: {:?} warnings: {:?}", report.errors, report.warnings);
    }

    #[test]
    fn test_beats_nested_child_target_resolves() {
        let project = json!({
            "meta": {"title": "t", "width": 1920, "height": 1080, "fps": 30},
            "scenes": [{
                "id": "s",
                "duration": "5s",
                "beats": [{"at": "1s", "show": ["#nested"]}],
                "nodes": [{
                    "tag": "div", "id": "wrap",
                    "children": [{"tag": "div", "id": "nested"}]
                }]
            }]
        });
        let report = crate::validate_project_value(&project);
        assert!(
            !report.errors.iter().any(|e| e.path == "/scenes/0/beats/0/show/0"),
            "nested child id should resolve, got: {:?}",
            report.errors
        );
    }
}
