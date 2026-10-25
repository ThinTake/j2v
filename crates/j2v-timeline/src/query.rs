use crate::types::{ResolvedNode, ResolvedProject, ResolvedScene, ResolvedTransition};

pub struct FrameState<'a> {
    pub global_time: f64,
    pub frame_index: u64,
    pub active_scenes: Vec<ActiveSceneState<'a>>,
    pub active_overlays: Vec<ActiveNodeState<'a>>,
    /// Cut between two scenes live at this timestamp, if any. The governing
    /// spec always comes from the incoming scene's `transition`.
    pub overlap: Option<OverlapState<'a>>,
    /// First-scene entrance (background -> scene) live at this timestamp.
    pub entrance: Option<EdgeState<'a>>,
    /// Project outro (scene -> background) live at this timestamp.
    pub outro: Option<EdgeState<'a>>,
}

pub struct OverlapState<'a> {
    pub out_index: usize,
    pub in_index: usize,
    pub spec: &'a ResolvedTransition,
    /// Raw 0..1 cut progress.
    pub progress: f32,
}

pub struct EdgeState<'a> {
    pub scene_index: usize,
    pub spec: &'a ResolvedTransition,
    pub progress: f32,
}

pub struct ActiveSceneState<'a> {
    pub scene: &'a ResolvedScene,
    pub local_time: f64,
    pub active_nodes: Vec<ActiveNodeState<'a>>,
}

pub struct ActiveNodeState<'a> {
    pub node: &'a ResolvedNode,
    pub local_time: f64,     // Seconds since this node became active
    pub progress: f32,       // 0.0 to 1.0 of node lifespan
    pub enter_progress: f32, // 0.0 to 1.0 of animationIn
    pub exit_progress: f32,  // 0.0 to 1.0 of animationOut
}

impl ResolvedProject {
    pub fn get_frame_state(&self, global_time: f64) -> FrameState<'_> {
        let frame_index = (global_time * self.fps as f64).round() as u64;
        let mut active_scenes = Vec::new();

        for scene in &self.scenes {
            let scene_start = scene.start_time;
            let scene_end = scene.start_time + scene.duration;

            if global_time >= scene_start && global_time < scene_end {
                let local_time = global_time - scene_start;
                let active_nodes = collect_active_nodes(&scene.nodes, local_time, self.fps);

                active_scenes.push(ActiveSceneState {
                    scene,
                    local_time,
                    active_nodes,
                });
            }
        }

        // Detect cuts: incoming scene B with a transition whose overlap
        // window [B.start, B.start + dur) is live. The outgoing scene A is
        // the nearest earlier scene still active at this timestamp.
        let mut overlap = None;
        for (i, scene) in self.scenes.iter().enumerate() {
            if i == 0 {
                continue;
            }
            if let Some(ref spec) = scene.transition {
                let cut_start = scene.start_time;
                let cut_end = cut_start + spec.duration;
                if global_time >= cut_start && global_time < cut_end && spec.duration > 0.0 {
                    let out_index = (0..i).rev().find(|&j| {
                        let s = &self.scenes[j];
                        global_time >= s.start_time && global_time < s.start_time + s.duration
                    });
                    if let Some(out_index) = out_index {
                        overlap = Some(OverlapState {
                            out_index,
                            in_index: i,
                            spec,
                            progress: ((global_time - cut_start) / spec.duration).clamp(0.0, 1.0)
                                as f32,
                        });
                        break;
                    }
                }
            }
        }

        // First-scene entrance from background.
        let mut entrance = None;
        if let Some(first) = self.scenes.first() {
            if let Some(ref spec) = first.transition {
                if global_time >= first.start_time
                    && global_time < first.start_time + spec.duration
                    && spec.duration > 0.0
                {
                    entrance = Some(EdgeState {
                        scene_index: 0,
                        spec,
                        progress: ((global_time - first.start_time) / spec.duration)
                            .clamp(0.0, 1.0) as f32,
                    });
                }
            }
        }

        // Project outro into the background.
        let mut outro = None;
        if let Some(ref spec) = self.outro {
            if let Some(last) = self.scenes.last() {
                let out_start = last.start_time + last.duration - spec.duration;
                let out_end = last.start_time + last.duration;
                if global_time >= out_start && global_time < out_end && spec.duration > 0.0 {
                    outro = Some(EdgeState {
                        scene_index: self.scenes.len() - 1,
                        spec,
                        progress: ((global_time - out_start) / spec.duration).clamp(0.0, 1.0)
                            as f32,
                    });
                }
            }
        }

        let active_overlays = collect_active_nodes(&self.overlays, global_time, self.fps);

        FrameState {
            global_time,
            frame_index,
            active_scenes,
            active_overlays,
            overlap,
            entrance,
            outro,
        }
    }
}

pub fn collect_active_nodes<'a>(
    nodes: &'a [ResolvedNode],
    scene_time: f64,
    fps: u32,
) -> Vec<ActiveNodeState<'a>> {
    let mut result = Vec::new();

    for node in nodes {
        if scene_time >= node.resolved_start && scene_time < node.resolved_end {
            let local_time = scene_time - node.resolved_start;
            let lifespan = (node.resolved_end - node.resolved_start).max(0.001);
            let progress = (local_time / lifespan).clamp(0.0, 1.0) as f32;

            // Calculate enter progress
            let enter_dur = node
                .node
                .animation_in
                .as_ref()
                .map(|a| crate::parser::parse_time_value(&a.duration))
                .and_then(|r| r.ok())
                .map(|tv| match tv {
                    crate::types::TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                    _ => 0.6,
                })
                .unwrap_or(0.0);

            let enter_delay = node
                .node
                .animation_in
                .as_ref()
                .and_then(|a| a.delay.as_deref())
                .map(crate::parser::parse_time_value)
                .and_then(|r| r.ok())
                .map(|tv| match tv {
                    crate::types::TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                    _ => 0.0,
                })
                .unwrap_or(0.0);

            let enter_progress = if enter_dur > 0.0 {
                if local_time < enter_delay {
                    0.0
                } else {
                    ((local_time - enter_delay) / enter_dur).clamp(0.0, 1.0) as f32
                }
            } else {
                1.0
            };

            // Calculate exit progress
            let exit_dur = node
                .node
                .animation_out
                .as_ref()
                .map(|a| crate::parser::parse_time_value(&a.duration))
                .and_then(|r| r.ok())
                .map(|tv| match tv {
                    crate::types::TimeValue::Absolute { value, unit } => unit.to_seconds(value, fps),
                    _ => 0.6,
                })
                .unwrap_or(0.0);

            let time_until_end = node.resolved_end - scene_time;
            let exit_progress = if exit_dur > 0.0 {
                (1.0 - (time_until_end / exit_dur)).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };

            result.push(ActiveNodeState {
                node,
                local_time,
                progress,
                enter_progress,
                exit_progress,
            });

            // Add active children recursively
            if !node.children.is_empty() {
                let mut child_active = collect_active_nodes(&node.children, scene_time, fps);
                result.append(&mut child_active);
            }
        }
    }

    result
}
