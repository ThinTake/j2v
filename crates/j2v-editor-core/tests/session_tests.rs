use std::path::Path;
use j2v_editor_core::EditorSession;

#[test]
fn test_session_open_and_metadata() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let session = EditorSession::open(demo_path).expect("Failed to open session");
    let meta = session.get_metadata();
    assert!(meta.width > 0);
    assert!(meta.height > 0);
    assert!(meta.duration > 0.0);
    assert!(!meta.scenes.is_empty());
}

#[test]
fn test_session_render_frame() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let mut session = EditorSession::open(demo_path).expect("Failed to open session");
    let meta = session.get_metadata();
    let buffer_size = (meta.width * meta.height * 4) as usize;
    let mut buffer = vec![0u8; buffer_size];

    let render_ms = session
        .render_frame_rgba(0.5, &mut buffer)
        .expect("Render frame failed");
    println!("Frame rendered in {:.2}ms", render_ms);

    // Verify buffer is not all zeros
    let has_non_zero = buffer.iter().any(|&b| b != 0);
    assert!(has_non_zero, "Rendered frame should not be completely blank");
}

#[test]
fn test_render_scale_preview() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        return;
    }

    let mut session = EditorSession::open(demo_path).expect("Failed to open session");
    assert_eq!(session.get_render_scale(), 1.0);
    let (orig_w, orig_h) = session.get_render_dimensions();
    assert_eq!(orig_w, session.resolved.width);
    assert_eq!(orig_h, session.resolved.height);

    // Switch to Half (0.5) quality
    session.set_render_scale(0.5);
    assert_eq!(session.get_render_scale(), 0.5);
    let (half_w, half_h) = session.get_render_dimensions();
    assert_eq!(half_w, orig_w / 2);
    assert_eq!(half_h, orig_h / 2);

    let half_buffer_len = (half_w * half_h * 4) as usize;
    let mut half_buffer = vec![0u8; half_buffer_len];
    let half_ms = session
        .render_frame_rgba(0.5, &mut half_buffer)
        .expect("Render half frame failed");
    println!("Half frame rendered in {:.2}ms", half_ms);
    assert!(half_buffer.iter().any(|&b| b != 0), "Half-res frame should have pixels");

    // Switch to Quarter (0.25) quality
    session.set_render_scale(0.25);
    let (q_w, q_h) = session.get_render_dimensions();
    assert_eq!(q_w, orig_w / 4);
    assert_eq!(q_h, orig_h / 4);
    let mut q_buffer = vec![0u8; (q_w * q_h * 4) as usize];
    let q_ms = session
        .render_frame_rgba(0.5, &mut q_buffer)
        .expect("Render quarter frame failed");
    println!("Quarter frame rendered in {:.2}ms", q_ms);
    assert!(q_buffer.iter().any(|&b| b != 0), "Quarter-res frame should have pixels");
}

#[test]
fn test_transparent_project_alpha() {
    let demo_path = Path::new("../../examples/transparent-subscribe-overlay.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let mut session = EditorSession::open(demo_path).expect("Failed to open session");
    let meta = session.get_metadata();
    let buffer_size = (meta.width * meta.height * 4) as usize;
    let mut buffer = vec![0u8; buffer_size];

    let _ = session
        .render_frame_rgba(2.66, &mut buffer)
        .expect("Render frame failed");

    // Top-left pixel (0,0) RGBA: buffer[0..4]
    // In transparent overlay, top-left must have alpha == 0
    let top_left_alpha = buffer[3];
    assert_eq!(
        top_left_alpha, 0,
        "Top-left corner of transparent project should have alpha = 0, got {}",
        top_left_alpha
    );

    // Overlay button is near the bottom (around y = 950, x = 960)
    // There should be opaque or non-zero alpha pixels in the lower half
    let has_opaque = buffer.chunks_exact(4).any(|p| p[3] > 0);
    assert!(has_opaque, "Transparent overlay should contain visible elements with alpha > 0");
}

#[test]
fn test_narrator_demo_audio_segments() {
    let demo_path = Path::new("../../examples/narrator-demo.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let session = EditorSession::open(demo_path).expect("Failed to open narrator demo");
    let segments = j2v_audio::collect_audio_segments(&session.project, &session.resolved);
    println!("Collected {} audio segments for narrator demo", segments.len());
    assert!(!segments.is_empty(), "Narrator demo should produce audio segments");
}

#[test]
fn test_audio_player_playback() {
    let demo_path = Path::new("../../examples/narrator-demo.json");
    if !demo_path.exists() {
        eprintln!("Skipping test: example not found at {:?}", demo_path);
        return;
    }

    let mut session = EditorSession::open(demo_path).expect("Failed to open narrator demo");
    assert!(session.audio_has_audio(), "Session should have audio");
    println!("Initial volume: {}", session.audio_get_volume());
    session.audio_set_volume(0.5);
    println!("Volume after set: {}", session.audio_get_volume());
    session.audio_play(0.0);
    session.audio_seek(1.0);
    session.audio_pause();
}

#[test]
fn test_cross_thread_audio_playback() {
    let demo_path = Path::new("../../examples/narrator-demo.json");
    if !demo_path.exists() {
        return;
    }

    // Thread A creates the audio player and then terminates
    let mut player = std::thread::spawn(move || {
        let (mut project, _) = j2v_template::load_project_with_templates(demo_path).unwrap();
        let _ = j2v_css::apply_project_stylesheets(&mut project);
        let base_dir = demo_path.parent().unwrap();
        let tts = j2v_audio::tts::TtsManager::new(&project, base_dir);
        tts.inject_cached_durations(&mut project);
        let _ = tts.synthesize_project(&mut project);
        let resolved = j2v_timeline::resolve_project(&project).unwrap();
        let audio_cache = j2v_audio::AudioCache::with_base_dir(base_dir);
        let segments = j2v_audio::collect_audio_segments(&project, &resolved);
        j2v_editor_core::AudioPlayer::new(&segments, &audio_cache, resolved.total_duration)
    })
    .join()
    .expect("Thread A panicked");

    assert!(player.has_audio());
    // Thread B (main thread) tries to play
    player.play(0.0);
    player.seek(1.0);
    player.pause();
}

#[test]
fn test_open_with_progress_stages() {
    let demo_path = Path::new("../../examples/narrator-demo.json");
    if !demo_path.exists() {
        return;
    }

    let stages = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let stages_clone = stages.clone();

    let session = EditorSession::open_with_progress(demo_path, &move |stage_id, p| {
        stages_clone.lock().unwrap().push((stage_id, p));
    }).expect("Failed to open narrator demo with progress");

    let recorded = stages.lock().unwrap();
    println!("Recorded {} progress stages:", recorded.len());
    for (stage_id, p) in recorded.iter() {
        println!("  [{:.0}%] stage {}", p * 100.0, stage_id);
    }
    assert!(recorded.len() >= 5, "Should have reported at least 5 stages");
    assert!(recorded.iter().any(|(s, _)| *s == 2), "Should report TTS stage (2)");
    assert_eq!(recorded.last().unwrap().1, 1.0, "Final progress should be 1.0");
    assert!(session.audio_has_audio());
}

#[test]
fn test_open_project_with_word_refs_fallback() {
    let php_path = Path::new("C:REPO_ROOT/Downloads/php-86-whats-new/project.json");
    if !php_path.exists() {
        return;
    }

    let session = EditorSession::open(php_path).expect("Failed to open php-86-whats-new with word refs");
    let meta = session.get_metadata();
    assert!(meta.duration > 0.0);
    assert_eq!(meta.scenes.len(), 5);
    println!("Successfully loaded php-86-whats-new: {} scenes, {:.2}s duration", meta.scenes.len(), meta.duration);
}

#[test]
fn test_open_with_service_options_override() {
    use j2v_editor_core::EditorSessionOptions;
    use j2v_types::{AlignConfig, SupertonicConfig, TtsConfig};

    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        return;
    }

    let custom_tts = TtsConfig {
        default_service: Some("supertonic".to_string()),
        supertonic: Some(SupertonicConfig {
            endpoint: Some("http://127.0.0.1:7788/v1/tts".to_string()),
            timeout: Some(30),
        }),
        align: Some(AlignConfig {
            endpoint: Some("http://127.0.0.1:7799/align".to_string()),
            mode: Some("auto".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };

    let options = EditorSessionOptions {
        tts: Some(custom_tts),
        override_project_config: true,
        align_mode: Some("auto".to_string()),
    };

    let session = EditorSession::open_with_progress_and_options(
        demo_path,
        Some(&options),
        &|_, _| {},
    )
    .expect("Failed to open session with custom options override");

    let tts_cfg = session.project.get_tts_config().expect("Should have tts config");
    assert_eq!(tts_cfg.default_service.as_deref(), Some("supertonic"));
    assert_eq!(
        tts_cfg
            .supertonic
            .as_ref()
            .and_then(|s| s.endpoint.as_deref()),
        Some("http://127.0.0.1:7788/v1/tts")
    );
    assert_eq!(
        tts_cfg
            .align
            .as_ref()
            .and_then(|a| a.endpoint.as_deref()),
        Some("http://127.0.0.1:7799/align")
    );
}
