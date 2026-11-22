use std::path::{Path, PathBuf};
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
    use j2v_types::TtsConfig;

    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        return;
    }

    let custom_tts: TtsConfig = serde_json::from_value(serde_json::json!({
        "defaultModel": "supertonic-local:supertonic-3",
        "defaultVoice": "M1",
        "services": {
            "supertonic-local": {
                "baseUrl": "http://127.0.0.1:7788/v1",
                "timeoutMs": 30
            }
        },
        "align": {
            "endpoint": "http://127.0.0.1:7799/align",
            "mode": "auto"
        }
    }))
    .expect("custom TTS config parses");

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
    assert_eq!(
        tts_cfg.default_model.as_deref(),
        Some("supertonic-local:supertonic-3")
    );
    assert_eq!(
        tts_cfg
            .services
            .get("supertonic-local")
            .and_then(|s| s.base_url.as_deref()),
        Some("http://127.0.0.1:7788/v1")
    );
    assert_eq!(
        tts_cfg
            .align
            .as_ref()
            .and_then(|a| a.endpoint.as_deref()),
        Some("http://127.0.0.1:7799/align")
    );
}

#[test]
fn test_phase2_inspection_and_outliner() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        return;
    }

    let session = EditorSession::open(demo_path).expect("Failed to open session");

    // 1. Project Timeline Data & Hierarchy
    let timeline_data = session.get_timeline_data();
    assert!(!timeline_data.scenes.is_empty(), "Should contain scenes");
    assert!(timeline_data.total_duration > 0.0);
    assert!(timeline_data.fps > 0.0);
    assert!(timeline_data.width > 0);
    assert!(timeline_data.height > 0);

    let first_scene = &timeline_data.scenes[0];
    assert!(!first_scene.id.is_empty());
    assert!(!first_scene.nodes.is_empty(), "First scene should contain nodes");

    let first_node = &first_scene.nodes[0];
    assert!(!first_node.id.is_empty());
    assert!(!first_node.tag.is_empty());

    // 2. Visible Node Bounds
    let bounds = session.get_visible_node_bounds(0.5);
    assert!(!bounds.is_empty(), "Should have visible node bounds at 0.5s");
    let first_bound = &bounds[0];
    assert!(first_bound.width > 0.0);
    assert!(first_bound.height > 0.0);

    // 3. Hit-testing
    let hit_x = first_bound.x + first_bound.width / 2.0;
    let hit_y = first_bound.y + first_bound.height / 2.0;
    let hit_node_id = session.hit_test(0.5, hit_x, hit_y);
    assert!(hit_node_id.is_some(), "Hit-test should find node at its center");

    // 4. Node Details for Inspector
    let details = session.get_node_details(&first_node.id, 0.5);
    assert!(details.is_some(), "Should find details for node: {}", first_node.id);
    let d = details.unwrap();
    assert_eq!(d.node_id, first_node.id);
    assert_eq!(d.scene_id, first_scene.id);
    assert!(!d.json_pointer.is_empty(), "Details should contain json_pointer");
}

#[test]
fn test_phase3_patch_undo_redo() {
    let demo_path = Path::new("../../examples/text-showcase-test.json");
    if !demo_path.exists() {
        return;
    }

    let mut session = EditorSession::open(demo_path).expect("Failed to open session");
    assert!(!session.can_undo(), "Initial session should not have undo");
    assert!(!session.can_redo(), "Initial session should not have redo");

    let bounds = session.get_visible_node_bounds(0.5);
    assert!(!bounds.is_empty());
    for (i, b) in bounds.iter().enumerate() {
        println!("  bound[{}]: tag={}, id={}, pointer={}, w={}", i, b.tag, b.node_id, b.json_pointer, b.width);
    }
    let target = &bounds[0];
    let pointer = target.json_pointer.clone();
    assert!(!pointer.is_empty(), "Bound info must include json_pointer");

    let orig_width = target.width;

    // 1. Apply resize patch
    let patch_json = format!(
        r#"[{{ "op": "add", "path": "{}/style/width", "value": "777px" }}]"#,
        pointer
    );
    session
        .apply_patch(&patch_json, "Resize width to 777px")
        .expect("Failed to apply resize patch");

    assert!(session.can_undo());
    assert!(!session.can_redo());
    assert_eq!(
        session.get_undo_description().as_deref(),
        Some("Resize width to 777px")
    );

    // Verify changed bound (777px width + 160px horizontal padding = 937px outer box)
    let updated_bounds = session.get_visible_node_bounds(0.5);
    let updated_target = updated_bounds
        .iter()
        .find(|b| b.json_pointer == pointer || b.node_id == target.node_id)
        .expect("Target node should exist after patch");
    assert_eq!(updated_target.width, 777.0 + 160.0);

    // 2. Undo
    let undone = session.undo().expect("Undo failed");
    assert!(undone);
    assert!(!session.can_undo());
    assert!(session.can_redo());

    let reverted_bounds = session.get_visible_node_bounds(0.5);
    let reverted_target = reverted_bounds
        .iter()
        .find(|b| b.json_pointer == pointer || b.node_id == target.node_id)
        .expect("Target node should exist after undo");
    assert_eq!(reverted_target.width, orig_width);

    // 3. Redo
    let redone = session.redo().expect("Redo failed");
    assert!(redone);
    assert!(session.can_undo());
    assert!(!session.can_redo());

    let redone_bounds = session.get_visible_node_bounds(0.5);
    let redone_target = redone_bounds
        .iter()
        .find(|b| b.json_pointer == pointer || b.node_id == target.node_id)
        .expect("Target node should exist after redo");
    assert_eq!(redone_target.width, 777.0 + 160.0);

    // 4. Verify project json serialization
    let json_str = session.get_project_json();
    assert!(json_str.contains("777px"));
}

#[test]
fn test_phase4_interactive_timeline_and_split() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_path = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("examples")
        .join("narrator-demo.json");

    let mut session = EditorSession::open(&project_path).expect("Failed to open narrator-demo");

    // 1. Verify timeline data contains DAG triggers, duration expressions, and word chips
    let timeline = session.get_timeline_data();
    assert!(!timeline.scenes.is_empty());
    let scene = &timeline.scenes[0];
    assert!(!scene.nodes.is_empty());

    // Check if any node has trigger_by or duration_expr
    let has_any_timing_expr = scene.nodes.iter().any(|n| {
        n.trigger_by.is_some() || n.duration_expr.is_some() || n.start_expr.is_some()
    });
    assert!(has_any_timing_expr, "Timeline nodes should have duration/start/trigger expressions");

    // 2. Test split node
    // Pick the first non-container node with non-trivial duration
    let target_node = scene.nodes.iter().find(|n| (n.end - n.start) >= 1.0)
        .expect("Should find a node with duration >= 1.0s");

    let split_time = target_node.start + 0.5;
    let initial_node_count = scene.nodes.len();
    let target_pointer = target_node.json_pointer.clone();
    let target_id = target_node.id.clone();

    // Split the node
    session.split_node(&target_pointer, split_time, false)
        .expect("Split node should succeed");

    // Verify timeline has 1 more node in that scene
    let updated_timeline = session.get_timeline_data();
    let updated_scene = &updated_timeline.scenes[0];
    assert_eq!(updated_scene.nodes.len(), initial_node_count + 1);

    // Verify part 1 duration is ~0.5s
    let part1 = updated_scene.nodes.iter().find(|n| n.id == target_id)
        .expect("Part 1 node should exist");
    assert!((part1.end - part1.start - 0.5).abs() < 0.05);

    // Verify part 2 exists right after
    let part2_id = format!("{}_part2", target_id);
    let part2 = updated_scene.nodes.iter().find(|n| n.id == part2_id)
        .expect("Part 2 continuation node should exist");
    assert!((part2.start - split_time).abs() < 0.05);

    // 3. Test undo split
    assert!(session.can_undo());
    let undone = session.undo().expect("Undo split failed");
    assert!(undone);

    let reverted_timeline = session.get_timeline_data();
    let reverted_scene = &reverted_timeline.scenes[0];
    assert_eq!(reverted_scene.nodes.len(), initial_node_count);

    // 4. Test redo split
    assert!(session.can_redo());
    let redone = session.redo().expect("Redo split failed");
    assert!(redone);

    let redone_timeline = session.get_timeline_data();
    assert_eq!(redone_timeline.scenes[0].nodes.len(), initial_node_count + 1);

    // 5. Test audio scrub without panics
    session.audio_scrub(1.25);
}

#[test]
fn test_phase5_asset_manager_and_templates() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let project_path = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("examples")
        .join("narrator-demo.json");

    let session = EditorSession::open(&project_path).expect("Failed to open narrator-demo");

    // 1. Discover assets
    let assets = session.get_project_assets();
    assert!(!assets.is_empty(), "Should discover media assets in project");
    let has_image_or_audio = assets.iter().any(|a| a.asset_type == "image" || a.asset_type == "audio");
    assert!(has_image_or_audio, "Discovered assets should include audio or image files");

    // 2. Discover templates
    let templates = session.get_project_templates();
    println!("Found {} templates in narrator-demo", templates.len());

    // 3. Test import asset into temporary directory
    let temp_dir = std::env::temp_dir().join("j2v_test_asset_proj");
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();
    let temp_proj = temp_dir.join("project.json");
    std::fs::write(&temp_proj, r#"{"meta": {"width": 1920, "height": 1080, "fps": 30}, "scenes": [{"id": "s1", "duration": "5s", "nodes": []}]}"#).unwrap();

    let temp_session = EditorSession::open(&temp_proj).expect("Failed to open temp project");

    // Create a dummy source asset outside project
    let dummy_source = std::env::temp_dir().join("sample_source_badge.png");
    std::fs::write(&dummy_source, b"fake png bytes").unwrap();

    let imported = temp_session.import_asset(&dummy_source, None).expect("Import asset should succeed");
    assert_eq!(imported.name, "sample_source_badge.png");
    assert_eq!(imported.asset_type, "image");
    assert_eq!(imported.relative_path, "assets/images/sample_source_badge.png");
    assert!(Path::new(&imported.absolute_path).exists());

    // Verify it appears in get_project_assets()
    let refreshed_assets = temp_session.get_project_assets();
    assert_eq!(refreshed_assets.len(), 1);
    assert_eq!(refreshed_assets[0].name, "sample_source_badge.png");

    let _ = std::fs::remove_file(&dummy_source);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_phase6_export_bundle_split_and_code_sync() {
    let temp_dir = std::env::temp_dir().join("j2v_test_phase6_proj");
    let _ = std::fs::remove_dir_all(&temp_dir);
    std::fs::create_dir_all(&temp_dir).unwrap();

    let project_path = temp_dir.join("project.json");
    let initial_json = r#"{
        "meta": { "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            {
                "id": "scene-intro",
                "duration": "3s",
                "nodes": [
                    { "id": "heading", "tag": "text", "content": "Welcome to J2V" }
                ]
            },
            {
                "id": "scene-features",
                "duration": "4s",
                "nodes": [
                    { "id": "feature-box", "tag": "div", "style": { "width": "400px" } }
                ]
            }
        ]
    }"#;
    std::fs::write(&project_path, initial_json).unwrap();

    let mut session = EditorSession::open(&project_path).expect("Failed to open test project");

    // 1. Test export_project_json
    let exported_str = session.export_project_json(None).expect("Export JSON failed");
    assert!(exported_str.contains("Welcome to J2V"));
    let export_file = temp_dir.join("exported_copy.json");
    session.export_project_json(Some(&export_file)).expect("Export to file failed");
    assert!(export_file.exists());

    // 2. Test validate_json
    let valid_report = EditorSession::validate_json(&exported_str);
    assert!(valid_report.contains("\"success\": true"));

    let syntax_err_report = EditorSession::validate_json(r#"{ "meta": { "width": 1920, invalid }"#);
    assert!(syntax_err_report.contains("\"success\": false"));
    assert!(syntax_err_report.contains("\"line\""));

    // 3. Test apply_raw_json (Code editor dual-sync & undo)
    let modified_json = r#"{
        "meta": { "width": 1920, "height": 1080, "fps": 60 },
        "scenes": [
            {
                "id": "scene-intro",
                "duration": "5s",
                "nodes": [
                    { "id": "heading", "tag": "text", "content": "Updated Live Code Title" }
                ]
            }
        ]
    }"#;
    session
        .apply_raw_json(modified_json, "Live Code Edit: Update Title & 60 FPS")
        .expect("Apply raw JSON should succeed");

    assert_eq!(session.resolved.fps, 60);
    assert!(session.can_undo());
    assert_eq!(
        session.get_undo_description().as_deref(),
        Some("Live Code Edit: Update Title & 60 FPS")
    );

    // Test undoing the code edit
    session.undo().expect("Undo should succeed");
    assert_eq!(session.resolved.fps, 30);
    assert_eq!(session.resolved.scenes.len(), 2);

    // Redo the code edit
    session.redo().expect("Redo should succeed");
    assert_eq!(session.resolved.fps, 60);

    // 4. Test bundle_project
    let bundle_file = temp_dir.join("bundled_distribution.json");
    let bundle_msg = session.bundle_project(&bundle_file).expect("Bundle should succeed");
    assert!(bundle_file.exists());
    assert!(bundle_msg.contains("Successfully bundled"));

    // 5. Test split_project
    let split_root_file = temp_dir.join("split_project.json");
    let split_count = session
        .split_project("scenes", &split_root_file)
        .expect("Split should succeed");
    assert_eq!(split_count, 1); // 1 scene in currently applied modified_json
    assert!(split_root_file.exists());
    assert!(temp_dir.join("scenes").join("01-scene-intro.json").exists());

    let _ = std::fs::remove_dir_all(&temp_dir);
}
