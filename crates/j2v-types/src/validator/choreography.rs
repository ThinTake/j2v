//! Progressive-choreography lints.
//!
//! The single most common authoring mistake in AI-generated J2V videos is the
//! "faded PowerPoint slide": every card is mounted at `t = 0s` with
//! `opacity: 0.28` and then brightened on a spoken `@word:` anchor. Viewers can
//! read the whole scene before the narrator introduces it, so the video feels
//! like a slide deck being highlighted instead of a motion-graphics piece.
//!
//! These lints are warnings (never errors) so they steer the author toward
//! progressive mounting without blocking a render.

use serde_json::Value;

use super::issue::{format_node_label, ValidationError, ValidationSeverity};
use super::pointer::JsonPointer;

/// Opacity at or below this value, pre-seeded at scene start, is considered
/// "faded" (readable-but-dim) rather than a deliberate entrance.
const FADED_OPACITY_CEILING: f64 = 0.6;

/// Audits every node in a scene for the faded-spoiler anti-pattern.
pub fn validate_scene_choreography(
    scene_val: &Value,
    scene_ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let Some(nodes) = scene_val.get("nodes").and_then(|v| v.as_array()) else {
        return;
    };

    let beat_managed = collect_beat_managed_ids(scene_val);

    let mut nodes_ptr = scene_ptr.clone();
    nodes_ptr.push("nodes");
    for (idx, node) in nodes.iter().enumerate() {
        nodes_ptr.push_index(idx);
        walk_node(node, &nodes_ptr, scene_idx, scene_id, &beat_managed, issues);
        nodes_ptr.pop();
    }
}

/// Ids progressively mounted by `beats[*].show` with a non-zero `at`.
///
/// Such nodes resolve to a later `resolved_start` during timeline resolution,
/// so they must not be treated as pre-mounted at `t = 0s` for the
/// faded-spoiler lint. Beats at a true-zero time (`"0s"`) still mount at the
/// first frame and are therefore not exempt.
fn collect_beat_managed_ids(scene_val: &Value) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    let Some(beats) = scene_val.get("beats").and_then(|v| v.as_array()) else {
        return out;
    };
    for beat in beats {
        let Some(obj) = beat.as_object() else {
            continue;
        };
        let at_zero = obj
            .get("at")
            .and_then(|v| v.as_str())
            .map(is_zero_time)
            .unwrap_or(true);
        if at_zero {
            continue;
        }
        if let Some(show) = obj.get("show").and_then(|v| v.as_array()) {
            for tok in show {
                if let Some(raw) = tok.as_str() {
                    let norm = raw.trim().trim_start_matches('#').trim();
                    if !norm.is_empty() {
                        out.insert(norm.to_string());
                    }
                }
            }
        }
    }
    out
}

fn walk_node(
    node: &Value,
    ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    beat_managed: &std::collections::HashSet<String>,
    issues: &mut Vec<ValidationError>,
) {
    let node_id = node.get("id").and_then(|v| v.as_str());
    let is_beat_managed = node_id
        .map(|id| beat_managed.contains(id.trim()))
        .unwrap_or(false);
    if !is_beat_managed && mounts_at_scene_start(node) {
        lint_faded_spoilers(node, ptr, scene_idx, scene_id, issues);
    }

    if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        let mut child_ptr = ptr.clone();
        child_ptr.push("children");
        for (idx, child) in children.iter().enumerate() {
            child_ptr.push_index(idx);
            walk_node(child, &child_ptr, scene_idx, scene_id, beat_managed, issues);
            child_ptr.pop();
        }
    }
}

/// True when the node (or a template-expanded equivalent) is on screen from the
/// first frame of the scene.
fn mounts_at_scene_start(node: &Value) -> bool {
    if let Some(trigger) = node.get("triggerBy") {
        // A word/node anchor always mounts later than the scene start.
        if !trigger.is_null() {
            return false;
        }
    }

    match node.get("start") {
        // No `start` means the scene resolves it to 0 by default.
        None | Some(Value::Null) => true,
        Some(Value::Number(n)) => n.as_f64().map(|v| v <= 0.0).unwrap_or(true),
        Some(Value::String(s)) => is_zero_time(s),
        Some(_) => true,
    }
}

fn is_zero_time(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() {
        return true;
    }
    if let Ok(v) = s.parse::<f64>() {
        return v <= 0.0;
    }
    let lower = s.to_ascii_lowercase();
    let (num, _unit) = lower.split_at(
        lower
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
            .unwrap_or(lower.len()),
    );
    num.parse::<f64>().map(|v| v <= 0.0).unwrap_or(false)
}

fn lint_faded_spoilers(
    node: &Value,
    ptr: &JsonPointer,
    scene_idx: usize,
    scene_id: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let Some(animations) = node.get("animations").and_then(|v| v.as_array()) else {
        return;
    };

    for (anim_idx, anim) in animations.iter().enumerate() {
        // The anti-pattern is specifically a *word-synced* faded reveal: the card
        // sits on screen from `t = 0s` and is brightened when the narrator reaches
        // it. Plain numeric `trigger` keyframes are ordinary timed animation, so
        // they are not flagged.
        if anim.get("triggerBy").is_none() {
            continue;
        }
        // A keyframe that begins at the very start of the scene is an entrance,
        // not a spoiler.
        if starts_at_local_zero(anim, anim_idx) {
            continue;
        }

        let Some(properties) = anim.get("properties").and_then(|v| v.as_object()) else {
            continue;
        };

        for (prop, keyframe) in properties {
            if !is_opacity_property(prop) {
                continue;
            }
            let Some(from) = keyframe.get("from") else {
                continue;
            };
            let Some(from_opacity) = as_number(from) else {
                continue;
            };
            if from_opacity >= FADED_OPACITY_CEILING {
                continue;
            }

            let trigger = anim_trigger_label(anim);
            let node_id = node.get("id").and_then(|v| v.as_str());
            let node_tag = node.get("tag").and_then(|v| v.as_str());
            let label = format_node_label(node_tag, node_id);

            let mut path = ptr.clone();
            path.push("animations");
            path.push_index(anim_idx);
            path.push("properties");
            path.push(prop);
            path.push("from");

            issues.push(ValidationError {
                path: path.to_rfc6902(),
                message: format!(
                    "Faded-spoiler anti-pattern on {}: it is on screen from the scene start at \
                     opacity {} while waiting for '{}'. Viewers read the whole scene before the \
                     narrator introduces it, which makes the video feel like a PowerPoint slide.",
                    label, from_opacity, trigger
                ),
                severity: ValidationSeverity::Warning,
                suggestion: Some(
                    "Mount the node when it is spoken instead: move this animation to the node \
                     level via \"triggerBy\": \"vo@word:...\" + an `animationIn` preset (popIn / \
                     slideInRight / fadeInUp). Reserve `opacity` dimming (1.0 -> 0.45) for \
                     receding a node that was already read."
                        .to_string(),
                ),
                scene: scene_id.map(|s| s.to_string()),
                scene_index: Some(scene_idx),
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
            // One warning per node is enough signal; the rest are the same fix.
            return;
        }
    }
}

fn is_opacity_property(prop: &str) -> bool {
    let stripped = prop
        .strip_prefix("style.")
        .or_else(|| prop.strip_prefix("style-"))
        .unwrap_or(prop);
    stripped.eq_ignore_ascii_case("opacity")
}

fn starts_at_local_zero(anim: &Value, anim_idx: usize) -> bool {
    if let Some(trigger_by) = anim.get("triggerBy") {
        if !trigger_by.is_null() {
            return false;
        }
    }
    match anim.get("trigger") {
        None | Some(Value::Null) => anim_idx == 0,
        Some(Value::String(s)) => is_zero_time(s),
        Some(Value::Number(n)) => n.as_f64().map(|v| v <= 0.0).unwrap_or(false),
        Some(_) => false,
    }
}

fn anim_trigger_label(anim: &Value) -> String {
    if let Some(Value::String(s)) = anim.get("triggerBy") {
        return s.clone();
    }
    if let Some(Value::Array(items)) = anim.get("triggerBy") {
        let joined = items
            .iter()
            .filter_map(|v| v.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if !joined.is_empty() {
            return joined;
        }
    }
    if let Some(Value::String(s)) = anim.get("trigger") {
        if !s.trim().is_empty() {
            return s.clone();
        }
    }
    "a later trigger".to_string()
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(scene: Value) -> Vec<ValidationError> {
        let mut issues = Vec::new();
        validate_scene_choreography(&scene, &JsonPointer::root(), 0, Some("s0"), &mut issues);
        issues
    }

    fn scene_with(node: Value) -> Value {
        json!({ "id": "s0", "nodes": [node] })
    }

    #[test]
    fn flags_faded_card_mounted_at_zero() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "id": "card-2",
            "start": "0s",
            "animations": [{
                "triggerBy": "vo@word:second",
                "duration": "0.6s",
                "properties": { "opacity": { "from": 0.28, "to": 1.0 } }
            }]
        })));
        assert_eq!(issues.len(), 1, "expected one faded-spoiler warning");
        assert_eq!(
            issues[0].path,
            "/nodes/0/animations/0/properties/opacity/from"
        );
        assert_eq!(issues[0].severity, ValidationSeverity::Warning);
    }

    #[test]
    fn allows_receding_an_already_read_card() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "id": "card-1",
            "triggerBy": "vo@word:first",
            "animations": [{
                "triggerBy": "vo@word:second",
                "duration": "0.45s",
                "properties": { "opacity": { "from": 1.0, "to": 0.45 } }
            }]
        })));
        assert!(issues.is_empty(), "unexpected warnings: {:?}", issues);
    }

    #[test]
    fn allows_mounting_at_zero_outside_the_faded_range() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "animations": [{
                "triggerBy": "vo@word:later",
                "duration": "0.4s",
                "properties": { "opacity": { "from": 0.85, "to": 1.0 } }
            }]
        })));
        assert!(issues.is_empty(), "unexpected warnings: {:?}", issues);
    }

    #[test]
    fn allows_first_opacity_keyframe_starting_at_zero() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "animations": [{
                "duration": "0.5s",
                "properties": { "opacity": { "from": 0.2, "to": 1.0 } }
            }]
        })));
        assert!(
            issues.is_empty(),
            "an entrance keyframe at t=0 is not a spoiler: {:?}",
            issues
        );
    }

    #[test]
    fn allows_numeric_timed_opacity_animation() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "animations": [{
                "trigger": "1.4s",
                "duration": "0.6s",
                "properties": { "opacity": { "from": 0.15, "to": 1.0 } }
            }]
        })));
        assert!(
            issues.is_empty(),
            "numeric timed keyframes are not word-synced spoilers: {:?}",
            issues
        );
    }

    #[test]
    fn walks_nested_children() {
        let issues = run(scene_with(json!({
            "tag": "div",
            "start": "0s",
            "children": [{
                "tag": "div",
                "id": "nested-card",
                "animations": [{
                    "triggerBy": "vo@word:third",
                    "duration": "0.5s",
                    "properties": { "opacity": { "from": 0.3, "to": 1.0 } }
                }]
            }]
        })));
        assert_eq!(issues.len(), 1);
        assert_eq!(
            issues[0].path,
            "/nodes/0/children/0/animations/0/properties/opacity/from"
        );
        assert_eq!(issues[0].node_id.as_deref(), Some("nested-card"));
    }

    #[test]
    fn beat_managed_nodes_are_not_flagged() {
        let scene = json!({
            "id": "s0",
            "beats": [{"at": "vo@word:second", "show": ["#card-2"]}],
            "nodes": [{
                "tag": "div",
                "id": "card-2",
                "animations": [{
                    "triggerBy": "vo@word:second",
                    "duration": "0.6s",
                    "properties": { "opacity": { "from": 0.28, "to": 1.0 } }
                }]
            }]
        });
        let issues = run(scene);
        assert!(issues.is_empty(), "beat-managed node should not flag: {:?}", issues);
    }

    #[test]
    fn beat_at_zero_still_flags() {
        let scene = json!({
            "id": "s0",
            "beats": [{"at": "0s", "show": ["#card-2"]}],
            "nodes": [{
                "tag": "div",
                "id": "card-2",
                "start": "0s",
                "animations": [{
                    "triggerBy": "vo@word:second",
                    "duration": "0.6s",
                    "properties": { "opacity": { "from": 0.28, "to": 1.0 } }
                }]
            }]
        });
        let issues = run(scene);
        assert_eq!(issues.len(), 1, "zero-at beat still mounts at start: {:?}", issues);
    }
}
