use std::sync::Arc;

use j2v_live_core::{EngineCommand, PreviewQuality, ProjectSummary, SceneMarker};
use rune::Pixels;

use crate::app::{LaunchConfig, PreviewApp};
use crate::backend::PreviewService;
use crate::machine::LoadState;

pub type Scene = (&'static str, fn(&mut PreviewApp));

pub const SCENES: &[Scene] = &[
    ("ready", |app| *app = fixture_app(false, PreviewQuality::Auto, PreviewQuality::Q100, false)),
    ("playing-50", |app| *app = fixture_app(true, PreviewQuality::Q50, PreviewQuality::Q50, false)),
    ("muted-25", |app| *app = fixture_app(false, PreviewQuality::Q25, PreviewQuality::Q25, true)),
    ("loading", |app| {
        *app = PreviewApp::from_launch(LaunchConfig::default());
        app.service = fixture_service();
        app.start_load("demo/project.json".into());
    }),
    ("error", |app| {
        *app = PreviewApp::from_launch(LaunchConfig::default());
        app.service = fixture_service();
        app.load_state = LoadState::Failed {
            message: "Expected valid JSON at /scenes/0/nodes/2".to_string(),
        };
    }),
];

fn fixture_service() -> PreviewService {
    PreviewService::Fixture {
        recorded: Vec::<EngineCommand>::new(),
        queued_events: Vec::new(),
    }
}

fn fixture_summary() -> ProjectSummary {
    ProjectSummary {
        title: "Product Launch Demo".to_string(),
        width: 1920,
        height: 1080,
        fps: 30,
        total_duration: 12.0,
        total_frames: 360,
        is_transparent: false,
        has_audio: true,
        scenes: vec![
            SceneMarker {
                id: "intro".to_string(),
                start_time: 0.0,
                duration: 4.0,
            },
            SceneMarker {
                id: "features".to_string(),
                start_time: 4.0,
                duration: 5.0,
            },
            SceneMarker {
                id: "outro".to_string(),
                start_time: 9.0,
                duration: 3.0,
            },
        ],
    }
}

fn synthetic_rgba_frame(w: u32, h: u32) -> Arc<[u8]> {
    let mut bytes = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let gx = (x * 255 / w.max(1)) as u8;
            let gy = (y * 255 / h.max(1)) as u8;
            bytes[idx] = 24u8.saturating_add(gx / 4);
            bytes[idx + 1] = 32u8.saturating_add(gy / 3);
            bytes[idx + 2] = 64u8.saturating_add(gx / 3);
            bytes[idx + 3] = 255;
        }
    }
    Arc::from(bytes)
}

pub fn fixture_app(
    playing: bool,
    requested_quality: PreviewQuality,
    active_quality: PreviewQuality,
    muted: bool,
) -> PreviewApp {
    let summary = fixture_summary();
    let scale = requested_quality.scale_factor(active_quality);
    let fw = ((summary.width as f32 * scale).round() as u32).max(2);
    let fh = ((summary.height as f32 * scale).round() as u32).max(2);

    let mut app = PreviewApp::from_launch(LaunchConfig {
        project_path: Some("examples/narrator-demo.json".into()),
        initial_time: None,
        initial_quality: requested_quality,
        initial_muted: muted,
    });
    app.service = fixture_service();
    app.load_state = LoadState::Ready(summary);
    app.playing = playing;
    app.current_time = 4.20;
    app.current_frame = 126;
    app.requested_quality = requested_quality;
    app.active_quality = active_quality;
    app.last_render_ms = 6.4;
    app.frame_size = (fw, fh);
    app.volume = 0.75;
    app.muted = muted;
    app.pixels = Pixels::from_shared(fw, fh, synthetic_rgba_frame(fw, fh));
    app
}
