//! Word-reference auto-detection.
//!
//! The alignment pipeline is expensive (HTTP round-trip, ONNX inference,
//! audio decode), so it must run only when the project actually uses
//! word-level timing. This module answers that question with a single linear
//! scan over the expanded project: `true` when any `start` / `end` /
//! `duration` / `triggerBy` / animation `trigger` parses to a
//! [`TimeAnchor::Word`].
//!
//! Runs on the **expanded** project (templates can inject word refs), before
//! any alignment I/O. Cost is one parse attempt per timing string —
//! microseconds, no filesystem or network access.

use j2v_types::{Node, Project};

use crate::parser::{parse_duration_value, parse_time_value};
use crate::types::{DurationValue, TimeAnchor, TimeValue};

fn value_uses_word(tv: &TimeValue) -> bool {
    match tv {
        TimeValue::Absolute { .. } => false,
        TimeValue::Relative { anchor, .. } => matches!(anchor, TimeAnchor::Word { .. } | TimeAnchor::WordAfter { .. }),
    }
}

fn duration_uses_word(dv: &DurationValue) -> bool {
    match dv {
        DurationValue::Value(tv) => value_uses_word(tv),
        DurationValue::Until { target_anchor, .. } => {
            matches!(target_anchor, TimeAnchor::Word { .. } | TimeAnchor::WordAfter { .. })
        }
    }
}

fn str_uses_word(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if !lower.contains("@word:") && !lower.contains("@phrase:") && !lower.contains("@after:") {
        return false;
    }
    parse_time_value(s).map(|tv| value_uses_word(&tv)).unwrap_or(false)
        || parse_duration_value(s)
            .map(|dv| duration_uses_word(&dv))
            .unwrap_or(false)
}

fn node_uses_word(node: &Node) -> bool {
    if node.tag.eq_ignore_ascii_case("captions")
        && node
            .attrs
            .get("audioId")
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false)
    {
        return true;
    }
    if node.start.as_deref().map(str_uses_word).unwrap_or(false) {
        return true;
    }
    if node.end.as_deref().map(str_uses_word).unwrap_or(false) {
        return true;
    }
    if node.duration.as_deref().map(str_uses_word).unwrap_or(false) {
        return true;
    }
    if let Some(tb) = &node.trigger_by {
        if tb.to_vec().iter().any(|s| str_uses_word(s)) {
            return true;
        }
    }
    if node
        .animations
        .iter()
        .any(|a| !a.trigger.trim().is_empty() && str_uses_word(&a.trigger))
    {
        return true;
    }
    if node
        .animations
        .iter()
        .any(|a| a.trigger_by.as_ref().map(|t| t.to_vec().iter().any(|s| str_uses_word(s))).unwrap_or(false))
    {
        return true;
    }
    if node.tag.eq_ignore_ascii_case("diagram") || node.tag.eq_ignore_ascii_case("flow") {
        if let Some(arr) = node.attrs.get("steps").and_then(|v| v.as_array()) {
            if arr
                .iter()
                .filter_map(|s| s.get("at").and_then(|v| v.as_str()))
                .any(str_uses_word)
            {
                return true;
            }
        }
    }
    if node.tag.eq_ignore_ascii_case("presenter") {
        if let Some(arr) = node.attrs.get("actions").and_then(|v| v.as_array()) {
            for act in arr {
                for key in ["at", "until"] {
                    if act.get(key).and_then(|v| v.as_str()).is_some_and(str_uses_word) {
                        return true;
                    }
                }
            }
        }
    }
    if node.tag.eq_ignore_ascii_case("cursor") {
        if let Some(arr) = node.attrs.get("waypoints").and_then(|v| v.as_array()) {
            if arr
                .iter()
                .filter_map(|wp| wp.get("time").and_then(|v| v.as_str()))
                .any(str_uses_word)
            {
                return true;
            }
        }
    }
    node.children.iter().any(node_uses_word)
}

/// Returns `true` when any node in any scene (or overlay) references a
/// word-level anchor. When this is `false` and mode is `auto`, the entire
/// alignment pipeline is skipped: no HTTP, no model, no sidecar I/O.
pub fn project_uses_word_refs(project: &Project) -> bool {
    project
        .scenes
        .iter()
        .any(|s| s.beats.iter().any(|b| str_uses_word(&b.at)) || s.nodes.iter().any(node_uses_word))
        || project.overlays.iter().any(node_uses_word)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node_with(start: Option<&str>, trigger: Option<&str>) -> Node {
        Node {
            tag: "div".to_string(),
            start: start.map(|s| s.to_string()),
            animations: trigger
                .map(|t| vec![j2v_types::PropertyAnimation {
                    trigger_by: None,
                    trigger: t.to_string(),
                    duration: "1s".to_string(),
                    easing: None,
                    color_space: None,
                    hue: None,
                    properties: Default::default(),
                }])
                .unwrap_or_default(),
            ..Default::default()
        }
    }

    #[test]
    fn detects_word_refs_in_start_and_triggers() {
        assert!(str_uses_word("vo@word:hello"));
        assert!(str_uses_word("vo@word:engine#2~end +0.2s"));
        assert!(str_uses_word("until:vo@word:\"new engine\"~end | 0.4s"));
        assert!(!str_uses_word("vo@start +0.2s"));
        assert!(!str_uses_word("speech_1@end"));
        assert!(!str_uses_word("2.5s"));
        // Mentions "word" without the anchor separator: not a ref.
        assert!(!str_uses_word("wordy@start"));

        let n = node_with(Some("vo@word:hello"), None);
        assert!(node_uses_word(&n));
        let n = node_with(None, Some("vo@word:1 +0.5s"));
        assert!(node_uses_word(&n));

        let mut cap = Node {
            tag: "captions".to_string(),
            ..Default::default()
        };
        cap.attrs.insert("audioId".to_string(), serde_json::json!("voice1"));
        assert!(node_uses_word(&cap));
        let n = node_with(Some("vo@end"), None);
        assert!(!node_uses_word(&n));

        let mut diag = Node {
            tag: "diagram".to_string(),
            ..Default::default()
        };
        diag.attrs.insert(
            "steps".to_string(),
            serde_json::json!([{"at": "vo@word:gateway", "reveal": ["api"]}]),
        );
        assert!(node_uses_word(&diag));
    }

    #[test]
    fn detects_word_refs_only_in_beats() {
        use j2v_types::{Project, ProjectMeta, Scene, SceneBeat};
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("5s".to_string()),
                background: None,
                transition: None,
                beats: vec![SceneBeat {
                    at: "vo@word:pipeline".to_string(),
                    show: vec!["#hero".to_string()],
                    dim: vec![],
                    hide: vec![],
                    preset: None,
                    stagger: None,
                }],
                nodes: vec![Node {
                    tag: "div".to_string(),
                    id: Some("hero".to_string()),
                    ..Default::default()
                }],
            }],
            ..Default::default()
        };
        assert!(project_uses_word_refs(&project));
        let plain = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("5s".to_string()),
                background: None,
                transition: None,
                beats: vec![SceneBeat {
                    at: "1s".to_string(),
                    show: vec!["#hero".to_string()],
                    dim: vec![],
                    hide: vec![],
                    preset: None,
                    stagger: None,
                }],
                nodes: vec![Node {
                    tag: "div".to_string(),
                    id: Some("hero".to_string()),
                    ..Default::default()
                }],
            }],
            ..Default::default()
        };
        assert!(!project_uses_word_refs(&plain));
    }
}
