use crate::types::{ResolvedNode, ResolvedProject, ResolvedScene};

pub struct FrameState<'a> {
    pub global_time: f64,
    pub frame_index: u64,
    pub active_scenes: Vec<ActiveSceneState<'a>>,
}

pub struct ActiveSceneState<'a> {
    pub scene: &'a ResolvedScene,
    pub local_time: f64,
    pub transition_alpha: f32,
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

                let mut transition_alpha = 1.0f32;
                if let Some(ref trans_in) = scene.transition_in {
                    let in_dur = crate::parser::parse_time_value(&trans_in.duration)
                        .ok()
                        .map(|tv| match tv {
                            crate::types::TimeValue::Absolute { value, unit } => unit.to_seconds(value, self.fps),
                            _ => 0.5,
                        })
                        .unwrap_or(0.5);

                    if in_dur > 0.0 && local_time < in_dur {
                        transition_alpha = (local_time / in_dur).clamp(0.0, 1.0) as f32;
                    }
                }

                if let Some(ref trans_out) = scene.transition_out {
                    let out_dur = crate::parser::parse_time_value(&trans_out.duration)
                        .ok()
                        .map(|tv| match tv {
                            crate::types::TimeValue::Absolute { value, unit } => unit.to_seconds(value, self.fps),
                            _ => 0.5,
                        })
                        .unwrap_or(0.5);

                    let time_left = scene.duration - local_time;
                    if out_dur > 0.0 && time_left < out_dur {
                        let out_alpha = (time_left / out_dur).clamp(0.0, 1.0) as f32;
                        transition_alpha = transition_alpha.min(out_alpha);
                    }
                }

                active_scenes.push(ActiveSceneState {
                    scene,
                    local_time,
                    transition_alpha,
                    active_nodes,
                });

            }
        }

        FrameState {
            global_time,
            frame_index,
            active_scenes,
        }
    }
}

fn collect_active_nodes<'a>(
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
