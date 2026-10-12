use std::collections::{HashMap, HashSet};
use thiserror::Error;

use crate::narrator::estimate_narrator_duration;
use crate::parser::{parse_duration_value, parse_time_value};
use crate::types::{
    DurationValue, ResolvedNode, ResolvedProject, ResolvedScene, TimeAnchor, TimeValue,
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
            let pace = entry
                .node
                .attrs
                .get("pace")
                .or_else(|| entry.node.attrs.get("speed"))
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0);
            let text = entry.node.content.as_deref().unwrap_or("");
            let dur = estimate_narrator_duration(text, pace);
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
                Ok(ref_time + offset_unit.to_seconds(*offset, self.fps))
            }
        }
    }

    fn resolve_anchor(&mut self, id: &str, anchor: &TimeAnchor) -> Result<f64, TimelineError> {
        match anchor {
            TimeAnchor::Start => self.resolve_start(id),
            TimeAnchor::End => self.resolve_end(id),
            TimeAnchor::Percent(pct) => {
                let s = self.resolve_start(id)?;
                let e = self.resolve_end(id)?;
                Ok(s + (e - s) * pct)
            }
        }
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

            let children = if !node.children.is_empty() {
                self.build_resolved_nodes(&node.children, Some(&id), end)?
            } else {
                Vec::new()
            };

            result.push(ResolvedNode {
                id: node.id.clone(),
                tag: node.tag.clone(),
                resolved_start: start,
                resolved_end: end,
                node: node.clone(),
                children,
            });
        }
        Ok(result)
    }

}

pub fn resolve_project(project: &j2v_types::Project) -> Result<ResolvedProject, TimelineError> {
    let fps = project.meta.fps;
    let mut resolved_scenes = Vec::new();
    let mut current_global_time = 0.0;

    for (scene_idx, scene) in project.scenes.iter().enumerate() {
        let mut resolver = SceneResolver::new(&scene.id, fps);
        resolver.index_nodes(&scene.nodes, None)?;

        // Compute end for all nodes to find natural scene duration
        let node_ids: Vec<String> = resolver.nodes.keys().cloned().collect();
        let mut natural_duration: f64 = 0.0;
        for id in &node_ids {
            let end = resolver.resolve_end(id)?;
            natural_duration = natural_duration.max(end);
        }

        let scene_duration = if let Some(dur_str) = &scene.duration {
            let tv = parse_time_value(dur_str).map_err(|e| TimelineError::ParseError {
                value: dur_str.clone(),
                reason: e,
            })?;
            match tv {
                TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                _ => natural_duration.max(1.0),
            }
        } else {
            natural_duration.max(1.0)
        };

        // If scene has transition in, overlap with previous scene
        let transition_in = scene.transition.as_ref().and_then(|t| t.r#in.clone());
        let transition_out = scene.transition.as_ref().and_then(|t| t.out.clone());

        if let Some(trans_in) = &transition_in {
            if scene_idx > 0 {
                if let Ok(tv) = parse_time_value(&trans_in.duration) {
                    let overlap = match tv {
                        TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                        _ => 0.0,
                    };
                    current_global_time = (current_global_time - overlap).max(0.0);
                }
            }
        }

        let start_time = current_global_time;
        let resolved_nodes = resolver.build_resolved_nodes(&scene.nodes, None, scene_duration)?;

        resolved_scenes.push(ResolvedScene {

            id: scene.id.clone(),
            start_time,
            duration: scene_duration,
            background: scene.background.clone(),
            transition_in,
            transition_out,
            nodes: resolved_nodes,
        });

        current_global_time += scene_duration;
    }

    Ok(ResolvedProject {
        total_duration: current_global_time,
        fps,
        width: project.meta.width,
        height: project.meta.height,
        scenes: resolved_scenes,
    })
}
