pub mod narrator;
pub mod parser;
pub mod query;
pub mod resolver;
pub mod scan;
pub mod types;
pub mod words;

pub use narrator::estimate_narrator_duration;
pub use parser::{parse_duration_value, parse_time_value};
pub use query::{ActiveNodeState, ActiveSceneState, FrameState, collect_active_nodes};
pub use resolver::{resolve_project, SceneResolver, TimelineError};
pub use scan::project_uses_word_refs;
pub use words::{describe_word_selector, match_word_span, match_word_span_scoped};
pub use types::{
    DurationValue, ResolvedNode, ResolvedProject, ResolvedScene, ResolvedTransition, TimeAnchor,
    TimeUnit, TimeValue, TimelineWarning, WordSelector, WordSubAnchor,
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
                root_font_size: None,
                root_color: None,
                tts: None,
                ..Default::default()
            },
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
            scenes: vec![Scene {
                id: "scene_1".to_string(),
                duration: None, // Auto-computed!
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![
                    Node {
                        tag: "narrator".to_string(),
                        id: Some("speech_1".to_string()),
                        start: Some("0s".to_string()),
                        duration: None, // Estimated from text: 5 words / 2.5 = 2.0s
                        content: Some("One two three four five".to_string()),
                        ..Default::default()
                    },
                    Node {
                        tag: "div".to_string(),
                        id: Some("card_1".to_string()),
                        start: Some("speech_1@start + 0.2s".to_string()),
                        duration: Some("until:speech_1@end".to_string()),
                        ..Default::default()
                    },
                    Node {
                        tag: "h1".to_string(),
                        id: Some("next_title".to_string()),
                        start: Some("speech_1@end + 0.5s".to_string()),
                        duration: Some("2s".to_string()),
                        content: Some("Next Section".to_string()),
                        ..Default::default()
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
    fn test_scene_duration_until_narrator_end_with_offset() {
        let json = r##"{
            "version": "1.0",
            "meta": {"title": "t", "width": 1080, "height": 1920, "fps": 30},
            "scenes": [
                {
                    "id": "s1",
                    "duration": "until:vo@end + 0.4s",
                    "nodes": [
                        {"id": "vo", "tag": "narrator", "attrs": {"text": "One two three four five"}}
                    ]
                }
            ]
        }"##;
        let project = j2v_types::parse_project_json(json).expect("parse");
        let resolved = resolve_project(&project).expect("resolve");
        // 5 words at 2.5 words/s = 2.0s speech, + 0.4s handle.
        assert_eq!(resolved.scenes[0].duration, 2.4);
        assert_eq!(resolved.total_duration, 2.4);
    }

    #[test]
    fn test_cycle_detection() {
        let project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
            scenes: vec![Scene {
                id: "cycle_scene".to_string(),
                duration: None,
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![
                    Node {
                        tag: "div".to_string(),
                        id: Some("node_a".to_string()),
                        start: Some("node_b@end".to_string()),
                        duration: Some("1s".to_string()),
                        ..Default::default()
                    },
                    Node {
                        tag: "div".to_string(),
                        id: Some("node_b".to_string()),
                        start: Some("node_a@end".to_string()),
                        duration: Some("1s".to_string()),
                        ..Default::default()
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

    fn scene_with_transition(
        id: &str,
        duration: &str,
        transition: Option<j2v_types::SceneTransition>,
    ) -> Scene {
        Scene {
            id: id.to_string(),
            duration: Some(duration.to_string()),
            background: None,
            transition,
            beats: vec![],
            nodes: vec![],
        }
    }

    fn base_project(scenes: Vec<Scene>, outro: Option<j2v_types::SceneTransition>) -> Project {
        Project {
            version: "1.0".to_string(),
            meta: ProjectMeta { fps: 30, ..Default::default() },
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes,
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        }
    }

    fn cut(preset: &str, duration: &str) -> j2v_types::SceneTransition {
        serde_json::from_value(serde_json::json!({"preset": preset, "duration": duration})).unwrap()
    }

    #[test]
    fn test_single_transition_overlap_layout() {
        let project = base_project(
            vec![
                scene_with_transition("a", "4s", None),
                scene_with_transition("b", "4s", Some(cut("fade", "1s"))),
            ],
            None,
        );
        let r = resolve_project(&project).unwrap();
        assert_eq!(r.scenes[0].start_time, 0.0);
        assert_eq!(r.scenes[1].start_time, 3.0);
        assert_eq!(r.total_duration, 7.0);
        assert!(r.scenes[0].transition.is_none());
        let t = r.scenes[1].transition.as_ref().unwrap();
        assert_eq!(t.duration, 1.0);
    }

    #[test]
    fn test_overlap_clamped_to_half_scene() {
        let project = base_project(
            vec![
                scene_with_transition("a", "4s", None),
                scene_with_transition("b", "1s", Some(cut("blinds", "5s"))),
            ],
            None,
        );
        let r = resolve_project(&project).unwrap();
        // Clamped to half of the shorter scene (1s -> 0.5s).
        assert_eq!(r.scenes[1].transition.as_ref().unwrap().duration, 0.5);
        assert_eq!(r.scenes[1].start_time, 3.5);
        assert_eq!(r.total_duration, 4.5);
    }

    #[test]
    fn test_cut_preset_produces_no_overlap() {
        let project = base_project(
            vec![
                scene_with_transition("a", "2s", None),
                scene_with_transition("b", "2s", Some(cut("cut", "1s"))),
            ],
            None,
        );
        let r = resolve_project(&project).unwrap();
        assert!(r.scenes[1].transition.is_none());
        assert_eq!(r.scenes[1].start_time, 2.0);
        assert_eq!(r.total_duration, 4.0);
    }

    #[test]
    fn test_overlap_query_progress() {
        let project = base_project(
            vec![
                scene_with_transition("a", "4s", None),
                scene_with_transition("b", "4s", Some(cut("wipeLeft", "1s"))),
            ],
            None,
        );
        let r = resolve_project(&project).unwrap();
        // Cut window [3.0, 4.0).
        assert!(r.get_frame_state(2.0).overlap.is_none());
        let mid = r.get_frame_state(3.5);
        assert_eq!(mid.active_scenes.len(), 2);
        {
            let ov = mid.overlap.as_ref().expect("overlap live at 3.5s");
            assert_eq!((ov.out_index, ov.in_index), (0, 1));
            assert!((ov.progress - 0.5).abs() < 1e-6);
            assert_eq!(ov.spec.preset, j2v_types::TransitionKind::WipeLeft);
        }
        assert!(r.get_frame_state(4.5).overlap.is_none());
    }

    #[test]
    fn test_entrance_and_outro_edges() {
        let project = base_project(
            vec![
                scene_with_transition("a", "4s", Some(cut("fade", "1s"))),
                scene_with_transition("b", "4s", None),
            ],
            Some(cut("fadeToBlack", "1s")),
        );
        let r = resolve_project(&project).unwrap();
        // First scene entrance shares its head; no timeline shift.
        assert_eq!(r.scenes[0].start_time, 0.0);
        assert!(r.scenes[0].transition.is_some());
        let st = r.get_frame_state(0.5);
        {
            let e = st.entrance.as_ref().expect("entrance live");
            assert_eq!(e.scene_index, 0);
            assert!((e.progress - 0.5).abs() < 1e-6);
        }
        assert!(r.get_frame_state(2.0).entrance.is_none());
        // Outro shares the last scene's tail [7.0, 8.0); total unchanged.
        assert_eq!(r.total_duration, 8.0);
        assert!(r.outro.is_some());
        let so = r.get_frame_state(7.5);
        {
            let o = so.outro.as_ref().expect("outro live");
            assert!((o.progress - 0.5).abs() < 1e-6);
        }
        assert!(r.get_frame_state(6.0).outro.is_none());
    }

    #[test]
    fn test_resolve_project_computes_relative_units() {
        use j2v_types::values::{LengthPercentage, LengthPercentageAuto};

        let project = j2v_types::parse_project_json(
            r#"{
                "meta": { "width": 1000, "height": 500, "fps": 30, "rootFontSize": "20px" },
                "scenes": [{
                    "id": "s",
                    "duration": "1s",
                    "nodes": [{
                        "tag": "div",
                        "id": "root",
                        "style": {
                            "fontSize": "2rem",
                            "padding": "1em",
                            "width": "50vw",
                            "height": "50vh"
                        },
                        "children": [{
                            "tag": "p",
                            "id": "child",
                            "style": {
                                "fontSize": "1.5em",
                                "paddingTop": "0.5em",
                                "marginLeft": "10vmax"
                            }
                        }]
                    }]
                }]
            }"#,
        )
        .expect("project should parse");

        let resolved = resolve_project(&project).expect("project should resolve");
        let root = &resolved.scenes[0].nodes[0];
        let root_style = root.node.style.as_ref().unwrap();
        assert_eq!(
            root_style.font_size,
            Some(LengthPercentage::Points(40.0)),
            "fontSize: 2rem should use meta.rootFontSize"
        );
        assert_eq!(
            root_style.padding.as_ref().unwrap().top,
            LengthPercentage::Points(40.0),
            "padding: 1em should use the node's computed font size"
        );
        assert_eq!(root_style.width, Some(LengthPercentageAuto::Points(500.0)));
        assert_eq!(root_style.height, Some(LengthPercentageAuto::Points(250.0)));

        let child = &root.children[0];
        let child_style = child.node.style.as_ref().unwrap();
        assert_eq!(
            child_style.font_size,
            Some(LengthPercentage::Points(60.0)),
            "child fontSize: 1.5em should use the parent's computed 40px"
        );
        assert_eq!(
            child_style.padding_top,
            Some(LengthPercentage::Points(30.0)),
            "child paddingTop: 0.5em should use its own computed 60px"
        );
        assert_eq!(
            child_style.margin_left,
            Some(LengthPercentageAuto::Points(100.0)),
            "10vmax should use the larger viewport dimension"
        );
    }

    #[test]
    fn test_resolve_project_inherits_text_and_root_color() {
        use j2v_types::style::{FontWeight, TextAlign};
        use j2v_types::values::Color;

        let project = j2v_types::parse_project_json(
            r##"{
                "meta": {
                    "width": 800,
                    "height": 600,
                    "fps": 30,
                    "rootColor": "#ff8800"
                },
                "scenes": [{
                    "id": "s",
                    "duration": "1s",
                    "nodes": [
                        {
                            "tag": "div",
                            "id": "plain"
                        },
                        {
                            "tag": "div",
                            "id": "wrapper",
                            "style": {
                                "fontSize": "40px",
                                "color": "#00ff00",
                                "textAlign": "center"
                            },
                            "children": [
                                { "tag": "p", "id": "body", "content": "Body" },
                                { "tag": "h1", "id": "heading", "content": "Heading" }
                            ]
                        }
                    ]
                }]
            }"##,
        )
        .expect("project should parse");

        let resolved = resolve_project(&project).expect("project should resolve");
        let nodes = &resolved.scenes[0].nodes;

        let plain = nodes[0].node.style.as_ref().unwrap();
        assert_eq!(plain.color, Some(Color::from_hex("#ff8800").unwrap()));

        let wrapper = nodes[1].node.style.as_ref().unwrap();
        assert_eq!(wrapper.color, Some(Color::from_hex("#00ff00").unwrap()));
        assert_eq!(wrapper.text_align, Some(TextAlign::Center));

        let body = nodes[1].children[0].node.style.as_ref().unwrap();
        assert_eq!(body.font_size.as_ref().map(|v| v.to_px()), Some(40.0));
        assert_eq!(body.color, Some(Color::from_hex("#00ff00").unwrap()));
        assert_eq!(body.text_align, Some(TextAlign::Center));

        let heading = nodes[1].children[1].node.style.as_ref().unwrap();
        assert_eq!(heading.font_size.as_ref().map(|v| v.to_px()), Some(80.0));
        assert_eq!(heading.font_weight, Some(FontWeight::Numeric(700)));
        assert_eq!(heading.color, Some(Color::from_hex("#00ff00").unwrap()));
        assert_eq!(heading.text_align, Some(TextAlign::Center));
    }

    #[test]
    fn test_animation_triggers_resolve_to_node_local_seconds() {
        use j2v_types::{PropertyAnimation, TriggerBy};

        let anim = |trigger_by: Option<TriggerBy>, trigger: &str, duration: &str| PropertyAnimation {
            trigger_by,
            trigger: trigger.to_string(),
            duration: duration.to_string(),
            easing: Some("linear".to_string()),
            color_space: None,
            hue: None,
            properties: Default::default(),
        };

        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
            scenes: vec![Scene {
                id: "anim_scene".to_string(),
                duration: Some("3s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![
                    Node {
                        tag: "narrator".to_string(),
                        id: Some("speech".to_string()),
                        content: Some("One two three four five".to_string()),
                        ..Default::default()
                    },
                    Node {
                        tag: "div".to_string(),
                        id: Some("card".to_string()),
                        start: Some("0.5s".to_string()),
                        duration: Some("2s".to_string()),
                        animations: vec![
                            anim(Some(TriggerBy::Single("speech@50%".to_string())), "", "1s"),
                            anim(None, "", "0.5s"),
                            anim(None, "speech@end + 0.5s", "0.5s"),
                        ],
                        ..Default::default()
                    },
                ],
            }],
        };

        let resolved = resolve_project(&project).expect("project should resolve");
        let card = resolved.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("card"))
            .unwrap();
        assert_eq!(card.resolved_start, 0.5);
        assert_eq!(card.node.animations[0].trigger, "0.5s");
        // Empty trigger auto-sequences after the previous animation's end.
        assert_eq!(card.node.animations[1].trigger, "1.5s");
        // References are absolute scene time, then rebased to node start.
        assert_eq!(card.node.animations[2].trigger, "2s");
    }

    #[test]
    fn test_overlay_nodes_resolution_and_scene_anchors() {
        let json = r##"{
            "version": "1.0",
            "meta": {
                "title": "Overlay Test",
                "width": 1920,
                "height": 1080,
                "fps": 30
            },
            "overlays": [
                {
                    "tag": "img",
                    "id": "global_watermark",
                    "attrs": { "src": "watermark.png" }
                },
                {
                    "tag": "div",
                    "id": "scene2_badge",
                    "start": "scene_two@start + 0.5s",
                    "duration": "until:scene_two@end",
                    "attrs": { "text": "Interview" }
                }
            ],
            "scenes": [
                {
                    "id": "scene_one",
                    "duration": "5s",
                    "nodes": []
                },
                {
                    "id": "scene_two",
                    "duration": "5s",
                    "nodes": []
                }
            ]
        }"##;

        let project = j2v_types::parse_project_json(json).expect("parse project");
        let resolved = resolve_project(&project).expect("resolve project");

        assert_eq!(resolved.total_duration, 10.0);
        assert_eq!(resolved.overlays.len(), 2);

        // 1. Untimed watermark extends across the entire project (0s to 10s)
        let watermark = &resolved.overlays[0];
        assert_eq!(watermark.id.as_deref(), Some("global_watermark"));
        assert_eq!(watermark.resolved_start, 0.0);
        assert_eq!(watermark.resolved_end, 10.0);

        // 2. scene2_badge references scene_two anchors: starts at 5.0 + 0.5 = 5.5s, ends at 10.0s
        let badge = &resolved.overlays[1];
        assert_eq!(badge.id.as_deref(), Some("scene2_badge"));
        assert_eq!(badge.resolved_start, 5.5);
        assert_eq!(badge.resolved_end, 10.0);

        // 3. Query frame state: at t=2.0s, only watermark is active. At t=6.0s, both are active.
        let state_t2 = resolved.get_frame_state(2.0);
        assert_eq!(state_t2.active_overlays.len(), 1);
        assert_eq!(state_t2.active_overlays[0].node.id.as_deref(), Some("global_watermark"));
        assert_eq!(state_t2.active_overlays[0].local_time, 2.0);

        let state_t6 = resolved.get_frame_state(6.0);
        assert_eq!(state_t6.active_overlays.len(), 2);
        let badge_state = state_t6.active_overlays.iter().find(|o| o.node.id.as_deref() == Some("scene2_badge")).unwrap();
        assert!((badge_state.local_time - 0.5).abs() < 1e-6);
    }

    fn word_narrator() -> Node {
        use j2v_types::WordTiming;
        let raw = [
            ("the", 0.0, 0.3),
            ("cat", 0.3, 0.7),
            ("sat", 0.7, 1.1),
            ("on", 1.1, 1.5),
            ("the", 1.5, 1.9),
            ("mat.", 1.9, 2.6),
        ];
        Node {
            tag: "narrator".to_string(),
            id: Some("vo".to_string()),
            content: Some("the cat sat on the mat.".to_string()),
            attrs: [("_tts_duration".to_string(), serde_json::json!(2.6))]
                .into_iter()
                .collect(),
            words: raw
                .into_iter()
                .map(|(t, s, e)| WordTiming {
                    text: t.to_string(),
                    start: s,
                    end: e,
                    score: 0.9,
                    estimated: false,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn word_probe(id: &str, start: &str) -> Node {
        Node {
            tag: "div".to_string(),
            id: Some(id.to_string()),
            start: Some(start.to_string()),
            duration: Some("0.5s".to_string()),
            ..Default::default()
        }
    }

    fn word_project(starts: &[(&str, &str)]) -> Project {
        let mut nodes = vec![word_narrator()];
        for (id, start) in starts {
            nodes.push(word_probe(id, start));
        }
        Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: None,
                background: None,
                transition: None,
                beats: vec![],
                nodes,
            }],
            ..Default::default()
        }
    }

    fn resolved_start_of(project: &Project, id: &str) -> f64 {
        let r = resolve_project(project).expect("project should resolve");
        r.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some(id))
            .unwrap()
            .resolved_start
    }

    #[test]
    fn test_word_anchors_resolve_and_disambiguate() {
        let p = word_project(&[
            ("c_cat", "vo@word:cat"),
            ("c_the_first", "vo@word:the"),
            ("c_the2", "vo@word:the#2"),
            ("c_last_end", "vo@word:the#last~end"),
            ("c_idx", "vo@word:6"),
            ("c_phrase", "vo@word:\"the mat\""),
            ("c_phrase_tag", "vo@phrase:\"the mat\""),
            ("c_phrase_unquoted", "vo@phrase:the mat"),
            ("c_offset", "vo@word:cat +0.1s"),
            ("c_clamp", "vo@word:mat~end +5s"),
            ("c_mid", "vo@word:cat~50%"),
            ("c_after", "vo@after:c_cat@word:the"),
        ]);
        assert_eq!(resolved_start_of(&p, "c_cat"), 0.3);
        // Duplicate word defaults to first occurrence (#1)
        assert_eq!(resolved_start_of(&p, "c_the_first"), 0.0);
        assert_eq!(resolved_start_of(&p, "c_the2"), 1.5);
        assert_eq!(resolved_start_of(&p, "c_last_end"), 1.9);
        assert_eq!(resolved_start_of(&p, "c_idx"), 1.9);
        assert_eq!(resolved_start_of(&p, "c_phrase"), 1.5);
        assert_eq!(resolved_start_of(&p, "c_phrase_tag"), 1.5);
        assert_eq!(resolved_start_of(&p, "c_phrase_unquoted"), 1.5);
        assert_eq!(resolved_start_of(&p, "c_offset"), 0.4);
        // Offset past the narrator end saturates at the narrator end (2.6s).
        assert_eq!(resolved_start_of(&p, "c_clamp"), 2.6);
        assert_eq!(resolved_start_of(&p, "c_mid"), 0.5);
        // Scoped anchor after c_cat (ends at 0.3 + 0.5 = 0.8) finds second "the" at 1.5
        assert_eq!(resolved_start_of(&p, "c_after"), 1.5);
    }

    #[test]
    fn test_word_anchor_errors_are_actionable() {
        // Unknown word.
        let err = resolve_project(&word_project(&[("x", "vo@word:zebra")])).unwrap_err();
        match err {
            TimelineError::WordAnchor { reason, .. } => {
                assert!(reason.contains("not found"), "{reason}");
            }
            other => panic!("expected WordAnchor, got {:?}", other),
        }
        // Index out of range.
        let err = resolve_project(&word_project(&[("x", "vo@word:99")])).unwrap_err();
        assert!(matches!(err, TimelineError::WordAnchor { .. }));
        // Non-narrator target.
        let mut nodes = vec![
            word_narrator(),
            word_probe("card", "0s"),
            word_probe("x", "card@word:cat"),
        ];
        nodes[1].duration = Some("3s".to_string());
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: None,
                background: None,
                transition: None,
                beats: vec![],
                nodes,
            }],
            ..Default::default()
        };
        let err = resolve_project(&project).unwrap_err();
        match err {
            TimelineError::WordAnchor { reason, .. } => {
                assert!(reason.contains("div") && reason.contains("narrator"), "{reason}");
            }
            other => panic!("expected WordAnchor, got {:?}", other),
        }
    }

    #[test]
    fn test_word_anchor_animation_triggers_resolve_locally() {
        use j2v_types::PropertyAnimation;
        let mut card = word_probe("card", "0.5s");
        card.animations = vec![PropertyAnimation {
            trigger_by: None,
            trigger: "vo@word:cat".to_string(),
            duration: "1s".to_string(),
            easing: None,
            color_space: None,
            hue: None,
            properties: Default::default(),
        }];
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("4s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![word_narrator(), card],
            }],
            ..Default::default()
        };
        let r = resolve_project(&project).expect("project should resolve");
        let card = r.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("card"))
            .unwrap();
        // vo@word:cat is absolute 0.3s; card starts at 0.5s → clamps to 0.
        assert_eq!(card.node.animations[0].trigger, "0s");
    }

    #[test]
    fn test_animation_event_anchors_resolve() {
        use j2v_types::{AnimationIn, AnimationOut};
        let anim_in = AnimationIn {
            preset: "popIn".to_string(),
            duration: "0.6s".to_string(),
            delay: Some("0.2s".to_string()),
            easing: None,
            distance: None,
            speed: None,
            typing: None,
            caret: None,
        };
        let anim_out = AnimationOut {
            preset: "fadeOut".to_string(),
            duration: "0.5s".to_string(),
            easing: None,
            distance: None,
        };
        let node = |tag: &str, id: &str, start: &str, with_anim: bool| Node {
            tag: tag.to_string(),
            id: Some(id.to_string()),
            start: Some(start.to_string()),
            duration: Some("4s".to_string()),
            animation_in: if with_anim { Some(anim_in.clone()) } else { None },
            animation_out: if with_anim { Some(anim_out.clone()) } else { None },
            ..Default::default()
        };
        let audio = |id: &str, start: &str| Node {
            tag: "audio".to_string(),
            id: Some(id.to_string()),
            start: Some(start.to_string()),
            duration: Some("0.2s".to_string()),
            ..Default::default()
        };
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("10s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![
                    node("div", "card", "1s", true),
                    node("div", "bare", "0s", false),
                    audio("sfx-in", "card@in:end"),
                    audio("sfx-in-offset", "card@in:end + 0.1s"),
                    audio("sfx-out", "card@out:start"),
                    audio("sfx-bare-in", "bare@in:end"),
                    audio("sfx-bare-out", "bare@out:start"),
                ],
            }],
            ..Default::default()
        };
        let r = resolve_project(&project).expect("project should resolve");
        let at = |id: &str| {
            r.scenes[0]
                .nodes
                .iter()
                .find(|n| n.id.as_deref() == Some(id))
                .unwrap()
                .resolved_start
        };
        // card: start 1, in:end = 1 + 0.2 + 0.6 = 1.8; out:start = 5 - 0.5 = 4.5.
        assert_eq!(at("sfx-in"), 1.8);
        assert_eq!(at("sfx-in-offset"), 1.9);
        assert_eq!(at("sfx-out"), 4.5);
        // Missing animations fall back with no error: start / end.
        assert_eq!(at("sfx-bare-in"), 0.0);
        assert_eq!(at("sfx-bare-out"), 4.0);
    }

    #[test]
    fn test_animation_event_anchors_in_until() {
        use j2v_types::AnimationIn;
        let card = Node {
            tag: "div".to_string(),
            id: Some("card".to_string()),
            start: Some("1s".to_string()),
            duration: Some("4s".to_string()),
            animation_in: Some(AnimationIn {
                preset: "popIn".to_string(),
                duration: "0.6s".to_string(),
                delay: None,
                easing: None,
                distance: None,
                speed: None,
                typing: None,
                caret: None,
            }),
            ..Default::default()
        };
        let hold = Node {
            tag: "div".to_string(),
            id: Some("hold".to_string()),
            start: Some("0s".to_string()),
            duration: Some("until:card@in:end | 0.4s".to_string()),
            ..Default::default()
        };
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "s".to_string(),
                duration: Some("10s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![card, hold],
            }],
            ..Default::default()
        };
        let r = resolve_project(&project).expect("project should resolve");
        let hold = r.scenes[0]
            .nodes
            .iter()
            .find(|n| n.id.as_deref() == Some("hold"))
            .unwrap();
        // until card@in:end (1.6) from 0 → duration 1.6.
        assert_eq!(hold.resolved_end - hold.resolved_start, 1.6);
    }

    #[test]
    fn test_warns_when_narrator_exceeds_scene_duration() {
        let mut vo_attrs = std::collections::HashMap::new();
        vo_attrs.insert(
            "text".to_string(),
            serde_json::json!("One two three four five six seven eight nine ten eleven twelve"),
        );
        vo_attrs.insert("speechDuration".to_string(), serde_json::json!(6.0));
        let vo = Node {
            tag: "narrator".to_string(),
            id: Some("vo1".to_string()),
            start: Some("0.2s".to_string()),
            attrs: vo_attrs,
            ..Default::default()
        };
        let project = Project {
            version: "1.0".to_string(),
            meta: ProjectMeta::default(),
            scenes: vec![Scene {
                id: "short-scene".to_string(),
                duration: Some("4s".to_string()),
                background: None,
                transition: None,
                beats: vec![],
                nodes: vec![vo],
            }],
            ..Default::default()
        };
        let r = resolve_project(&project).expect("project should resolve");
        assert!(
            r.warnings
                .iter()
                .any(|w| w.code == "narrator-exceeds-scene-duration"),
            "expected narrator-exceeds-scene-duration warning, got: {:?}",
            r.warnings
        );
    }
}
