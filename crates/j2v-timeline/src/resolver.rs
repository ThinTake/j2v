use std::collections::{HashMap, HashSet};
use thiserror::Error;

use j2v_types::{compute_node_styles_with_theme_and_props, StyleContext, DEFAULT_ROOT_FONT_SIZE};

use crate::narrator::estimate_narrator_duration;
use crate::parser::{parse_duration_value, parse_time_value};
use crate::words::{describe_word_selector, match_word_span_scoped};
use crate::types::{
    DurationValue, ResolvedNode, ResolvedProject, ResolvedScene, ResolvedTransition, TimeAnchor,
    TimeValue, WordSelector, WordSubAnchor,
};

#[derive(Error, Debug, PartialEq)]
pub enum TimelineError {
    #[error("Circular time reference detected in scene '{scene_id}': dependency cycle involving node '{node_id}'")]
    CycleDetected { scene_id: String, node_id: String },

    #[error("Unknown node reference: '{target_id}' referenced in scene '{scene_id}'")]
    UnknownReference {
        scene_id: String,
        target_id: String,
    },

    #[error("Parse error for time expression '{value}': {reason}")]
    ParseError { value: String, reason: String },

    #[error("Word-level anchor '{reference}' in scene '{scene_id}': narrator '{narrator_id}' {reason}")]
    WordAnchor {
        scene_id: String,
        narrator_id: String,
        reference: String,
        reason: String,
    },
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
struct InternalNodeEntry {
    id: String,
    parent_id: Option<String>,
    node: j2v_types::Node,
    parsed_start: Option<TimeValue>,
    parsed_duration: Option<DurationValue>,
    parsed_end: Option<TimeValue>,
    trigger_by: Vec<TimeValue>,
}

pub struct SceneResolver<'a> {
    scene_id: &'a str,
    fps: u32,
    nodes: HashMap<String, InternalNodeEntry>,
    resolved_starts: HashMap<String, f64>,
    resolved_ends: HashMap<String, f64>,
    computing: HashSet<String>,
    /// Word tables for nodes indexed outside this resolver (overlay
    /// resolvers pre-populate scene narrators here). Scene-internal refs
    /// use the indexed entries directly.
    word_tables: HashMap<String, Vec<j2v_types::WordTiming>>,
    pub warnings: Vec<crate::types::TimelineWarning>,
}

impl<'a> SceneResolver<'a> {
    pub fn new(scene_id: &'a str, fps: u32) -> Self {
        Self {
            scene_id,
            fps,
            nodes: HashMap::new(),
            resolved_starts: HashMap::new(),
            resolved_ends: HashMap::new(),
            computing: HashSet::new(),
            word_tables: HashMap::new(),
            warnings: Vec::new(),
        }
    }

    pub fn index_nodes(&mut self, nodes: &[j2v_types::Node], parent_id: Option<String>) -> Result<(), TimelineError> {
        for (idx, node) in nodes.iter().enumerate() {
            let id = node.id.clone().unwrap_or_else(|| {
                if let Some(pid) = &parent_id {
                    format!("{}_child_{}", pid, idx)
                } else {
                    format!("node_{}", idx)
                }
            });

            let parsed_start = if let Some(s) = &node.start {
                Some(parse_time_value(s).map_err(|e| TimelineError::ParseError {
                    value: s.clone(),
                    reason: e,
                })?)
            } else {
                None
            };

            let parsed_duration = if let Some(d) = &node.duration {
                Some(parse_duration_value(d).map_err(|e| TimelineError::ParseError {
                    value: d.clone(),
                    reason: e,
                })?)
            } else {
                None
            };

            let parsed_end = if let Some(e) = &node.end {
                Some(parse_time_value(e).map_err(|err| TimelineError::ParseError {
                    value: e.clone(),
                    reason: err,
                })?)
            } else {
                None
            };

            let mut trigger_by = Vec::new();
            if let Some(tb) = &node.trigger_by {
                for s in tb.to_vec() {
                    let tv = parse_time_value(&s).map_err(|e| TimelineError::ParseError {
                        value: s,
                        reason: e,
                    })?;
                    trigger_by.push(tv);
                }
            }

            self.nodes.insert(
                id.clone(),
                InternalNodeEntry {
                    id: id.clone(),
                    parent_id: parent_id.clone(),
                    node: node.clone(),
                    parsed_start,
                    parsed_duration,
                    parsed_end,
                    trigger_by,
                },
            );

            if !node.children.is_empty() {
                self.index_nodes(&node.children, Some(id))?;
            }
        }
        Ok(())
    }

    pub fn resolve_start(&mut self, id: &str) -> Result<f64, TimelineError> {
        if let Some(&start) = self.resolved_starts.get(id) {
            return Ok(start);
        }

        let comp_key = format!("{}:start", id);
        if self.computing.contains(&comp_key) {
            return Err(TimelineError::CycleDetected {
                scene_id: self.scene_id.to_string(),
                node_id: id.to_string(),
            });
        }
        self.computing.insert(comp_key.clone());

        let entry = self.nodes.get(id).cloned().ok_or_else(|| TimelineError::UnknownReference {
            scene_id: self.scene_id.to_string(),
            target_id: id.to_string(),
        })?;

        let start = if !entry.trigger_by.is_empty() {
            let mut max_start: f64 = 0.0;
            for tv in &entry.trigger_by {
                max_start = max_start.max(self.resolve_time_value(tv)?);
            }
            max_start
        } else if let Some(parsed_s) = &entry.parsed_start {
            self.resolve_time_value(parsed_s)?
        } else if let Some(pid) = &entry.parent_id {
            self.resolve_start(pid)?
        } else {
            0.0
        };

        let quantized = (start * 1e6).round() / 1e6;
        self.computing.remove(&comp_key);
        self.resolved_starts.insert(id.to_string(), quantized);
        Ok(quantized)
    }

    pub fn resolve_end(&mut self, id: &str) -> Result<f64, TimelineError> {
        if let Some(&end) = self.resolved_ends.get(id) {
            return Ok(end);
        }

        let comp_key = format!("{}:end", id);
        if self.computing.contains(&comp_key) {
            return Err(TimelineError::CycleDetected {
                scene_id: self.scene_id.to_string(),
                node_id: id.to_string(),
            });
        }
        self.computing.insert(comp_key.clone());

        let start = self.resolve_start(id)?;
        let entry = self.nodes.get(id).cloned().ok_or_else(|| TimelineError::UnknownReference {
            scene_id: self.scene_id.to_string(),
            target_id: id.to_string(),
        })?;

        let end = if let Some(parsed_end) = &entry.parsed_end {
            self.resolve_time_value(parsed_end)?
        } else if let Some(dur_val) = &entry.parsed_duration {
            match dur_val {
                DurationValue::Value(tv) => {
                    let dur = self.resolve_time_value(tv)?;
                    start + dur
                }
                DurationValue::Until { target_id, target_anchor, offset, offset_unit, min_duration } => {
                    let target_time = self.resolve_anchor(target_id, target_anchor)?
                        + offset_unit.to_seconds(*offset, self.fps);
                    let min_dur = if let Some(md) = min_duration {
                        self.resolve_time_value(md)?
                    } else {
                        0.0
                    };
                    start + (target_time - start).max(min_dur)
                }
            }
        } else if entry.node.tag == "narrator" {
            let dur = if let Some(d_val) = entry.node.attrs.get("_tts_duration").and_then(|v| v.as_f64()) {
                d_val
            } else if let Some(d_val) = entry.node.attrs.get("speechDuration") {
                if let Some(n) = d_val.as_f64() {
                    n
                } else if let Some(s) = d_val.as_str() {
                    match crate::parse_time_value(s) {
                        Ok(tv) => self.resolve_time_value(&tv)?,
                        Err(_) => 1.0,
                    }
                } else {
                    1.0
                }
            } else {
                let pace = entry
                    .node
                    .attrs
                    .get("pace")
                    .or_else(|| entry.node.attrs.get("speed"))
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1.0);
                let text = entry
                    .node
                    .attrs
                    .get("text")
                    .and_then(|v| v.as_str())
                    .or_else(|| entry.node.content.as_deref())
                    .unwrap_or("");
                estimate_narrator_duration(text, pace)
            };
            start + dur
        } else if let Some(pid) = &entry.parent_id {
            // Child extends with parent
            self.resolve_end(pid)?
        } else {
            // Default visual duration fallback: 1 second or extends to scene
            start + 1.0
        };

        let quantized = (end * 1e6).round() / 1e6;
        self.computing.remove(&comp_key);
        self.resolved_ends.insert(id.to_string(), quantized);
        Ok(quantized)
    }

    fn resolve_time_value(&mut self, tv: &TimeValue) -> Result<f64, TimelineError> {
        match tv {
            TimeValue::Absolute { value, unit } => Ok(unit.to_seconds(*value, self.fps)),
            TimeValue::Relative { reference_id, anchor, offset, offset_unit } => {
                let ref_time = self.resolve_anchor(reference_id, anchor)?;
                let off = offset_unit.to_seconds(*offset, self.fps);
                let time = ref_time + off;
                if matches!(anchor, TimeAnchor::Word { .. } | TimeAnchor::WordAfter { .. }) {
                    let start = self.resolve_start(reference_id)?;
                    let end = self.resolve_end(reference_id)?;
                    Ok(time.clamp(start.min(end), start.max(end)))
                } else {
                    Ok(time)
                }
            }
        }
    }

    /// Rewrites every animation trigger on `node` to an absolute node-local
    /// number of seconds.
    ///
    /// `PropertyAnimation` uses the same trigger grammar as nodes
    /// (`triggerBy` references, `"0.5s"`, `"n1@end"`), but the evaluator works
    /// against node-local time. Resolving here keeps the animation crate free
    /// of scene-graph lookups. Empty triggers auto-sequence after the previous
    /// animation, matching the TS resolver.
    fn resolve_animation_triggers(
        &mut self,
        node: &mut j2v_types::Node,
        node_start: f64,
    ) -> Result<(), TimelineError> {
        let mut prev_end = 0.0f64;

        for anim in &mut node.animations {
            let trigger_by = anim
                .trigger_by
                .as_ref()
                .map(|t| t.to_vec())
                .unwrap_or_default();

            let local_start = if !trigger_by.is_empty() {
                let mut max_abs = 0.0f64;
                for ref_str in &trigger_by {
                    let tv = parse_time_value(ref_str).map_err(|reason| TimelineError::ParseError {
                        value: ref_str.clone(),
                        reason,
                    })?;
                    max_abs = max_abs.max(self.resolve_time_value(&tv)?);
                }
                (max_abs - node_start).max(0.0)
            } else if !anim.trigger.trim().is_empty() {
                match parse_time_value(&anim.trigger) {
                    Ok(tv) => {
                        let resolved = self.resolve_time_value(&tv)?;
                        match tv {
                            TimeValue::Absolute { .. } => resolved,
                            TimeValue::Relative { .. } => (resolved - node_start).max(0.0),
                        }
                    }
                    Err(_) => anim.trigger.trim().parse::<f64>().unwrap_or(0.0),
                }
            } else {
                // First animation defaults to 0s; later ones follow the
                // previous animation's resolved end.
                prev_end
            };

            let local_start = (local_start.max(0.0) * 1e6).round() / 1e6;
            anim.trigger = format_seconds(local_start);

            prev_end = local_start + self.resolve_animation_duration(&anim.duration);
        }

        Ok(())
    }

    fn resolve_animation_duration(&mut self, duration: &str) -> f64 {
        if let Ok(tv) = parse_time_value(duration) {
            match &tv {
                TimeValue::Absolute { value, unit } => unit.to_seconds(*value, self.fps),
                TimeValue::Relative { .. } => self.resolve_time_value(&tv).unwrap_or(0.0),
            }
        } else {
            duration.trim().parse::<f64>().unwrap_or(0.0)
        }
    }

    fn resolve_anchor(&mut self, id: &str, anchor: &TimeAnchor) -> Result<f64, TimelineError> {
        match anchor {
            TimeAnchor::Start => self.resolve_start(id),
            TimeAnchor::End => self.resolve_end(id),
            TimeAnchor::AnimationInEnd => self.resolve_animation_in_end(id),
            TimeAnchor::AnimationOutStart => self.resolve_animation_out_start(id),
            TimeAnchor::Percent(pct) => {
                let s = self.resolve_start(id)?;
                let e = self.resolve_end(id)?;
                Ok(s + (e - s) * pct)
            }
            TimeAnchor::Word { selector, sub } => self.resolve_word_anchor(id, selector, sub, None),
            TimeAnchor::WordAfter { after_node, selector, sub } => {
                let after_end = self.resolve_end(after_node)?;
                let narrator_start = self.resolve_start(id)?;
                let local_after = (after_end - narrator_start).max(0.0);
                self.resolve_word_anchor(id, selector, sub, Some(local_after))
            }
        }
    }

    /// End of a node's entrance animation (`node@in:end`). Without an
    /// `animationIn`, falls back to the node start (the validator warns).
    fn resolve_animation_in_end(&mut self, id: &str) -> Result<f64, TimelineError> {
        let start = self.resolve_start(id)?;
        let entry = self.nodes.get(id).cloned().ok_or_else(|| TimelineError::UnknownReference {
            scene_id: self.scene_id.to_string(),
            target_id: id.to_string(),
        })?;
        let anim = match entry.node.animation_in {
            Some(a) => a,
            None => return Ok(start),
        };
        let delay = match &anim.delay {
            Some(d) => self.animation_offset_secs(id, d)?,
            None => 0.0,
        };
        let dur = self.animation_offset_secs(id, &anim.duration)?;
        Ok(start + delay + dur)
    }

    /// Start of a node's exit animation (`node@out:start`). Without an
    /// `animationOut`, falls back to the node end (the validator warns).
    fn resolve_animation_out_start(&mut self, id: &str) -> Result<f64, TimelineError> {
        let end = self.resolve_end(id)?;
        let entry = self.nodes.get(id).cloned().ok_or_else(|| TimelineError::UnknownReference {
            scene_id: self.scene_id.to_string(),
            target_id: id.to_string(),
        })?;
        let anim = match entry.node.animation_out {
            Some(a) => a,
            None => return Ok(end),
        };
        let dur = self.animation_offset_secs(id, &anim.duration)?;
        Ok(end - dur)
    }

    /// Parse an `animationIn.delay` / `animationIn.duration` /
    /// `animationOut.duration` value as absolute seconds. Relative values are
    /// meaningless here and rejected.
    fn animation_offset_secs(&mut self, id: &str, value: &str) -> Result<f64, TimelineError> {
        let tv = parse_time_value(value).map_err(|reason| TimelineError::ParseError {
            value: value.to_string(),
            reason,
        })?;
        match tv {
            TimeValue::Absolute { value, unit } => Ok(unit.to_seconds(value, self.fps)),
            TimeValue::Relative { .. } => Err(TimelineError::ParseError {
                value: value.to_string(),
                reason: format!(
                    "animation timing on '{}' must be an absolute duration (e.g. \"0.6s\", \"30f\")",
                    id
                ),
            }),
        }
    }

    /// Resolves a word-level anchor against a narrator's injected [`WordTiming`]
    /// table. Words are stored in narrator-local seconds, so the anchor is the
    /// narrator's scene-relative start plus the word offset, clamped to the
    /// narrator interval (a `+0.5s` offset past the last word saturates).
    fn resolve_word_anchor(
        &mut self,
        id: &str,
        selector: &WordSelector,
        sub: &WordSubAnchor,
        after_time: Option<f64>,
    ) -> Result<f64, TimelineError> {
        let reference = format!("{}@word:{}", id, describe_word_selector(selector));
        let fail = |reason: String| TimelineError::WordAnchor {
            scene_id: self.scene_id.to_string(),
            narrator_id: id.to_string(),
            reference: reference.clone(),
            reason,
        };
        // Scene-internal narrator (the common case).
        if let Some(entry) = self.nodes.get(id) {
            if entry.node.tag != "narrator" {
                return Err(fail(format!(
                    "targets '{}', but word anchors only apply to 'narrator' nodes",
                    entry.node.tag
                )));
            }
            if entry.node.words.is_empty() {
                return Err(fail(
                    "has no word timings (alignment service required)".to_string(),
                ));
            }
            let local = match_word_span_scoped(&entry.node.words, selector, sub, after_time).map_err(fail)?;
            let start = self.resolve_start(id)?;
            let end = self.resolve_end(id)?;
            return Ok((start + local).clamp(start.min(end), start.max(end)));
        }
        // Overlay resolver: scene narrators are pre-populated (times in the
        // resolved caches, words in `word_tables`).
        if let Some(words) = self.word_tables.get(id) {
            if words.is_empty() {
                return Err(fail(
                    "has no word timings (alignment service required)".to_string(),
                ));
            }
            let local = match_word_span_scoped(words, selector, sub, after_time).map_err(fail)?;
            let start = self.resolve_start(id)?;
            let end = self.resolve_end(id)?;
            return Ok((start + local).clamp(start.min(end), start.max(end)));
        }
        Err(TimelineError::UnknownReference {
            scene_id: self.scene_id.to_string(),
            target_id: id.to_string(),
        })
    }

    fn resolve_nested_time_value(&mut self, tv: &TimeValue, node_start: f64) -> Result<f64, TimelineError> {
        match tv {
            TimeValue::Absolute { value, unit } => Ok(node_start + unit.to_seconds(*value, self.fps)),
            TimeValue::Relative { .. } => self.resolve_time_value(tv),
        }
    }

    fn resolve_nested_time_str(&mut self, raw: &str, node_start: f64) -> Result<f64, TimelineError> {
        let s = raw.trim();
        if s.is_empty() {
            return Err(TimelineError::ParseError {
                value: raw.to_string(),
                reason: "Empty nested time value".to_string(),
            });
        }
        // Bare numbers are node-local seconds (legacy waypoint behavior).
        if let Ok(n) = s.parse::<f64>() {
            return Ok(node_start + n);
        }
        // Presenter `until` may use the `until:` duration grammar.
        if s.starts_with("until:") {
            let dur = crate::parser::parse_duration_value(s).map_err(|reason| TimelineError::ParseError {
                value: s.to_string(),
                reason,
            })?;
            match dur {
                DurationValue::Value(tv) => return self.resolve_nested_time_value(&tv, node_start),
                DurationValue::Until { target_id, target_anchor, offset, offset_unit, min_duration } => {
                    let target_time = self.resolve_anchor(&target_id, &target_anchor)?
                        + offset_unit.to_seconds(offset, self.fps);
                    if let Some(md) = min_duration {
                        let min_secs = self.resolve_nested_time_value(&md, node_start)?;
                        return Ok(target_time.max(min_secs));
                    }
                    return Ok(target_time);
                }
            }
        }
        let tv = parse_time_value(s).map_err(|reason| TimelineError::ParseError {
            value: s.to_string(),
            reason,
        })?;
        self.resolve_nested_time_value(&tv, node_start)
    }

    /// Resolves nested timeline expressions inside `cursor` waypoint `time`,
    /// `presenter` action `at`/`until`, and `diagram`/`flow` `steps[*].at`
    /// fields into scene-relative seconds.
    ///
    /// Runs after all scene nodes have their `resolved_start`/`resolved_end`
    /// finalized so forward references resolve cleanly. Absolute values are
    /// node-local (offset by `node.resolved_start`); relative anchors
    /// (`@word:`, `@phrase:`, `after:`, `@start`/`@end`, ...) resolve via the
    /// existing scene solver and are already scene-relative.
    pub fn resolve_nested_attr_times(&mut self, node: &mut ResolvedNode) -> Result<(), TimelineError> {
        let node_start = node.resolved_start;
        if node.tag == "cursor" {
            if let Some(arr) = node.node.attrs.get("waypoints").and_then(|v| v.as_array()).cloned() {
                for (i, wp) in arr.iter().enumerate() {
                    if let Some(time_val) = wp.get("time") {
                        let scene_secs = if let Some(n) = time_val.as_f64() {
                            node_start + n
                        } else if let Some(s) = time_val.as_str() {
                            if s.trim().is_empty() {
                                continue;
                            }
                            self.resolve_nested_time_str(s, node_start)?
                        } else {
                            continue;
                        };
                        node.resolved_attr_times
                            .insert(format!("waypoints.{i}.time"), scene_secs);
                    }
                }
            }
        }
        if node.tag == "presenter" {
            if let Some(arr) = node.node.attrs.get("actions").and_then(|v| v.as_array()).cloned() {
                for (i, act) in arr.iter().enumerate() {
                    for key in ["at", "until"] {
                        if let Some(v) = act.get(key) {
                            let scene_secs = if let Some(n) = v.as_f64() {
                                node_start + n
                            } else if let Some(s) = v.as_str() {
                                if s.trim().is_empty() {
                                    continue;
                                }
                                self.resolve_nested_time_str(s, node_start)?
                            } else {
                                continue;
                            };
                            node.resolved_attr_times
                                .insert(format!("actions.{i}.{key}"), scene_secs);
                        }
                    }
                }
            }
        }
        if node.tag.eq_ignore_ascii_case("diagram") || node.tag.eq_ignore_ascii_case("flow") {
            if let Some(arr) = node.node.attrs.get("steps").and_then(|v| v.as_array()).cloned() {
                for (i, step) in arr.iter().enumerate() {
                    if let Some(at_val) = step.get("at") {
                        let scene_secs = if let Some(n) = at_val.as_f64() {
                            node_start + n
                        } else if let Some(s) = at_val.as_str() {
                            if s.trim().is_empty() {
                                continue;
                            }
                            self.resolve_nested_time_str(s, node_start)?
                        } else {
                            continue;
                        };
                        node.resolved_attr_times
                            .insert(format!("steps.{i}.at"), scene_secs);
                    }
                }
            }
        }
        for child in &mut node.children {
            self.resolve_nested_attr_times(child)?;
        }
        Ok(())
    }

    pub fn build_resolved_nodes(
        &mut self,
        nodes: &[j2v_types::Node],
        parent_id: Option<&str>,
        scene_duration: f64,
    ) -> Result<Vec<ResolvedNode>, TimelineError> {
        let mut result = Vec::new();
        for (idx, node) in nodes.iter().enumerate() {
            let id = node.id.clone().unwrap_or_else(|| {
                if let Some(pid) = parent_id {
                    format!("{}_child_{}", pid, idx)
                } else {
                    format!("node_{}", idx)
                }
            });
            let start = self.resolve_start(&id)?;
            let mut end = self.resolve_end(&id)?;

            // If a top-level visual node has no explicit end or duration, extend to scene duration
            let has_explicit = node.end.is_some() || node.duration.is_some() || node.tag == "narrator";
            if !has_explicit {
                end = end.max(scene_duration);
            }

            if scene_duration > 0.0 && node.tag == "narrator" && end > scene_duration + 0.01 {
                self.warnings.push(crate::types::TimelineWarning {
                    code: "narrator-exceeds-scene-duration".to_string(),
                    message: format!(
                        "Scene '{}': narrator '{}' ends at {:.2}s, past scene duration ({:.2}s) — speech will be cut off.",
                        self.scene_id, id, end, scene_duration
                    ),
                    scene_id: Some(self.scene_id.to_string()),
                    node_id: Some(id.clone()),
                    suggestion: Some(format!(
                        "Set scene duration to \"until:{}@end + 0.6s\" (or omit scene.duration to auto-fit the narrator).",
                        id
                    )),
                });
            }

            if scene_duration > 0.0 && start >= scene_duration - 1e-9 && node.tag != "narrator" {
                eprintln!(
                    "[j2v] warning: scene '{}' node '{}' starts at {:.3}s, at/after the scene end ({:.3}s); it will not be visible",
                    self.scene_id, id, start, scene_duration
                );
                self.warnings.push(crate::types::TimelineWarning {
                    code: "node-after-scene-end".to_string(),
                    message: format!(
                        "Node '{}' starts at {:.3}s, at/after scene '{}' end ({:.3}s); it will not be visible",
                        id, start, self.scene_id, scene_duration
                    ),
                    scene_id: Some(self.scene_id.to_string()),
                    node_id: Some(id.clone()),
                    suggestion: Some("Increase the scene duration or start the node earlier.".to_string()),
                });
            }

            let mut resolved_node = node.clone();
            self.resolve_animation_triggers(&mut resolved_node, start)?;

            let children = if !resolved_node.children.is_empty() {
                self.build_resolved_nodes(&resolved_node.children, Some(&id), end)?
            } else {
                Vec::new()
            };

            result.push(ResolvedNode {
                id: node.id.clone(),
                tag: node.tag.clone(),
                resolved_start: start,
                resolved_end: end,
                node: resolved_node,
                children,
                resolved_attr_times: HashMap::new(),
            });
        }

        // Check for overlapping narrator nodes in this scene
        let mut narrators: Vec<(&str, f64, f64)> = Vec::new();
        for rn in &result {
            if rn.tag == "narrator" {
                let nid = rn.id.as_deref().unwrap_or("narrator");
                narrators.push((nid, rn.resolved_start, rn.resolved_end));
            }
        }
        for i in 0..narrators.len() {
            for j in (i + 1)..narrators.len() {
                let a = narrators[i];
                let b = narrators[j];
                if a.1 < b.2 - 1e-4 && b.1 < a.2 - 1e-4 {
                    eprintln!(
                        "[j2v] warning: scene '{}' has overlapping narrator nodes '{}' ({:.3}s - {:.3}s) and '{}' ({:.3}s - {:.3}s); multiple narrations will play simultaneously",
                        self.scene_id, a.0, a.1, a.2, b.0, b.1, b.2
                    );
                    self.warnings.push(crate::types::TimelineWarning {
                        code: "overlapping-narrators".to_string(),
                        message: format!(
                            "Scene '{}' has overlapping narrator nodes '{}' ({:.3}s - {:.3}s) and '{}' ({:.3}s - {:.3}s); multiple narrations will play simultaneously",
                            self.scene_id, a.0, a.1, a.2, b.0, b.1, b.2
                        ),
                        scene_id: Some(self.scene_id.to_string()),
                        node_id: Some(b.0.to_string()),
                        suggestion: Some(format!(
                            "Sequence narrator nodes using 'triggerBy' or 'start: \"{}@end\"' so narrations do not overlap.",
                            a.0
                        )),
                    });
                }
            }
        }

        Ok(result)
    }

}

// Word-selector matching lives in `crate::words` (shared with the CLI
// `-t "vo@word:x"` time selector).
fn format_seconds(value: f64) -> String {
    let mut s = format!("{:.6}", value.max(0.0));
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s.push('s');
    s
}

/// Normalizes a beat target id: `"#card-1"` and `"card-1"` are equivalent.
fn normalize_beat_id(raw: &str) -> &str {
    let s = raw.trim();
    let s = s.strip_prefix('#').unwrap_or(s);
    s.trim()
}

fn find_beat_node_mut<'a>(
    nodes: &'a mut [j2v_types::Node],
    target: &str,
) -> Option<&'a mut j2v_types::Node> {
    for n in nodes.iter_mut() {
        if n.id.as_deref() == Some(target) {
            return Some(n);
        }
        if let Some(found) = find_beat_node_mut(&mut n.children, target) {
            return Some(found);
        }
    }
    None
}

fn parse_stagger_secs(stagger: Option<&String>, fps: u32) -> Result<f64, TimelineError> {
    let Some(s) = stagger else {
        return Ok(0.0);
    };
    let tv = parse_time_value(s).map_err(|reason| TimelineError::ParseError {
        value: s.clone(),
        reason,
    })?;
    match tv {
        TimeValue::Absolute { value, unit } => Ok(unit.to_seconds(value, fps).max(0.0)),
        TimeValue::Relative { .. } => Err(TimelineError::ParseError {
            value: s.clone(),
            reason: "beats stagger must be an absolute duration (e.g. \"80ms\", \"0.2s\")".to_string(),
        }),
    }
}

fn reindex_beat_nodes(
    resolver: &mut SceneResolver,
    nodes: &[j2v_types::Node],
) -> Result<(), TimelineError> {
    resolver.nodes.clear();
    resolver.resolved_starts.clear();
    resolver.resolved_ends.clear();
    resolver.computing.clear();
    resolver.index_nodes(nodes, None)
}

/// Applies scene-level `beats` choreography to `nodes` in place.
///
/// Beats act as fallback defaults via parsed `TimeValue` math (never string
/// concatenation): `beat.at` is parsed once and `stagger * idx` (or the
/// `hide` exit duration) is added numerically. Explicit node timing
/// (`start`/`triggerBy` for `show`, `end`/`duration` for `hide`) and parent
/// inheritance for `0s` beats win over beat defaults.
fn apply_scene_beats(
    resolver: &mut SceneResolver,
    nodes: &mut [j2v_types::Node],
    beats: &[j2v_types::SceneBeat],
    fps: u32,
) -> Result<(), TimelineError> {
    use std::collections::HashMap as Map;
    for beat in beats {
        let parsed_at = parse_time_value(&beat.at).map_err(|reason| {
            TimelineError::ParseError {
                value: beat.at.clone(),
                reason,
            }
        })?;
        // Resolve the beat base time against current timings (prior beats
        // already applied). Word anchors clamp inside the narrator interval
        // via `resolve_time_value`, matching node timing.
        let base_secs = resolver.resolve_time_value(&parsed_at)?;
        let stagger_secs = parse_stagger_secs(beat.stagger.as_ref(), fps)?;

        // SHOW: fallback start + entrance preset.
        for (idx, raw_target) in beat.show.iter().enumerate() {
            let target = normalize_beat_id(raw_target);
            if target.is_empty() {
                continue;
            }
            let Some(node) = find_beat_node_mut(nodes, target) else {
                // Unknown targets are reported by the validator; resolution
                // must not fail on them.
                continue;
            };
            let beat_secs = base_secs + stagger_secs * (idx as f64);
            let is_zero = beat_secs.abs() < 1e-9;
            let has_explicit_timing =
                node.start.is_some() || node.trigger_by.is_some();
            // `0s` beats never override parent inheritance: a child with no
            // explicit start keeps inheriting its parent, and a top-level
            // node already resolves to 0.0 by default.
            if !is_zero && !has_explicit_timing {
                node.start = Some(format_seconds(beat_secs));
            }
            // Frame 0 stays opaque: no entrance on a true-zero beat.
            if !is_zero && node.animation_in.is_none() {
                node.animation_in = Some(j2v_types::AnimationIn {
                    preset: beat
                        .preset
                        .clone()
                        .unwrap_or_else(|| "popIn".to_string()),
                    duration: "0.45s".to_string(),
                    delay: None,
                    easing: None,
                    distance: None,
                    speed: None,
                    typing: None,
                    caret: None,
                });
            }
        }
        reindex_beat_nodes(resolver, nodes)?;

        // HIDE: fallback end + exit preset.
        for raw_target in beat.hide.iter() {
            let target = normalize_beat_id(raw_target);
            if target.is_empty() {
                continue;
            }
            let Some(node) = find_beat_node_mut(nodes, target) else {
                continue;
            };
            let has_explicit_end = node.end.is_some() || node.duration.is_some();
            if node.animation_out.is_none() {
                node.animation_out = Some(j2v_types::AnimationOut {
                    preset: "fadeOut".to_string(),
                    duration: "0.3s".to_string(),
                    easing: None,
                    distance: None,
                });
            }
            if !has_explicit_end {
                // Clamp so `resolved_end >= resolved_start`; never silently
                // hide the node prematurely.
                let start = match resolver.resolve_start(target) {
                    Ok(s) => s,
                    Err(TimelineError::UnknownReference { .. }) => continue,
                    Err(e) => return Err(e),
                };
                let out_dur = 0.3;
                let end = (base_secs + out_dur).max(start);
                node.end = Some(format_seconds(end));
            }
        }
        reindex_beat_nodes(resolver, nodes)?;

        // DIM: append a soft opacity dip starting at the beat.
        for raw_target in beat.dim.iter() {
            let target = normalize_beat_id(raw_target);
            if target.is_empty() {
                continue;
            }
            let start = match resolver.resolve_start(target) {
                Ok(s) => s,
                Err(TimelineError::UnknownReference { .. }) => continue,
                Err(e) => return Err(e),
            };
            let Some(node) = find_beat_node_mut(nodes, target) else {
                continue;
            };
            let local = (base_secs - start).max(0.0);
            let mut properties: Map<String, j2v_types::KeyframeProperty> = Map::new();
            properties.insert(
                "opacity".to_string(),
                j2v_types::KeyframeProperty {
                    from: None,
                    to: serde_json::json!(0.4),
                },
            );
            node.animations.push(j2v_types::PropertyAnimation {
                trigger_by: None,
                trigger: format_seconds(local),
                duration: "0.35s".to_string(),
                easing: None,
                color_space: None,
                hue: None,
                properties,
            });
        }
        reindex_beat_nodes(resolver, nodes)?;
    }
    Ok(())
}

/// Parses a transition duration string to seconds. Relative references are
/// meaningless for cuts; only absolute values apply.
fn transition_duration_secs(duration: &str, fps: u32) -> f64 {
    match parse_time_value(duration) {
        Ok(TimeValue::Absolute { value, unit }) => unit.to_seconds(value, fps).max(0.0),
        Ok(TimeValue::Relative { offset, offset_unit, .. }) => {
            offset_unit.to_seconds(offset, fps).max(0.0)
        }
        Err(_) => 0.5,
    }
}

/// Deterministic fallback seed from a scene id (FNV-1a 64).
fn seed_for_scene(id: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Collects narrator word tables from resolved nodes (including nested
/// children) for overlay word-anchor resolution.
fn collect_word_tables_recursive(
    nodes: &[ResolvedNode],
    out: &mut HashMap<String, Vec<j2v_types::WordTiming>>,
) {
    for n in nodes {
        if n.node.tag == "narrator" && !n.node.words.is_empty() {
            let id = n.id.clone().or_else(|| n.node.id.clone());
            if let Some(id) = id {
                out.entry(id).or_insert_with(|| n.node.words.clone());
            }
        }
        if !n.children.is_empty() {
            collect_word_tables_recursive(&n.children, out);
        }
    }
}

fn index_resolved_nodes_recursive(
    nodes: &[ResolvedNode],
    scene_start: f64,
    starts: &mut HashMap<String, f64>,
    ends: &mut HashMap<String, f64>,
) {
    for n in nodes {
        if let Some(id) = &n.id {
            starts.insert(id.clone(), scene_start + n.resolved_start);
            ends.insert(id.clone(), scene_start + n.resolved_end);
        }
        if !n.children.is_empty() {
            index_resolved_nodes_recursive(&n.children, scene_start, starts, ends);
        }
    }
}

pub fn resolve_project(project: &j2v_types::Project) -> Result<ResolvedProject, TimelineError> {
    let fps = project.meta.fps;
    let style_context = StyleContext::new(
        project.meta.width as f32,
        project.meta.height as f32,
        project.meta
            .root_font_size
            .unwrap_or(DEFAULT_ROOT_FONT_SIZE),
    )
    .with_root_color(
        project
            .meta
            .root_color
            .unwrap_or(j2v_types::values::Color::WHITE),
    );
    let mut resolved_scenes = Vec::new();
    let mut current_global_time = 0.0;
    let mut all_warnings = Vec::new();

    // Compile stylesheets once per project (load-time only).
    let mut keyframes = project.keyframes.clone();
    let compiled_sheets = if project.styles.is_empty() {
        None
    } else {
        let compile_ctx = j2v_css::CompileContext::from_meta(&project.meta);
        let sheet = j2v_css::compile_stylesheets_with_context(&project.styles, &compile_ctx);
        for (name, kf) in &sheet.keyframes {
            keyframes.insert(name.clone(), kf.clone());
        }
        Some(sheet)
    };
    let empty_registered = std::collections::BTreeMap::new();
    let registered_props = compiled_sheets
        .as_ref()
        .map(|s| &s.registered_properties)
        .unwrap_or(&empty_registered);
    let builtin_sheet = j2v_css::get_builtin_animation_sheet();
    for (name, kf) in &builtin_sheet.keyframes {
        keyframes.entry(name.clone()).or_insert_with(|| kf.clone());
    }
    // Keyframes bypass the per-node computed-style pass, so resolve relative
    // units (`em`/`rem`/`vw`/`vh`) once against the project context. `em`
    // uses the project root font size because keyframes are shared by nodes.
    let empty_vars = std::collections::BTreeMap::new();
    let root_vars = compiled_sheets
        .as_ref()
        .map(|s| &s.root_custom_properties)
        .unwrap_or(&empty_vars);
    for rule in keyframes.values_mut() {
        for stop in &mut rule.stops {
            style_context.resolve_keyframe_style_with_vars(&mut stop.style, root_vars);
        }
    }

    // Brand theme (preset or inline; `$ref` is resolved to inline by the
    // loaders before typed parsing, so the resolver stays file-IO free).
    let theme_opt = project
        .theme
        .as_ref()
        .and_then(|s| s.resolved_inline());
    for (scene_idx, scene) in project.scenes.iter().enumerate() {
        // Phase 1 load-time CSS: apply cascade, then resolve
        // relative units. Never runs per-frame.
        let mut scene_nodes = scene.nodes.clone();
        if let Some(compiled) = &compiled_sheets {
            j2v_css::apply_sheets_to_nodes(&mut scene_nodes, compiled);
        }
        j2v_css::apply_sheets_to_nodes(&mut scene_nodes, builtin_sheet);
        compute_node_styles_with_theme_and_props(&mut scene_nodes, &style_context, theme_opt.as_ref(), registered_props);

        let mut resolver = SceneResolver::new(&scene.id, fps);
        resolver.index_nodes(&scene_nodes, None)?;
        if !scene.beats.is_empty() {
            apply_scene_beats(&mut resolver, &mut scene_nodes, &scene.beats, fps)?;
        }

        // Compute end for all nodes to find natural scene duration
        let node_ids: Vec<String> = resolver.nodes.keys().cloned().collect();
        let mut natural_duration: f64 = 0.0;
        for id in &node_ids {
            let end = resolver.resolve_end(id)?;
            natural_duration = natural_duration.max(end);
        }

        let scene_duration = if let Some(dur_str) = &scene.duration {
            match parse_duration_value(dur_str).map_err(|e| TimelineError::ParseError {
                value: dur_str.clone(),
                reason: e,
            })? {
                DurationValue::Value(tv) => match tv {
                    TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                    _ => natural_duration.max(1.0),
                },
                DurationValue::Until {
                    target_id,
                    target_anchor,
                    offset,
                    offset_unit,
                    min_duration,
                } => {
                    let target_time = resolver.resolve_anchor(&target_id, &target_anchor)?
                        + offset_unit.to_seconds(offset, fps);
                    let min_dur = if let Some(md) = min_duration {
                        resolver.resolve_time_value(&md)?
                    } else {
                        0.0
                    };
                    target_time.max(min_dur).max(0.0)
                }
            }
        } else {
            natural_duration.max(1.0)
        };

        // Entrance transition overlaps the previous scene's tail: scene B
        // starts `overlap` seconds before scene A ends. The overlap is
        // clamped to half of the shorter adjacent scene so a long cut can
        // never swallow a whole scene or rewind into earlier scenes.
        let mut transition: Option<ResolvedTransition> = None;
        if scene_idx > 0 {
            if let Some(spec) = scene.transition.as_ref() {
                let raw = transition_duration_secs(&spec.duration, fps);
                let prev_dur = resolved_scenes
                    .last()
                    .map(|s: &ResolvedScene| s.duration)
                    .unwrap_or(f64::INFINITY);
                let overlap = raw
                    .min(0.5 * prev_dur)
                    .min(0.5 * scene_duration)
                    .max(0.0);
                if overlap > 0.0 && !matches!(spec.preset, j2v_types::TransitionKind::Cut) {
                    transition = Some(ResolvedTransition::from_spec(
                        spec,
                        overlap,
                        seed_for_scene(&scene.id),
                    ));
                    current_global_time = (current_global_time - overlap).max(0.0);
                }
            }
        } else if let Some(spec) = scene.transition.as_ref() {
            // First scene: entrance from the project background. No timeline
            // shift; the query engine blends bg -> scene over this window.
            let raw = transition_duration_secs(&spec.duration, fps);
            let clamped = raw.min(0.5 * scene_duration).max(0.0);
            if clamped > 0.0 && !matches!(spec.preset, j2v_types::TransitionKind::Cut) {
                transition = Some(ResolvedTransition::from_spec(
                    spec,
                    clamped,
                    seed_for_scene(&scene.id),
                ));
            }
        }

        let start_time = current_global_time;
        let mut resolved_nodes = resolver.build_resolved_nodes(&scene_nodes, None, scene_duration)?;
        for rn in &mut resolved_nodes {
            resolver.resolve_nested_attr_times(rn)?;
        }
        all_warnings.extend(resolver.warnings);

        resolved_scenes.push(ResolvedScene {
            id: scene.id.clone(),
            start_time,
            duration: scene_duration,
            background: scene.background.clone(),
            transition,
            nodes: resolved_nodes,
        });

        current_global_time += scene_duration;
    }

    // Project outro shares the last scene's tail.
    let outro = project.outro.as_ref().and_then(|spec| {
        if matches!(spec.preset, j2v_types::TransitionKind::Cut) {
            return None;
        }
        let last_dur = resolved_scenes.last().map(|s| s.duration).unwrap_or(0.0);
        let raw = transition_duration_secs(&spec.duration, fps);
        let clamped = raw.min(0.5 * last_dur).max(0.0);
        if clamped > 0.0 && !resolved_scenes.is_empty() {
            Some(ResolvedTransition::from_spec(spec, clamped, seed_for_scene("outro")))
        } else {
            None
        }
    });

    // Phase 1 load-time CSS for overlay nodes
    let mut overlay_nodes = project.overlays.clone();
    if let Some(compiled) = &compiled_sheets {
        j2v_css::apply_sheets_to_nodes(&mut overlay_nodes, compiled);
    }
    j2v_css::apply_sheets_to_nodes(&mut overlay_nodes, builtin_sheet);
    compute_node_styles_with_theme_and_props(&mut overlay_nodes, &style_context, theme_opt.as_ref(), registered_props);

    let resolved_overlays = if !overlay_nodes.is_empty() {
        let mut overlay_resolver = SceneResolver::new("__project_overlays__", fps);
        // Pre-populate resolved scene start/end times and node times (including nested children)
        // so overlays can reference any scene anchor or scene node anchor.
        for s in &resolved_scenes {
            overlay_resolver.resolved_starts.insert(s.id.clone(), s.start_time);
            overlay_resolver.resolved_ends.insert(s.id.clone(), s.start_time + s.duration);
            index_resolved_nodes_recursive(
                &s.nodes,
                s.start_time,
                &mut overlay_resolver.resolved_starts,
                &mut overlay_resolver.resolved_ends,
            );
            collect_word_tables_recursive(&s.nodes, &mut overlay_resolver.word_tables);
        }
        overlay_resolver.index_nodes(&overlay_nodes, None)?;

        // Prevent ID collision: if an overlay node's ID matches a pre-populated scene or node ID,
        // remove it from resolved_starts/ends so the overlay computes its own lifecycle.
        for overlay_id in overlay_resolver.nodes.keys() {
            overlay_resolver.resolved_starts.remove(overlay_id);
            overlay_resolver.resolved_ends.remove(overlay_id);
            overlay_resolver.word_tables.remove(overlay_id);
        }

        let mut res_overlays = overlay_resolver.build_resolved_nodes(&overlay_nodes, None, current_global_time)?;
        for rn in &mut res_overlays {
            overlay_resolver.resolve_nested_attr_times(rn)?;
        }
        all_warnings.extend(overlay_resolver.warnings);
        res_overlays
    } else {
        Vec::new()
    };

    // Check for overlapping narrator nodes across adjacent scenes
    let mut global_narrators: Vec<(&str, &str, f64, f64)> = Vec::new();
    for scene in &resolved_scenes {
        for node in &scene.nodes {
            if node.tag == "narrator" {
                let nid = node.id.as_deref().unwrap_or("narrator");
                global_narrators.push((
                    &scene.id,
                    nid,
                    scene.start_time + node.resolved_start,
                    scene.start_time + node.resolved_end,
                ));
            }
        }
    }
    for i in 0..global_narrators.len() {
        for j in (i + 1)..global_narrators.len() {
            let a = global_narrators[i];
            let b = global_narrators[j];
            if a.0 != b.0 && a.2 < b.3 - 1e-4 && b.2 < a.3 - 1e-4 {
                eprintln!(
                    "[j2v] warning: overlapping narrator nodes across scenes: '{}' in scene '{}' ({:.3}s - {:.3}s) overlaps with '{}' in scene '{}' ({:.3}s - {:.3}s); multiple narrations will play simultaneously",
                    a.1, a.0, a.2, a.3, b.1, b.0, b.2, b.3
                );
                all_warnings.push(crate::types::TimelineWarning {
                    code: "overlapping-narrators-cross-scene".to_string(),
                    message: format!(
                        "Overlapping narrator nodes across scenes: '{}' in scene '{}' ({:.3}s - {:.3}s) overlaps with '{}' in scene '{}' ({:.3}s - {:.3}s); multiple narrations will play simultaneously",
                        a.1, a.0, a.2, a.3, b.1, b.0, b.2, b.3
                    ),
                    scene_id: Some(b.0.to_string()),
                    node_id: Some(b.1.to_string()),
                    suggestion: Some(format!(
                        "Adjust scene durations or start offsets so narrator '{}' in scene '{}' finishes before narrator '{}' in scene '{}' begins.",
                        a.1, a.0, b.1, b.0
                    )),
                });
            }
        }
    }

    Ok(ResolvedProject {
        total_duration: current_global_time,
        fps,
        width: project.meta.width,
        height: project.meta.height,
        background: project.meta.background.clone(),
        outro,
        scenes: resolved_scenes,
        overlays: resolved_overlays,
        warnings: all_warnings,
        keyframes,
    })
}

#[cfg(test)]
mod nested_attr_tests {
    use super::*;
    use j2v_types::{Node, Project, ProjectMeta, Scene, WordTiming};

    fn word(text: &str, start: f64, end: f64) -> WordTiming {
        WordTiming { text: text.to_string(), start, end, score: 0.9, estimated: false }
    }

    fn narrator_with_words(id: &str, words: Vec<WordTiming>, total: f64) -> Node {
        Node {
            tag: "narrator".to_string(),
            id: Some(id.to_string()),
            start: Some("0s".to_string()),
            content: Some(words.iter().map(|w| w.text.clone()).collect::<Vec<_>>().join(" ")),
            attrs: [("_tts_duration".to_string(), serde_json::json!(total))].into_iter().collect(),
            words,
            ..Default::default()
        }
    }

    fn project_with_nodes(nodes: Vec<Node>) -> Project {
        Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("5s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn test_cursor_waypoint_word_anchor_resolves() {
        let vo = narrator_with_words(
            "vo",
            vec![word("deploy", 0.2, 0.6), word("service", 0.6, 1.0)],
            1.0,
        );
        let cursor = Node {
            tag: "cursor".to_string(),
            id: Some("cur".to_string()),
            start: Some("0s".to_string()),
            duration: Some("3s".to_string()),
            attrs: [(
                "waypoints".to_string(),
                serde_json::json!([
                    {"time": "vo@word:deploy", "x": 10, "y": 20},
                    {"time": "1.5s", "x": 30, "y": 40},
                ]),
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let project = project_with_nodes(vec![vo, cursor]);
        let resolved = resolve_project(&project).expect("resolve");
        let cur = resolved.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("cur"))
            .expect("cursor node");
        // vo starts at 0.0; deploy starts at narrator-local 0.2.
        assert!((cur.resolved_attr_times["waypoints.0.time"] - 0.2).abs() < 1e-6);
        // Absolute waypoint is node-local: cursor starts at 0.0 + 1.5s.
        assert!((cur.resolved_attr_times["waypoints.1.time"] - 1.5).abs() < 1e-6);
    }

    #[test]
    fn test_presenter_actions_word_anchors_resolve() {
        let vo = narrator_with_words(
            "vo",
            vec![word("start", 0.1, 0.4), word("middle", 0.4, 0.8), word("end", 0.8, 1.2)],
            1.2,
        );
        // Presenter placed before the narrator to prove forward refs work.
        let presenter = Node {
            tag: "presenter".to_string(),
            id: Some("p".to_string()),
            start: Some("0s".to_string()),
            duration: Some("4s".to_string()),
            attrs: [(
                "actions".to_string(),
                serde_json::json!([
                    {"at": "vo@word:start", "until": "vo@word:end~end", "do": "circle", "target": "#card"},
                ]),
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let project = project_with_nodes(vec![presenter, vo]);
        let resolved = resolve_project(&project).expect("resolve");
        let p = resolved.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("p"))
            .expect("presenter node");
        assert!((p.resolved_attr_times["actions.0.at"] - 0.1).abs() < 1e-6);
        assert!((p.resolved_attr_times["actions.0.until"] - 1.2).abs() < 1e-6);
    }

    #[test]
    fn test_diagram_steps_word_anchors_resolve() {
        let vo = narrator_with_words(
            "vo",
            vec![word("client", 0.2, 0.5), word("gateway", 0.9, 1.4)],
            2.0,
        );
        let diagram = Node {
            tag: "diagram".to_string(),
            id: Some("arch".to_string()),
            start: Some("0.5s".to_string()),
            duration: Some("4s".to_string()),
            attrs: [(
                "steps".to_string(),
                serde_json::json!([
                    {"at": "vo@word:client", "reveal": ["client"]},
                    {"at": "1.0s", "reveal": ["client->api", "api"]},
                ]),
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let project = project_with_nodes(vec![diagram, vo]);
        let resolved = resolve_project(&project).expect("resolve");
        let arch = resolved.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("arch"))
            .expect("diagram node");
        assert!((arch.resolved_attr_times["steps.0.at"] - 0.2).abs() < 1e-6);
        assert!((arch.resolved_attr_times["steps.1.at"] - 1.5).abs() < 1e-6);
    }
}

#[cfg(test)]
mod beats_tests {
    use super::*;
    use j2v_types::{Node, Project, ProjectMeta, Scene, SceneBeat, WordTiming};

    fn word(text: &str, start: f64, end: f64) -> WordTiming {
        WordTiming { text: text.to_string(), start, end, score: 0.9, estimated: false }
    }

    fn narrator_with_words(id: &str, words: Vec<WordTiming>, total: f64) -> Node {
        Node {
            tag: "narrator".to_string(),
            id: Some(id.to_string()),
            start: Some("0s".to_string()),
            content: Some(words.iter().map(|w| w.text.clone()).collect::<Vec<_>>().join(" ")),
            attrs: [("_tts_duration".to_string(), serde_json::json!(total))].into_iter().collect(),
            words,
            ..Default::default()
        }
    }

    fn div_node(id: &str) -> Node {
        Node {
            tag: "div".to_string(),
            id: Some(id.to_string()),
            ..Default::default()
        }
    }

    fn project_with_beats(nodes: Vec<Node>, beats: Vec<SceneBeat>, duration: Option<&str>) -> Project {
        Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: duration.map(|s| s.to_string()),
                background: None,
                transition: None,
                beats,
                nodes,
            }],
            ..Default::default()
        }
    }

    fn resolved_node<'a>(project: &'a ResolvedProject, id: &str) -> &'a ResolvedNode {
        // Search top-level then recursively (beats may target nested children).
        fn find<'b>(nodes: &'b [ResolvedNode], id: &str) -> Option<&'b ResolvedNode> {
            for n in nodes {
                if n.id.as_deref() == Some(id) {
                    return Some(n);
                }
                if let Some(hit) = find(&n.children, id) {
                    return Some(hit);
                }
            }
            None
        }
        find(&project.scenes[0].nodes, id).unwrap_or_else(|| panic!("node {} missing", id))
    }

    #[test]
    fn test_beats_stagger_zero_produces_offsets() {
        let beats = vec![
            SceneBeat {
                at: "0s".to_string(),
                show: vec!["#hero".to_string(), "#side".to_string()],
                dim: vec![],
                hide: vec![],
                preset: None,
                stagger: Some("80ms".to_string()),
            },
        ];
        let project = project_with_beats(
            vec![div_node("hero"), div_node("side")],
            beats,
            Some("5s"),
        );
        let resolved = resolve_project(&project).expect("beats resolve");
        let hero = resolved_node(&resolved, "hero");
        let side = resolved_node(&resolved, "side");
        assert!((hero.resolved_start - 0.0).abs() < 1e-6, "hero {:?}", hero.resolved_start);
        assert!((side.resolved_start - 0.08).abs() < 1e-6, "side {:?}", side.resolved_start);
        // Stagger uses parsed TimeValue math, so no string-concat parse errors.
    }

    #[test]
    fn test_beats_stagger_with_word_offset_ref() {
        let vo = narrator_with_words(
            "vo",
            vec![word("pipeline", 0.5, 0.9), word("latency", 1.2, 1.6)],
            2.0,
        );
        let beats = vec![SceneBeat {
            at: "vo@word:pipeline + 0.2s".to_string(),
            show: vec!["#diagram".to_string(), "#card-1".to_string()],
            dim: vec![],
            hide: vec![],
            preset: Some("fadeInUp".to_string()),
            stagger: Some("80ms".to_string()),
        }];
        let project = project_with_beats(
            vec![vo, div_node("diagram"), div_node("card-1")],
            beats,
            Some("6s"),
        );
        let resolved = resolve_project(&project).expect("word stagger resolve");
        // vo@word:pipeline starts at narrator-local 0.5; +0.2 offset = 0.7.
        let d = resolved_node(&resolved, "diagram");
        let c = resolved_node(&resolved, "card-1");
        assert!((d.resolved_start - 0.7).abs() < 1e-6, "diagram {:?}", d.resolved_start);
        assert!((c.resolved_start - 0.78).abs() < 1e-6, "card {:?}", c.resolved_start);
        assert_eq!(d.node.animation_in.as_ref().map(|a| a.preset.as_str()), Some("fadeInUp"));
    }

    #[test]
    fn test_beats_preserve_explicit_timing_and_animation_in() {
        let beats = vec![SceneBeat {
            at: "1s".to_string(),
            show: vec!["#a".to_string(), "#b".to_string()],
            dim: vec![],
            hide: vec![],
            preset: Some("fadeInUp".to_string()),
            stagger: Some("80ms".to_string()),
        }];
        let mut a = div_node("a");
        a.start = Some("2s".to_string());
        a.duration = Some("1s".to_string());
        a.animation_in = Some(j2v_types::AnimationIn {
            preset: "slideInLeft".to_string(),
            duration: "0.6s".to_string(),
            delay: None,
            easing: None,
            distance: None,
            speed: None,
            typing: None,
            caret: None,
        });
        let mut b = div_node("b");
        b.end = Some("4s".to_string());
        let project = project_with_beats(vec![a, b], beats, Some("6s"));
        let resolved = resolve_project(&project).expect("preserve resolve");
        let ra = resolved_node(&resolved, "a");
        let rb = resolved_node(&resolved, "b");
        // Explicit start/duration/end win over beat defaults.
        assert!((ra.resolved_start - 2.0).abs() < 1e-6);
        assert!((ra.resolved_end - 3.0).abs() < 1e-6);
        assert_eq!(ra.node.animation_in.as_ref().unwrap().preset, "slideInLeft");
        // `b` keeps explicit end; beat start still applies (no explicit start).
        assert!((rb.resolved_end - 4.0).abs() < 1e-6);
    }

    #[test]
    fn test_beats_zero_at_injects_no_animation_in() {
        let beats = vec![SceneBeat {
            at: "0s".to_string(),
            show: vec!["#hero".to_string()],
            dim: vec![],
            hide: vec![],
            preset: None,
            stagger: None,
        }];
        let project = project_with_beats(vec![div_node("hero")], beats, Some("3s"));
        let resolved = resolve_project(&project).expect("zero resolve");
        let hero = resolved_node(&resolved, "hero");
        assert!((hero.resolved_start - 0.0).abs() < 1e-6);
        assert!(hero.node.animation_in.is_none(), "Frame 0 must stay opaque: {:?}", hero.node.animation_in);
    }

    #[test]
    fn test_beats_nested_child_zero_keeps_parent_inheritance() {
        // Child nested under a parent: a `0s` beat must not override parent
        // `resolve_start(pid)` inheritance with `"0s"`.
        let child = div_node("child");
        let mut parent = div_node("parent");
        parent.start = Some("1s".to_string());
        parent.duration = Some("4s".to_string());
        parent.children = vec![child];
        let beats = vec![SceneBeat {
            at: "0s".to_string(),
            show: vec!["#child".to_string()],
            dim: vec![],
            hide: vec![],
            preset: None,
            stagger: None,
        }];
        let project = project_with_beats(vec![parent], beats, Some("6s"));
        let resolved = resolve_project(&project).expect("nested resolve");
        let child_r = resolved_node(&resolved, "child");
        assert!((child_r.resolved_start - 1.0).abs() < 1e-6, "child should inherit parent 1s, got {}", child_r.resolved_start);
        assert!(child_r.node.animation_in.is_none());
    }

    #[test]
    fn test_beats_terminal_pinned_until_scene_end() {
        // Stateful nodes without explicit duration/end stay pinned to the
        // scene end even when beat-managed via show/dim.
        let mut term = Node {
            tag: "terminal".to_string(),
            id: Some("term".to_string()),
            ..Default::default()
        };
        term.attrs.insert("commands".to_string(), serde_json::json!([{"cmd": "echo hi", "output": "hi"}]));
        let beats = vec![
            SceneBeat {
                at: "1s".to_string(),
                show: vec!["#term".to_string()],
                dim: vec![],
                hide: vec![],
                preset: None,
                stagger: None,
            },
            SceneBeat {
                at: "2s".to_string(),
                show: vec![],
                dim: vec!["#term".to_string()],
                hide: vec![],
                preset: None,
                stagger: None,
            },
        ];
        let project = project_with_beats(vec![term], beats, Some("5s"));
        let resolved = resolve_project(&project).expect("terminal resolve");
        let t = resolved_node(&resolved, "term");
        assert!((t.resolved_start - 1.0).abs() < 1e-6);
        assert!((t.resolved_end - 5.0).abs() < 1e-6, "terminal must pin to scene end, got {}", t.resolved_end);
        // Dim appends a soft opacity dip without snapping `from`.
        let dim_anim = t.node.animations.iter().find(|a| {
            a.properties.get("opacity").map(|k| k.to == serde_json::json!(0.4)).unwrap_or(false)
        }).expect("dim animation present");
        assert_eq!(dim_anim.duration, "0.35s");
        assert!(dim_anim.properties.get("opacity").unwrap().from.is_none());
    }

    #[test]
    fn test_beats_hide_sets_exit_end_clamped() {
        let beats = vec![SceneBeat {
            at: "2s".to_string(),
            show: vec![],
            dim: vec![],
            hide: vec!["#card".to_string()],
            preset: None,
            stagger: None,
        }];
        let project = project_with_beats(vec![div_node("card")], beats, Some("6s"));
        let resolved = resolve_project(&project).expect("hide resolve");
        let card = resolved_node(&resolved, "card");
        // hide end = (beat + 0.3s).max(start) = 2.3.
        assert!((card.resolved_end - 2.3).abs() < 1e-6, "card end {:?}", card.resolved_end);
        assert_eq!(card.node.animation_out.as_ref().map(|a| a.preset.as_str()), Some("fadeOut"));
    }
}
