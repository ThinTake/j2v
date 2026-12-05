use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use j2v_live_core::{EngineCommand, PreviewQuality};
use rune::machine::Seq;
use rune::tooling::{AppSpec, initial_state};
use rune::{Env, Key, KeyEvent, Mods, Runtime, text::TextSystem};

use crate::app::{LaunchConfig, PreviewApp, on_key, poll};
use crate::machine::{
    LoadEffect, LoadEvent, LoadState, ScrubEffect, ScrubEvent, ScrubState, step_load, step_scrub,
};
use crate::scenes::{SCENES, fixture_app};
use crate::view::view;

fn runtime(scene: &str, dark: bool, size: (f32, f32)) -> Runtime<PreviewApp> {
    let mut state = PreviewApp::from_launch(LaunchConfig::default());
    let (_, apply) = SCENES
        .iter()
        .find(|(name, _)| *name == scene)
        .expect("scene exists");
    apply(&mut state);

    let env = Env {
        system_dark: dark,
        scale: 2.0,
    };
    let text = TextSystem::new(rune_theme_opencode::FONTS, rune_theme_opencode::FAMILIES);
    let mut rt = Runtime::with_text(state, view, size, env, text);
    rt.set_srgb_blend(true);
    rt.poll = Some(poll);
    rt.on_key = Some(on_key);
    rt.settle_all();
    rt.frame(0.0);
    rt
}

fn tap(rt: &mut Runtime<PreviewApp>, key: &str) {
    let (x, y) = rt
        .find(key)
        .unwrap_or_else(|| panic!("no element keyed {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    for _ in 0..20 {
        rt.frame(1.0 / 30.0);
    }
    rt.settle_all();
    rt.frame(0.0);
}

#[test]
fn machine_load_attempt_fencing_rejects_stale_completions() {
    let mut seq = Seq::default();
    let mut state = LoadState::Idle;

    let eff1 = step_load(
        &mut seq,
        &mut state,
        LoadEvent::Start {
            label: "a.json".into(),
        },
    );
    let LoadEffect::DispatchLoad { attempt: a1 } = eff1.into_iter().next().unwrap();

    let eff2 = step_load(
        &mut seq,
        &mut state,
        LoadEvent::Start {
            label: "b.json".into(),
        },
    );
    let LoadEffect::DispatchLoad { attempt: a2 } = eff2.into_iter().next().unwrap();
    assert_ne!(a1, a2);

    // Stale completion for a1 must be ignored.
    step_load(
        &mut seq,
        &mut state,
        LoadEvent::Failed {
            attempt: a1,
            message: "stale".into(),
        },
    );
    assert!(matches!(state, LoadState::Loading { attempt, .. } if attempt == a2));
}

#[test]
fn machine_scrub_pauses_and_resumes_playback() {
    let mut state = ScrubState::Idle;
    let effs: Vec<_> = step_scrub(
        &mut state,
        ScrubEvent::Update {
            time: 2.0,
            done: false,
            currently_playing: true,
        },
    )
    .into_iter()
    .collect();
    assert_eq!(
        effs,
        vec![ScrubEffect::PauseForScrub, ScrubEffect::SeekSeconds(2.0)]
    );

    let done_effs: Vec<_> = step_scrub(
        &mut state,
        ScrubEvent::Update {
            time: 3.5,
            done: true,
            currently_playing: false,
        },
    )
    .into_iter()
    .collect();
    assert_eq!(
        done_effs,
        vec![ScrubEffect::SeekSeconds(3.5), ScrubEffect::ResumeAfterScrub]
    );
    assert_eq!(state, ScrubState::Idle);
}

#[test]
fn every_control_in_every_scene_has_a_name() {
    let interactive_roles = [
        "button",
        "switch",
        "slider",
        "radio",
        "tab",
        "text-input",
        "combo-box",
        "menu-item",
    ];

    fn check_node(node: &serde_json::Value, scene: &str, interactive_roles: &[&str]) {
        if let Some(obj) = node.as_object() {
            let role = obj.get("role").and_then(|v| v.as_str()).unwrap_or("");
            let name = obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let actions = obj
                .get("actions")
                .and_then(|v| v.as_array())
                .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>())
                .unwrap_or_default();
            let is_interactive = interactive_roles.contains(&role)
                || actions.iter().any(|a| *a == "click" || *a == "focus");
            if is_interactive {
                assert!(
                    !name.is_empty(),
                    "scene '{scene}': interactive node role='{role}' missing accessible name: {node}"
                );
            }
            if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
                for ch in children {
                    check_node(ch, scene, interactive_roles);
                }
            }
        }
    }

    for (scene, _) in SCENES {
        let rt = runtime(scene, true, (1120.0, 720.0));
        let parsed = rt.accessibility_json();
        check_node(&parsed, scene, &interactive_roles);
    }
}

#[test]
fn every_scene_stops_asking_for_frames() {
    let wants_frame = |rt: &mut Runtime<PreviewApp>| {
        rt.frame(1.0 / 60.0) || rt.has_pending_input() || rt.live_pending()
    };

    for (scene, _) in SCENES {
        let mut rt = runtime(scene, true, (1120.0, 720.0));
        for _ in 0..60 {
            rt.frame(1.0 / 30.0);
        }
        rt.set_system_reduced_motion(true);
        for _ in 0..20 {
            rt.frame(1.0 / 30.0);
        }
        assert!(
            !(0..20).any(|_| wants_frame(&mut rt)),
            "scene '{scene}' kept asking for frames while idle"
        );
    }
}

#[test]
fn every_scene_render_leaves_workspace_untouched() {
    let dir = tempfile::tempdir().expect("tempdir");
    let sample = dir.path().join("project.json");
    fs::write(&sample, br#"{"version":"1.0","scenes":[]}"#).unwrap();

    fn snapshot_dir(root: &Path) -> BTreeMap<String, Vec<u8>> {
        let mut map = BTreeMap::new();
        for entry in fs::read_dir(root).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_file() {
                map.insert(
                    path.file_name().unwrap().to_string_lossy().into_owned(),
                    fs::read(&path).unwrap(),
                );
            }
        }
        map
    }

    let before = snapshot_dir(dir.path());
    let spec = AppSpec {
        scenes: SCENES,
        fonts: rune_theme_opencode::FONTS,
        families: rune_theme_opencode::FAMILIES,
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("J2V Preview", (1120.0, 720.0), || fixture_app(false, PreviewQuality::Auto, PreviewQuality::Q100, false), view)
    };
    for (scene, _) in SCENES {
        let _ = initial_state(&spec, Some(scene));
    }
    let after = snapshot_dir(dir.path());
    assert_eq!(before, after);
}

#[test]
fn interactive_transport_volume_and_quality_flows() {
    let mut rt = runtime("ready", true, (1120.0, 720.0));

    // 1. Play / Pause button emits TogglePlayPause
    tap(&mut rt, "transport/play-pause");
    assert!(rt.state.playing);

    // 2. Next frame button steps +1 and pauses
    tap(&mut rt, "transport/next-frame");
    assert!(!rt.state.playing);
    assert_eq!(rt.state.current_frame, 127);

    // 3. Prev frame button steps -1
    tap(&mut rt, "transport/prev-frame");
    assert_eq!(rt.state.current_frame, 126);

    // 4. Mute toggle button mutes audio
    tap(&mut rt, "audio/mute");
    assert!(rt.state.muted);

    // 5. Keyboard shortcut Shift+Right steps +10 frames and '2' switches quality to 50%
    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    });
    rt.frame(1.0 / 30.0);
    rt.settle_all();
    assert_eq!(rt.state.current_frame, 136);

    rt.key(KeyEvent {
        key: Key::Text("2".into()),
        mods: Mods::default(),
    });
    rt.frame(1.0 / 30.0);
    rt.settle_all();
    assert_eq!(rt.state.requested_quality, PreviewQuality::Q50);

    let recorded = rt.state.service.recorded_commands();
    assert!(recorded.iter().any(|c| matches!(c, EngineCommand::TogglePlayPause)));
    assert!(recorded.iter().any(|c| matches!(c, EngineCommand::StepFrames(1))));
    assert!(recorded.iter().any(|c| matches!(c, EngineCommand::StepFrames(-1))));
    assert!(recorded.iter().any(|c| matches!(c, EngineCommand::StepFrames(10))));
    assert!(recorded.iter().any(|c| matches!(c, EngineCommand::SetMuted(true))));
    assert!(recorded.iter().any(|c| matches!(c, EngineCommand::SetQuality(PreviewQuality::Q50))));
}
