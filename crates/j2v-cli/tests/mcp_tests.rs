use j2v_cli::mcp::handlers::*;
use j2v_cli::mcp::server::J2vMcpServer;
use j2v_cli::mcp::types::*;
use serde_json::json;

fn create_sample_project() -> serde_json::Value {
    json!({
        "version": "1.0",
        "meta": {
            "title": "Rust MCP Unit Test",
            "width": 640,
            "height": 360,
            "fps": 30
        },
        "scenes": [
            {
                "id": "scene-1",
                "duration": "2s",
                "background": "#123456",
                "nodes": [
                    {
                        "id": "text-node",
                        "tag": "text",
                        "attrs": { "text": "MCP Test" },
                        "style": { "color": "#ffffff", "fontSize": "30px", "left": "20px", "top": "20px" }
                    }
                ]
            },
            {
                "id": "scene-2",
                "duration": "1s",
                "background": "#654321",
                "nodes": []
            }
        ]
    })
}

#[tokio::test]
async fn test_mcp_validate_project() {
    let proj = create_sample_project();
    let res = handle_validate_project(ValidateProjectParams {
        project: Some(proj),
        project_path: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["summary"]["scenes"], 2);
}

#[tokio::test]
async fn test_mcp_inspect_timeline() {
    let proj = create_sample_project();
    let res = handle_inspect_timeline(InspectTimelineParams {
        project: Some(proj),
        project_path: None,
        scene: Some("scene-2".to_string()),
        frames: Some(true),
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["totalDuration"], 3.0);
    assert_eq!(val["totalFrames"], 90);
    assert!(val.get("selectedScene").is_some());
    assert_eq!(val["selectedScene"]["id"], "scene-2");
}

#[tokio::test]
async fn test_mcp_get_duration() {
    let proj = create_sample_project();
    let res = handle_get_duration(GetDurationParams {
        project: Some(proj),
        project_path: None,
        scene: None,
        fps: Some(60),
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["totalDuration"], 3.0);
    assert_eq!(val["fps"], 60);
    assert_eq!(val["totalFrames"], 180);
}

#[tokio::test]
async fn test_mcp_capture_frame() {
    let proj = create_sample_project();
    let tmp_dir = tempfile::tempdir().unwrap();
    let out_file = tmp_dir.path().join("frame.png");

    let res = handle_capture_frame(CaptureFrameParams {
        project: Some(proj),
        project_path: None,
        time: Some("0.5s".to_string()),
        scene: None,
        output_path: Some(out_file.to_string_lossy().to_string()),
        width: Some(320),
        format: Some("png".to_string()),
        quality: None,
    });

    assert_eq!(res.is_error, Some(false));
    assert!(out_file.exists());
    assert!(out_file.metadata().unwrap().len() > 100);
}

#[tokio::test]
async fn test_mcp_capture_strip() {
    let proj = create_sample_project();
    let tmp_dir = tempfile::tempdir().unwrap();
    let out_file = tmp_dir.path().join("strip.png");

    let res = handle_capture_strip(CaptureStripParams {
        project: Some(proj),
        project_path: None,
        times: None,
        every: None,
        count: Some(3),
        scene: None,
        from: None,
        to: None,
        columns: Some(3),
        thumb_width: Some(160),
        gap: Some(4),
        pad: Some(8),
        label_style: Some("badge".to_string()),
        output_path: Some(out_file.to_string_lossy().to_string()),
    });

    assert_eq!(res.is_error, Some(false));
    assert!(out_file.exists());
    assert!(out_file.metadata().unwrap().len() > 100);
}

#[tokio::test]
async fn test_mcp_patch_project() {
    let proj = create_sample_project();
    let patch = json!([
        { "op": "replace", "path": "/meta/title", "value": "Patched Title" },
        { "op": "add", "path": "/meta/width", "value": 1920 }
    ]);

    let res = handle_patch_project(PatchProjectParams {
        project: Some(proj),
        project_path: None,
        patch,
        dry_run: Some(true),
        output_path: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["dryRun"], true);
    assert_eq!(val["operationsApplied"], 2);
    assert_eq!(val["project"]["meta"]["title"], "Patched Title");
    assert_eq!(val["project"]["meta"]["width"], 1920);
}

#[tokio::test]
async fn test_mcp_bundle_and_split() {
    let proj = create_sample_project();
    let tmp_dir = tempfile::tempdir().unwrap();
    let scenes_dir = tmp_dir.path().join("scenes");
    let split_out = tmp_dir.path().join("split_project.json");

    let split_res = handle_split_project(SplitProjectParams {
        project: Some(proj.clone()),
        project_path: None,
        dir: Some(scenes_dir.to_string_lossy().to_string()),
        output_path: Some(split_out.to_string_lossy().to_string()),
    });

    assert_eq!(split_res.is_error, Some(false));
    assert!(split_out.exists());
    assert!(scenes_dir.join("01-scene-1.json").exists());
    assert!(scenes_dir.join("02-scene-2.json").exists());

    let bundle_out = tmp_dir.path().join("bundled.json");
    let bundle_res = handle_bundle_project(BundleProjectParams {
        project: None,
        project_path: Some(split_out.to_string_lossy().to_string()),
        output_path: Some(bundle_out.to_string_lossy().to_string()),
    });

    assert_eq!(bundle_res.is_error, Some(false));
    assert!(bundle_out.exists());
    let bundled_str = std::fs::read_to_string(&bundle_out).unwrap();
    assert!(!bundled_str.contains("null"), "Bundled JSON should not contain nulls: {}", bundled_str);
    assert!(!bundled_str.contains("\"display\":"), "Bundled JSON should not contain unset display style");
    let bundled_val: serde_json::Value = serde_json::from_str(&bundled_str).unwrap();
    assert_eq!(bundled_val["scenes"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn test_mcp_server_aliases() {
    let server = J2vMcpServer::new();
    let proj = create_sample_project();

    // Call alias j2v_validate_project
    let res = server
        .j2v_validate_project(rmcp::handler::server::wrapper::Parameters(
            ValidateProjectParams {
                project: Some(proj.clone()),
                project_path: None,
            },
        ))
        .await;

    assert_eq!(res.is_error, Some(false));

    // Call alias get_timeline
    let res2 = server
        .get_timeline(rmcp::handler::server::wrapper::Parameters(
            InspectTimelineParams {
                project: Some(proj),
                project_path: None,
                scene: None,
                frames: Some(false),
            },
        ))
        .await;

    assert_eq!(res2.is_error, Some(false));
}

#[tokio::test]
async fn test_mcp_list_voices_and_languages() {
    let server = J2vMcpServer::new();

    // 1. List languages
    let res_langs = server
        .list_languages(rmcp::handler::server::wrapper::Parameters(
            ListLanguagesParams {
                project_path: None,
                query: None,
            },
        ))
        .await;

    assert_eq!(res_langs.is_error, Some(false));
    let text = match &res_langs.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert!(val["languageCount"].as_u64().unwrap() > 30);

    // 2. List voices for English
    let res_en = server
        .list_voices(rmcp::handler::server::wrapper::Parameters(
            ListVoicesParams {
                language: "en".to_string(),
                project_path: None,
                gender: Some("female".to_string()),
                model: None,
                query: None,
            },
        ))
        .await;

    assert_eq!(res_en.is_error, Some(false));
    let text_en = match &res_en.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_en: serde_json::Value = serde_json::from_str(text_en).unwrap();
    assert_eq!(val_en["provider"]["id"], "supertonic");
    assert_eq!(val_en["voiceCount"], 5);

    // 3. List voices for Hindi (routes to Sarvam)
    let res_hi = server
        .j2v_list_voices(rmcp::handler::server::wrapper::Parameters(
            ListVoicesParams {
                language: "hi-IN".to_string(),
                project_path: None,
                gender: None,
                model: None,
                query: None,
            },
        ))
        .await;

    assert_eq!(res_hi.is_error, Some(false));
    let text_hi = match &res_hi.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_hi: serde_json::Value = serde_json::from_str(text_hi).unwrap();
    assert_eq!(val_hi["provider"]["id"], "sarvam");
    assert!(val_hi["voiceCount"].as_u64().unwrap() > 5);
}

/// Alpha output is WebM-only; the handler must reject an `.mp4` target
/// before spawning FFmpeg (which would silently drop the alpha channel).
#[tokio::test]
async fn test_mcp_render_video_alpha_requires_webm() {
    let res = handle_render_video(RenderVideoParams {
        project: Some(create_sample_project()),
        project_path: None,
        output_path: Some("/tmp/j2v-alpha-should-not-exist.mp4".to_string()),
        alpha: Some(true),
        fps: None,
        no_audio: Some(true),
        audio_codec: None,
        audio_bitrate: None,
        audio_rate: None,
        threads: None,
        preset: None,
        crf: None,
        bitrate: None,
        encoder: None,
        encoder_preset: None,
        hwaccel: None,
    });

    assert_eq!(res.is_error, Some(true));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    assert!(text.contains("WebM"), "unexpected error: {}", text);
    assert!(!std::path::Path::new("/tmp/j2v-alpha-should-not-exist.mp4").exists());
}

#[tokio::test]
async fn test_mcp_render_video_encoder_and_metadata() {
    let tmp_dir = tempfile::tempdir().unwrap();
    let out_file = tmp_dir.path().join("mcp_render_test.mp4");
    let proj = json!({
        "version": "1.0",
        "meta": {
            "title": "MCP Render Encoder Test",
            "width": 160,
            "height": 120,
            "fps": 10
        },
        "scenes": [
            {
                "id": "s1",
                "duration": "0.5s",
                "background": "#112233",
                "nodes": []
            }
        ]
    });

    let res = handle_render_video(RenderVideoParams {
        project: Some(proj),
        project_path: None,
        output_path: Some(out_file.to_string_lossy().to_string()),
        alpha: Some(false),
        fps: Some(10),
        no_audio: Some(true),
        audio_codec: None,
        audio_bitrate: None,
        audio_rate: None,
        threads: Some(2),
        preset: Some("ultrafast".to_string()),
        crf: Some(23),
        bitrate: None,
        encoder: Some("software".to_string()),
        encoder_preset: None,
        hwaccel: Some("none".to_string()),
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["encoderRequested"], "software");
    assert_eq!(val["encoderUsed"], "libx264");
    assert_eq!(val["qualityMode"], "crf");
    assert_eq!(val["preset"], "ultrafast");
    assert_eq!(val["crf"], 23);
    assert_eq!(val["decodeHwaccelRequested"], "none");
    assert_eq!(val["decodeHwaccelUsed"], "software");
    assert!(out_file.exists());
}

