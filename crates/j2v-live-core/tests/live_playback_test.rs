use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use j2v_live_core::{EngineCommand, EngineCoordinator, EngineEvent, PreviewQuality};

fn wait_for_event(
    handle: &j2v_live_core::EngineHandle,
    backlog: &mut Vec<EngineEvent>,
    timeout: Duration,
    mut pred: impl FnMut(&EngineEvent) -> bool,
) -> Option<EngineEvent> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Some(pos) = backlog.iter().position(&mut pred) {
            return Some(backlog.remove(pos));
        }
        if Instant::now() >= deadline {
            return None;
        }
        backlog.extend(handle.drain_events());
        if backlog.iter().any(&mut pred) {
            continue;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn test_coordinator_loads_renders_switches_quality_and_steps_frames() {
    let dir = tempfile::tempdir().unwrap();
    let project_path = dir.path().join("project.json");
    let json = r##"{
        "version": "1.0",
        "meta": {
            "title": "Live Core Integration Test",
            "width": 320,
            "height": 180,
            "fps": 30,
            "background": "#0f172a"
        },
        "scenes": [
            {
                "id": "intro",
                "duration": "1s",
                "nodes": [
                    {
                        "tag": "div",
                        "style": {
                            "width": "160px",
                            "height": "60px",
                            "backgroundColor": "#f97316"
                        }
                    }
                ]
            }
        ]
    }"##;
    fs::write(&project_path, json).unwrap();

    let wakes = Arc::new(AtomicUsize::new(0));
    let wakes_clone = Arc::clone(&wakes);
    let coord = EngineCoordinator::spawn(Arc::new(move || {
        wakes_clone.fetch_add(1, Ordering::Relaxed);
    }));
    let handle = coord.handle();
    let mut backlog = Vec::new();

    handle.send(EngineCommand::LoadProject {
        path: project_path,
        initial_time: None,
        initial_quality: Some(PreviewQuality::Q100),
    });

    let loaded = wait_for_event(&handle, &mut backlog, Duration::from_secs(10), |ev| {
        matches!(ev, EngineEvent::ProjectLoaded(_))
    });
    assert!(loaded.is_some(), "expected ProjectLoaded event");

    let first_frame = wait_for_event(&handle, &mut backlog, Duration::from_secs(10), |ev| {
        matches!(ev, EngineEvent::FrameReady(fb) if fb.frame_index == 0)
    });
    match first_frame {
        Some(EngineEvent::FrameReady(fb)) => {
            assert_eq!((fb.width, fb.height), (320, 180));
            assert_eq!(fb.rgba.len(), 320 * 180 * 4);
        }
        other => panic!("expected FrameReady at 320x180, got {other:?}"),
    }

    // Switch quality to 25% -> 80x45 pixels
    handle.send(EngineCommand::SetQuality(PreviewQuality::Q25));
    let q25_frame = wait_for_event(&handle, &mut backlog, Duration::from_secs(10), |ev| {
        matches!(ev, EngineEvent::FrameReady(fb) if fb.width == 80 && fb.height == 45)
    });
    assert!(q25_frame.is_some(), "expected 25% scaled 80x45 FrameReady");

    // Step forward 1 frame -> frame_index == 1
    handle.send(EngineCommand::StepFrames(1));
    let stepped_frame = wait_for_event(&handle, &mut backlog, Duration::from_secs(10), |ev| {
        matches!(ev, EngineEvent::FrameReady(fb) if fb.frame_index == 1 && fb.width == 80)
    });
    assert!(stepped_frame.is_some(), "expected FrameReady for frame 1");

    // Volume & mute controls do not panic or stall
    handle.send(EngineCommand::SetVolume(0.4));
    handle.send(EngineCommand::SetMuted(true));

    // Playback monotonicity: frames emitted during playback must never jump
    // ahead of the latest playhead frame or regress backward.
    handle.send(EngineCommand::SetQuality(PreviewQuality::Q100));
    let _ = wait_for_event(&handle, &mut backlog, Duration::from_secs(5), |ev| {
        matches!(ev, EngineEvent::FrameReady(fb) if fb.width == 320)
    });
    backlog.clear();
    handle.send(EngineCommand::SeekFrame(0));
    let _ = wait_for_event(&handle, &mut backlog, Duration::from_secs(5), |ev| {
        matches!(ev, EngineEvent::FrameReady(fb) if fb.frame_index == 0)
    });
    backlog.clear();

    handle.send(EngineCommand::SetPlaying(true));
    std::thread::sleep(Duration::from_millis(350));
    handle.send(EngineCommand::SetPlaying(false));
    std::thread::sleep(Duration::from_millis(50));
    backlog.extend(handle.drain_events());

    let mut latest_playhead = 0u64;
    let mut last_frame_shown: Option<u64> = None;
    for ev in &backlog {
        match ev {
            EngineEvent::PlaybackStateChanged { frame, .. } => {
                latest_playhead = latest_playhead.max(*frame);
            }
            EngineEvent::FrameReady(fb) => {
                assert!(
                    fb.frame_index <= latest_playhead,
                    "FrameReady {} jumped ahead of playhead {}",
                    fb.frame_index,
                    latest_playhead
                );
                if let Some(prev) = last_frame_shown {
                    assert!(
                        fb.frame_index >= prev,
                        "FrameReady regressed from {} to {}",
                        prev,
                        fb.frame_index
                    );
                }
                last_frame_shown = Some(fb.frame_index);
            }
            _ => {}
        }
    }

    handle.send(EngineCommand::Shutdown);

    assert!(wakes.load(Ordering::Relaxed) > 0);
}
