pub mod narrator;
pub mod parser;
pub mod query;
pub mod resolver;
pub mod types;

pub use narrator::estimate_narrator_duration;
pub use parser::{parse_duration_value, parse_time_value};
pub use query::{ActiveNodeState, ActiveSceneState, FrameState};
pub use resolver::{resolve_project, SceneResolver, TimelineError};
pub use types::{
    DurationValue, ResolvedNode, ResolvedProject, ResolvedScene, TimeAnchor, TimeUnit, TimeValue,
};

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::{Node, Project, ProjectMeta, Scene};

    #[test]
    fn test_relative_narration_sync() {
        // Scene with a narrator cue and a card that appears when narrator starts + 0.2s,
        // and a second subtitle that starts when narrator finishes!
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta {
                title: "Sync Test".to_string(),
                width: 1920,
                height: 1080,
                fps: 30,
                background: "#000".to_string(),
            },
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            scenes: vec![Scene {
                id: "scene_1".to_string(),
                duration: None, // Auto-computed!
                background: None,
                transition: None,
                nodes: vec![
                    Node {
                        tag: "narrator".to_string(),
                        id: Some("speech_1".to_string()),
                        start: Some("0s".to_string()),
                        duration: None, // Estimated from text: 5 words / 2.5 = 2.0s
                        end: None,
                        trigger_by: None,
                        content: Some("One two three four five".to_string()),
                        attrs: Default::default(),
                        style: None,
                        animation_in: None,
                        animation_out: None,
                        animations: vec![],
                        children: vec![],
                    },
                    Node {
                        tag: "div".to_string(),
                        id: Some("card_1".to_string()),
                        start: Some("speech_1@start + 0.2s".to_string()),
                        duration: Some("until:speech_1@end".to_string()),
                        end: None,
                        trigger_by: None,
                        content: None,
                        attrs: Default::default(),
                        style: None,
                        animation_in: None,
                        animation_out: None,
                        animations: vec![],
                        children: vec![],
                    },
                    Node {
                        tag: "h1".to_string(),
                        id: Some("next_title".to_string()),
                        start: Some("speech_1@end + 0.5s".to_string()),
                        duration: Some("2s".to_string()),
                        end: None,
                        trigger_by: None,
                        content: Some("Next Section".to_string()),
                        attrs: Default::default(),
                        style: None,
                        animation_in: None,
                        animation_out: None,
                        animations: vec![],
                        children: vec![],
                    },
                ],
            }],
        };

        let resolved = resolve_project(&project).expect("Failed to resolve project timeline");
        assert_eq!(resolved.scenes.len(), 1);
        let sc = &resolved.scenes[0];

        // speech_1: start 0.0s, end 2.0s
        let speech = sc.nodes.iter().find(|n| n.id.as_deref() == Some("speech_1")).unwrap();
        assert_eq!(speech.resolved_start, 0.0);
        assert_eq!(speech.resolved_end, 2.0);

        // card_1: start 0.2s, end 2.0s (until speech_1@end)
        let card = sc.nodes.iter().find(|n| n.id.as_deref() == Some("card_1")).unwrap();
        assert_eq!(card.resolved_start, 0.2);
        assert_eq!(card.resolved_end, 2.0);

        // next_title: start 2.5s, end 4.5s
        let next_title = sc.nodes.iter().find(|n| n.id.as_deref() == Some("next_title")).unwrap();
        assert_eq!(next_title.resolved_start, 2.5);
        assert_eq!(next_title.resolved_end, 4.5);

        // Scene total duration should be 4.5s
        assert_eq!(sc.duration, 4.5);
    }

    #[test]
    fn test_cycle_detection() {
        let project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            scenes: vec![Scene {
                id: "cycle_scene".to_string(),
                duration: None,
                background: None,
                transition: None,
                nodes: vec![
                    Node {
                        tag: "div".to_string(),
                        id: Some("node_a".to_string()),
                        start: Some("node_b@end".to_string()),
                        duration: Some("1s".to_string()),
                        end: None,
                        trigger_by: None,
                        content: None,
                        attrs: Default::default(),
                        style: None,
                        animation_in: None,
                        animation_out: None,
                        animations: vec![],
                        children: vec![],
                    },
                    Node {
                        tag: "div".to_string(),
                        id: Some("node_b".to_string()),
                        start: Some("node_a@end".to_string()),
                        duration: Some("1s".to_string()),
                        end: None,
                        trigger_by: None,
                        content: None,
                        attrs: Default::default(),
                        style: None,
                        animation_in: None,
                        animation_out: None,
                        animations: vec![],
                        children: vec![],
                    },
                ],
            }],
        };

        let err = resolve_project(&project).unwrap_err();
        match err {
            TimelineError::CycleDetected { scene_id, node_id } => {
                assert_eq!(scene_id, "cycle_scene");
                assert!(node_id == "node_a" || node_id == "node_b");
            }
            _ => panic!("Expected cycle detection error, got {:?}", err),
        }
    }
}
