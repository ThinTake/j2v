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
        project_id: None,
        project: Some(proj),
        project_path: None,
        align_mode: None,
        scenes: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["summary"]["scenes"], 2);
    assert!(val.get("warnings").is_some(), "warnings field must be present");
    assert_eq!(val["warnings"].as_array().unwrap().len(), 0);
    assert!(val.get("errors").is_some(), "errors field must be present");
    assert_eq!(val["errors"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_mcp_validate_project_returns_warnings() {
    let proj_with_warnings = json!({
        "version": "1.0",
        "meta": {
            "title": "Warning Test",
            "width": 640,
            "height": 360,
            "fps": 30
        },
        "scenes": [
            {
                "id": "scene-1",
                "duration": "5s",
                "nodes": [
                    {
                        "id": "vo1",
                        "tag": "narrator",
                        "attrs": { "text": "This is the first sentence being spoken." },
                        "start": "0s"
                    },
                    {
                        "id": "vo2",
                        "tag": "narrator",
                        "attrs": { "text": "This is overlapping narration starting at the same time." },
                        "start": "0.5s"
                    },
                    {
                        "id": "formula",
                        "tag": "math",
                        "attrs": { "math": "$ frac(a, b) $" }
                    }
                ]
            }
        ]
    });

    let res = handle_validate_project(ValidateProjectParams {
        project_id: None,
        project: Some(proj_with_warnings),
        project_path: None,
        align_mode: None,
        scenes: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);

    let warnings = val["warnings"].as_array().expect("warnings array must be present");
    assert!(!warnings.is_empty(), "Should return warnings, got: {}", text);

    // Should catch overlapping narrators
    let has_overlap = warnings.iter().any(|w| {
        w["message"].as_str().unwrap_or("").contains("Overlapping narrator")
            || w["message"].as_str().unwrap_or("").contains("overlapping narrator")
    });
    assert!(has_overlap, "Expected overlapping narrators warning, got: {:?}", warnings);

    // Should catch malformed LaTeX fraction syntax
    let has_frac = warnings.iter().any(|w| {
        w["message"].as_str().unwrap_or("").contains("fraction")
    });
    assert!(has_frac, "Expected LaTeX fraction warning, got: {:?}", warnings);
}

#[tokio::test]
async fn test_mcp_validate_project_returns_overflow_warnings() {
    let proj_with_overflow = json!({
        "version": "1.0",
        "meta": {
            "title": "Overflow Test",
            "width": 1920,
            "height": 1080,
            "fps": 30
        },
        "scenes": [
            {
                "id": "scene-overflow",
                "duration": "5s",
                "nodes": [
                    {
                        "id": "card-offscreen",
                        "tag": "div",
                        "style": {
                            "position": "absolute",
                            "left": 1800,
                            "top": 100,
                            "width": 300,
                            "height": 200,
                            "backgroundColor": "#ff0000"
                        }
                    },
                    {
                        "id": "card-allowed",
                        "tag": "div",
                        "allowOverflow": true,
                        "style": {
                            "position": "absolute",
                            "left": 1800,
                            "top": 400,
                            "width": 300,
                            "height": 200,
                            "backgroundColor": "#00ff00"
                        }
                    }
                ]
            }
        ]
    });

    let res = handle_validate_project(ValidateProjectParams {
        project_id: None,
        project: Some(proj_with_overflow),
        project_path: None,
        align_mode: None,
        scenes: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);

    let warnings = val["warnings"].as_array().expect("warnings array must be present");
    assert_eq!(warnings.len(), 1, "Expected exactly 1 overflow warning (card-offscreen), got: {:?}", warnings);

    let w = &warnings[0];
    assert_eq!(w["path"], "/scenes/0/nodes/0");
    assert_eq!(w["nodeId"], "card-offscreen");
    let msg = w["message"].as_str().unwrap_or("");
    assert!(msg.contains("exceed video boundary (1920x1080) on right (overflows by 180px)"), "Unexpected message: {}", msg);
    assert_eq!(w["severity"], "warning");
}

#[tokio::test]
async fn test_mcp_inspect_timeline() {
    let proj = create_sample_project();
    let res = handle_inspect_timeline(InspectTimelineParams {
        project_id: None,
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
async fn test_mcp_inspect_narrator_tokens() {
    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "Narrator Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            {
                "id": "scene-1",
                "duration": "5s",
                "nodes": [
                    {
                        "id": "vo1",
                        "tag": "narrator",
                        "attrs": { "text": "What if you could generate video?" }
                    }
                ]
            }
        ]
    });

    let res = handle_inspect_narrator_tokens(InspectNarratorTokensParams {
        project_id: None,
        project: Some(proj),
        project_path: None,
        scene: None,
        narrator_id: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    let narrators = val["narrators"].as_array().expect("narrators array");
    assert_eq!(narrators.len(), 1);
    assert_eq!(narrators[0]["id"], "vo1");
    let tokens = narrators[0]["tokens"].as_array().expect("tokens array");
    assert!(!tokens.is_empty());
    assert_eq!(tokens[0]["word"], "What");
    assert_eq!(tokens[0]["anchorStart"], "vo1@word:what");
    assert_eq!(tokens[0]["anchorEnd"], "vo1@word:what~end");
}

#[tokio::test]
async fn test_mcp_inspect_narrator_tokens_disambiguates_repeats_and_hyphens() {
    let proj = serde_json::json!({
        "version": "1.0",
        "meta": { "title": "Narrator Repeat Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            {
                "id": "scene-1",
                "duration": "5s",
                "nodes": [
                    {
                        "id": "vo1",
                        "tag": "narrator",
                        "attrs": { "text": "Count the sixty-seven, and the apples." }
                    }
                ]
            }
        ]
    });

    let res = handle_inspect_narrator_tokens(InspectNarratorTokensParams {
        project_id: None,
        project: Some(proj),
        project_path: None,
        scene: None,
        narrator_id: None,
    });

    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    let tokens = val["narrators"][0]["tokens"].as_array().unwrap();
    assert_eq!(tokens[1]["anchorStart"], "vo1@word:the#1");
    assert_eq!(tokens[2]["clean"], "sixty-seven");
    assert_eq!(tokens[2]["anchorStart"], "vo1@word:sixty-seven");
    assert_eq!(tokens[4]["anchorStart"], "vo1@word:the#2");
    assert_eq!(tokens[4]["anchorEnd"], "vo1@word:the#2~end");
}

#[tokio::test]
async fn test_mcp_get_duration() {
    let proj = create_sample_project();
    let res = handle_get_duration(GetDurationParams {
        project_id: None,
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
        project_id: None,
        project: Some(proj),
        project_path: None,
        time: Some("0.5s".to_string()),
        scene: None,
        output_path: Some(out_file.to_string_lossy().to_string()),
        width: Some(320),
        format: Some("png".to_string()),
        quality: None,
        return_image: Some(true),
    });

    assert_eq!(res.is_error, Some(false));
    assert!(out_file.exists());
    assert!(out_file.metadata().unwrap().len() > 100);
    // Verify direct image content block is returned
    assert!(res.content.iter().any(|c| matches!(c, rmcp::model::ContentBlock::Image { .. })));
}

#[tokio::test]
async fn test_mcp_capture_strip() {
    let proj = create_sample_project();
    let tmp_dir = tempfile::tempdir().unwrap();
    let out_file = tmp_dir.path().join("strip.png");

    let res = handle_capture_strip(CaptureStripParams {
        project_id: None,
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
        return_image: Some(true),
        scenes: None,
        frames_per_scene: None,
        scenes_per_sheet: None,
        align_mode: None,
    });

    assert_eq!(res.is_error, Some(false));
    assert!(out_file.exists());
    assert!(out_file.metadata().unwrap().len() > 100);
    // Verify direct image content block is returned
    assert!(res.content.iter().any(|c| matches!(c, rmcp::model::ContentBlock::Image { .. })));
}

#[tokio::test]
async fn test_mcp_capture_strip_batched_paginated() {
    let mut proj = create_sample_project();
    proj["scenes"].as_array_mut().unwrap().push(json!({
        "id": "scene-3",
        "duration": "1s",
        "background": "#336699",
        "nodes": []
    }));
    let tmp_dir = tempfile::tempdir().unwrap();
    let out_file = tmp_dir.path().join("qa.png");

    let res = handle_capture_strip(CaptureStripParams {
        project_id: None,
        project: Some(proj),
        project_path: None,
        times: None,
        every: None,
        count: None,
        scene: None,
        from: None,
        to: None,
        columns: None,
        thumb_width: Some(160),
        gap: Some(4),
        pad: Some(8),
        label_style: Some("bar".to_string()),
        output_path: Some(out_file.to_string_lossy().to_string()),
        return_image: Some(true),
        scenes: Some(json!(["0..2"])),
        frames_per_scene: Some(2),
        scenes_per_sheet: Some(2),
        align_mode: Some("estimate".to_string()),
    });

    assert_eq!(res.is_error, Some(false));
    let sheet1 = tmp_dir.path().join("qa-01.png");
    let sheet2 = tmp_dir.path().join("qa-02.png");
    assert!(sheet1.exists(), "expected paginated sheet 1");
    assert!(sheet2.exists(), "expected paginated sheet 2");

    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["batched"], true);
    assert_eq!(val["sheetCount"], 2);
    assert_eq!(val["sceneCount"], 3);
    assert_eq!(val["totalFrames"], 6);
    let img_count = res
        .content
        .iter()
        .filter(|c| matches!(c, rmcp::model::ContentBlock::Image { .. }))
        .count();
    assert_eq!(img_count, 2);
}

#[tokio::test]
async fn test_mcp_patch_project() {
    let proj = create_sample_project();
    let patch = json!([
        { "op": "replace", "path": "/meta/title", "value": "Patched Title" },
        { "op": "add", "path": "/meta/width", "value": 1920 }
    ]);

    let res = handle_patch_project(PatchProjectParams {
        project_id: None,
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
async fn test_mcp_list_voices_and_languages() {
    let server = J2vMcpServer::new();

    // 1. List languages
    let res_langs = server
        .list_languages(rmcp::handler::server::wrapper::Parameters(
            ListLanguagesParams {
                project_path: None,
                query: None,
                include_disabled: None,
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
                language: Some("en".to_string()),
                service: None,
                project_path: None,
                gender: Some("female".to_string()),
                model: None,
                query: None,
                include_disabled: None,
            },
        ))
        .await;

    assert_eq!(res_en.is_error, Some(false));
    let text_en = match &res_en.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_en: serde_json::Value = serde_json::from_str(text_en).unwrap();
    assert!(val_en["voices"].as_array().map(|a| !a.is_empty()).unwrap_or(false));
    assert!(val_en["voiceCount"].as_u64().unwrap() >= 5);
    assert!(
        val_en["models"]
            .as_array()
            .is_some_and(|m| m.iter().any(|item| item["supportsAudioTags"] == false)),
        "list_voices should summarize per-model audio tag support: {val_en}"
    );

    // 3. List voices for Hindi (served by the sarvam catalog; include
    // disabled so a machine-local config that disables sarvam can't flake us)
    let res_hi = server
        .list_voices(rmcp::handler::server::wrapper::Parameters(
            ListVoicesParams {
                language: Some("hi-IN".to_string()),
                service: None,
                project_path: None,
                gender: None,
                model: None,
                query: None,
                include_disabled: Some(true),
            },
        ))
        .await;

    assert_eq!(res_hi.is_error, Some(false));
    let text_hi = match &res_hi.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_hi: serde_json::Value = serde_json::from_str(text_hi).unwrap();
    assert!(val_hi["voices"].as_array().map(|a| a.iter().any(|v| v["service"] == "sarvam")).unwrap_or(false));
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

#[tokio::test]
async fn test_mcp_schema_portability() {
    use rmcp::ServerHandler;
    let server = J2vMcpServer::new().with_file_tools(true);

    let tool_names = [
        "validate_project",
        "inspect_timeline",
        "get_duration",
        "capture_frame",
        "capture_strip",
        "patch_project",
        "render_video",
        "render_images",
        "list_voices",
        "list_languages",
        "list_audio_tags",
        "list_docs",
        "get_doc",
        "search_docs",
        "list_nodes",
        "get_node",
        "list_styles",
        "search_styles",
        "fetch_photo",
        "preview_voice",
        "suggest_music",
        "get_project_schema",
        "run_rhai",
    ];

    for name in &tool_names {
        let tool = server.get_tool(name).unwrap_or_else(|| panic!("Tool '{}' should exist", name));
        let schema_val = serde_json::Value::Object((*tool.input_schema).clone());

        if let Some(props) = schema_val.get("properties").and_then(|p| p.as_object()) {
            for (prop_name, prop_val) in props {
                // 1. Ensure type is NEVER an array (OpenAPI / Gemini portability requirement)
                if let Some(type_val) = prop_val.get("type") {
                    assert!(
                        !type_val.is_array(),
                        "Tool '{}' property '{}' has array type: {:?}",
                        tool.name,
                        prop_name,
                        type_val
                    );
                }

                // 2. Ensure property has at least one validation keyword
                let has_validation = prop_val.get("type").is_some()
                    || prop_val.get("anyOf").is_some()
                    || prop_val.get("oneOf").is_some()
                    || prop_val.get("allOf").is_some()
                    || prop_val.get("$ref").is_some()
                    || prop_val.get("enum").is_some()
                    || prop_val.get("const").is_some();
                assert!(
                    has_validation,
                    "Tool '{}' property '{}' carries no validation keywords: {:?}",
                    tool.name,
                    prop_name,
                    prop_val
                );
            }
        }
    }
}

#[tokio::test]
async fn test_mcp_get_project_schema() {
    let res = handle_get_project_schema(GetProjectSchemaParams { section: None });
    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text block"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["version"], env!("CARGO_PKG_VERSION"));
    assert!(val.get("nodes").is_some());
    assert!(val.get("animations").is_some());
    assert!(val.get("timelineSyntax").is_some());
    assert!(val["projectStructure"]["meta"].get("author").is_some());
    assert!(val["projectStructure"]["meta"].get("description").is_some());

    // Test section filter
    let res_nodes = handle_get_project_schema(GetProjectSchemaParams {
        section: Some("nodes".to_string()),
    });
    assert_eq!(res_nodes.is_error, Some(false));
    let text_nodes = match &res_nodes.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text block"),
    };
    let val_nodes: serde_json::Value = serde_json::from_str(text_nodes).unwrap();
    assert!(val_nodes.get("nodes").is_some());
    assert!(val_nodes.get("animations").is_none());
}

fn mcp_text(res: &rmcp::model::CallToolResult) -> serde_json::Value {
    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text block"),
    };
    serde_json::from_str(text).unwrap()
}

fn mcp_text_expect_error(res: &rmcp::model::CallToolResult) -> String {
    assert_eq!(res.is_error, Some(true));
    match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => t.text.clone(),
        _ => panic!("Expected text block"),
    }
}

#[tokio::test]
async fn test_mcp_suggest_music_list_and_copy() {
    let val = mcp_text(&handle_suggest_music(SuggestMusicParams {
        mood: None,
        list: Some(true),
        output_dir: None,
    }));
    assert_eq!(val["moods"].as_array().unwrap().len(), 4);

    let dir = std::env::temp_dir().join(format!("j2v_mcp_music_{}", std::process::id()));
    let val = mcp_text(&handle_suggest_music(SuggestMusicParams {
        mood: Some("promo".to_string()),
        list: None,
        output_dir: Some(dir.to_string_lossy().to_string()),
    }));
    assert_eq!(val["mood"], "promo");
    assert_eq!(val["audioSnippet"]["loop"], true);
    assert!(std::path::Path::new(val["path"].as_str().unwrap()).exists());
    let _ = std::fs::remove_dir_all(&dir);

    let err = mcp_text_expect_error(&handle_suggest_music(SuggestMusicParams {
        mood: Some("lofi".to_string()),
        list: None,
        output_dir: None,
    }));
    assert!(err.contains("unknown mood"), "unexpected: {}", err);
}

#[tokio::test]
async fn test_mcp_preview_voice_rejects_long_text() {
    let err = mcp_text_expect_error(&handle_preview_voice(PreviewVoiceParams {
        text: "x".repeat(250),
        lang: None,
        model: None,
        voice: None,
        pace: None,
        pitch: None,
        project_path: None,
        output_dir: None,
    }));
    assert!(err.contains("200"), "unexpected: {}", err);
}

#[tokio::test]
async fn test_mcp_fetch_photo_rejects_empty_query() {
    let err = mcp_text_expect_error(&handle_fetch_photo(FetchPhotoParams {
        query: "   ".to_string(),
        limit: None,
        output_dir: None,
    }));
    assert!(err.contains("must not be empty"), "unexpected: {}", err);
}

#[tokio::test]
async fn test_mcp_template_tools() {
    let server = J2vMcpServer::new();

    // 1. List templates
    let res_list = server
        .list_templates(rmcp::handler::server::wrapper::Parameters(
            ListTemplatesParams {
                project_path: None,
                category: None,
            },
        ))
        .await;
    assert_eq!(res_list.is_error, Some(false));
    let text = match &res_list.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert!(val["count"].as_u64().unwrap() >= 7);

    // 2. Search templates
    let res_search = server
        .search_templates(rmcp::handler::server::wrapper::Parameters(
            SearchTemplatesParams {
                query: "phone".to_string(),
                project_path: None,
                limit: Some(10),
            },
        ))
        .await;
    assert_eq!(res_search.is_error, Some(false));
    let text_search = match &res_search.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_search: serde_json::Value = serde_json::from_str(text_search).unwrap();
    assert!(val_search["count"].as_u64().unwrap() >= 1);

    // 3. Get template
    let res_get = server
        .get_template(rmcp::handler::server::wrapper::Parameters(
            GetTemplateParams {
                tag: "iphone".to_string(),
                project_path: None,
            },
        ))
        .await;
    assert_eq!(res_get.is_error, Some(false));
    let text_get = match &res_get.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_get: serde_json::Value = serde_json::from_str(text_get).unwrap();
    assert_eq!(val_get["tag"], "iphone");
    assert_eq!(val_get["slots"][0], "screen");
    assert_eq!(val_get["category"], "devices");
}

#[tokio::test]
async fn test_mcp_list_templates_category_filter() {
    let server = J2vMcpServer::new();

    // Devices filter returns the 7 device mockups.
    let res = server
        .list_templates(rmcp::handler::server::wrapper::Parameters(
            ListTemplatesParams {
                project_path: None,
                category: Some("devices".to_string()),
            },
        ))
        .await;
    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["category"], "devices");
    let tags: Vec<&str> = val["templates"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["tag"].as_str())
        .collect();
    for expected in ["iphone", "android", "browser", "computer", "desktop", "laptop", "tablet"] {
        assert!(tags.contains(&expected), "{tags:?}");
    }
    assert_eq!(val["count"].as_u64().unwrap(), tags.len() as u64);
    // Category catalog carries descriptions.
    let cats = val["categories"].as_array().unwrap();
    let devices = cats.iter().find(|c| c["name"] == "devices").unwrap();
    assert!(devices["description"].as_str().unwrap().contains("screen slot"));

    // Scenes filter returns all 6 scene-level narrative templates.
    let res_scenes = server
        .list_templates(rmcp::handler::server::wrapper::Parameters(
            ListTemplatesParams {
                project_path: None,
                category: Some("scenes".to_string()),
            },
        ))
        .await;
    assert_eq!(res_scenes.is_error, Some(false));
    let text_scenes = match &res_scenes.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_scenes: serde_json::Value = serde_json::from_str(text_scenes).unwrap();
    assert_eq!(val_scenes["category"], "scenes");
    let scene_tags: Vec<&str> = val_scenes["templates"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["tag"].as_str())
        .collect();
    for expected in [
        "scene-split-explainer",
        "scene-metric-monument",
        "scene-code-walkthrough",
        "scene-comparison-cards",
        "scene-news-chyron",
        "scene-quote-proof",
    ] {
        assert!(scene_tags.contains(&expected), "{scene_tags:?}");
    }

    // Unknown category yields an empty list (no error — agents can recover).
    let res_empty = server
        .list_templates(rmcp::handler::server::wrapper::Parameters(
            ListTemplatesParams {
                project_path: None,
                category: Some("nope".to_string()),
            },
        ))
        .await;
    assert_eq!(res_empty.is_error, Some(false));
    let text_empty = match &res_empty.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val_empty: serde_json::Value = serde_json::from_str(text_empty).unwrap();
    assert_eq!(val_empty["count"], 0);
}

#[tokio::test]
async fn test_mcp_list_sfx() {
    let server = J2vMcpServer::new();
    let res = server.list_sfx().await;
    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["count"].as_u64(), Some(j2v_types::SFX_CATALOG.len() as u64));
    let names: Vec<&str> = val["effects"].as_array().unwrap().iter().filter_map(|e| e["name"].as_str()).collect();
    for n in ["click", "typing", "whoosh", "chime", "success", "error", "thud", "shutter", "pop", "tick", "swoosh", "ding", "riser", "notification", "keypress", "soft_pop", "soft_click", "pen_scratch", "subtle_whoosh"] {
        assert!(names.contains(&n), "{names:?}");
    }
    let whoosh = val["effects"].as_array().unwrap().iter().find(|e| e["name"] == "whoosh").unwrap();
    assert!(whoosh["description"].as_str().unwrap().contains("sweep"));
}

#[tokio::test]
async fn test_mcp_preview_sfx_writes_wav() {
    use rmcp::handler::server::wrapper::Parameters;
    let server = J2vMcpServer::new();
    let dir = tempfile::tempdir().expect("temp dir");
    let out = dir.path().join("ding.wav");
    let res = server
        .preview_sfx(Parameters(PreviewSfxParams {
            name: "ding".to_string(),
            pitch: None,
            duration: None,
            output_path: Some(out.to_str().unwrap().to_string()),
        }))
        .await;
    assert_eq!(res.is_error, Some(false));
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["name"].as_str(), Some("ding"));
    assert!(out.exists(), "preview WAV must exist");
    assert!(out.metadata().unwrap().len() > 100);

    // Unknown name errors.
    let res_err = server
        .preview_sfx(Parameters(PreviewSfxParams {
            name: "whosh".to_string(),
            pitch: None,
            duration: None,
            output_path: None,
        }))
        .await;
    assert_eq!(res_err.is_error, Some(true));
}

#[tokio::test]
async fn test_mcp_file_tools_disabled_by_default() {
    use rmcp::ServerHandler;
    let server = J2vMcpServer::new();
    // patch_project must be absent when file tools are disabled
    assert!(server.get_tool("patch_project").is_none());
    // core engine and doc tools must be present
    assert!(server.get_tool("validate_project").is_some());
    assert!(server.get_tool("capture_frame").is_some());
    assert!(server.get_tool("render_video").is_some());
    assert!(server.get_tool("get_project_schema").is_some());
}

#[tokio::test]
async fn test_mcp_file_tools_enabled() {
    use rmcp::ServerHandler;
    let server = J2vMcpServer::new().with_file_tools(true);
    assert!(server.get_tool("patch_project").is_some());
    assert!(server.get_tool("validate_project").is_some());
    assert!(server.get_tool("run_rhai").is_some());
}

#[tokio::test]
async fn test_mcp_run_rhai_default_enabled_and_jailed() {
    use rmcp::ServerHandler;
    let tmp = tempfile::tempdir().unwrap();
    // run_rhai is workspace-jailed and intentionally available without --enable-file-tools.
    let server = J2vMcpServer::new().with_workspace_root(tmp.path().to_path_buf());
    assert!(server.get_tool("run_rhai").is_some());

    let err_res = handle_run_rhai_in_workspace(
        tmp.path(),
        RunRhaiParams {
            project_id: None,
            workspace: Some("../escape".to_string()),
            script: r#"fs_write("a.txt", "x")"#.to_string(),
            args: None,
            timeout_ms: None,
        },
    );
    assert_eq!(err_res.is_error, Some(true));

    // Excessive strip frames_per_scene / total frames must be rejected cleanly.
    let strip_excess = handle_capture_strip(CaptureStripParams {
        project_id: None,
        project: Some(create_sample_project()),
        project_path: None,
        times: None,
        every: None,
        count: None,
        scene: None,
        from: None,
        to: None,
        columns: None,
        thumb_width: None,
        gap: None,
        pad: None,
        label_style: None,
        output_path: None,
        return_image: Some(false),
        scenes: Some(json!(["all"])),
        frames_per_scene: Some(25),
        scenes_per_sheet: None,
        align_mode: None,
    });
    assert_eq!(strip_excess.is_error, Some(true));
}

#[test]
fn test_phase2_e2e_rhai_replay_without_python() {
    let dir = tempfile::tempdir().unwrap();
    let content_dir = dir.path().join("content");
    std::fs::create_dir_all(&content_dir).unwrap();

    // Part 1 uses an object map for `quizzes`; Part 2 uses an array list (heterogeneous shapes).
    std::fs::write(
        content_dir.join("part1.json"),
        serde_json::to_string_pretty(&json!({
            "lessons": [{
                "id": "fractions",
                "title": "Equivalent Fractions",
                "narration": "Equivalent fractions represent the same portion of a whole even when the numerator changes."
            }],
            "quizzes": {
                "q1": { "prompt": "What equals 2/4?", "answer": "1/2" }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(
        content_dir.join("part2.json"),
        serde_json::to_string_pretty(&json!({
            "lessons": [],
            "quizzes": [
                { "prompt": "Simplify 6/12", "answer": "1/2" }
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    // 1. Run all UC-1..UC-5 build/SVG/anchor/QA/workbook tasks via sandboxed Rhai (no Python/shell).
    let build_script = r###"
        let parts = fs_glob("content/*.json");
        let all_lessons = [];
        let all_quizzes = [];
        for p in parts {
            let data = parse_json(fs_read(p));
            for l in data.lessons {
                all_lessons.push(l);
            }
            if type_of(data.quizzes) == "map" {
                for key in data.quizzes.keys() {
                    all_quizzes.push(data.quizzes[key]);
                }
            } else {
                for q in data.quizzes {
                    all_quizzes.push(q);
                }
            }
        }

        // Procedural SVG using gcd + xml_escape + lerp
        let reduced_num = 6 / gcd(6, 12);
        let reduced_den = 12 / gcd(6, 12);
        let svg_title = xml_escape("Fractions <1/2> & 6/12");
        let mid_x = lerp(20, 220, 0.5);
        let svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 80">
            <text x="${mid_x}" y="30" fill="#ffffff">${svg_title}: ${reduced_num}/${reduced_den}</text>
        </svg>`;
        fs_write("assets/fraction.svg", svg);

        // Compile modular scene $refs + word-synchronized narrator anchors
        let lesson = all_lessons[0];
        let anchors = j2v_word_anchors(lesson.narration, "vo", [0.25, 0.75]);

        fs_write("scenes/01-intro.json", to_json_pretty(#{
            id: "intro",
            duration: "2s",
            background: "#0f172a",
            nodes: [
                #{
                    id: "hero",
                    tag: "text",
                    attrs: #{ text: args.courseTitle },
                    style: #{ color: "#f8fafc", fontSize: "36px", left: "40px", top: "40px" }
                }
            ]
        }));

        fs_write("scenes/02-lesson.json", to_json_pretty(#{
            id: lesson.id,
            nodes: [
                #{
                    id: "vo",
                    tag: "narrator",
                    start: "0s",
                    attrs: #{ text: lesson.narration }
                },
                #{
                    id: "diagram",
                    tag: "img",
                    start: anchors[0],
                    attrs: #{ src: "assets/fraction.svg" },
                    style: #{ width: "240px", height: "80px", left: "40px", top: "60px" }
                },
                #{
                    id: "callout",
                    tag: "text",
                    start: anchors[1],
                    attrs: #{ text: lesson.title },
                    style: #{ color: "#38bdf8", fontSize: "28px", left: "40px", top: "170px" }
                }
            ]
        }));

        fs_write("scenes/03-quiz.json", to_json_pretty(#{
            id: "quiz",
            duration: "2s",
            background: "#1e293b",
            nodes: [
                #{
                    id: "qtext",
                    tag: "text",
                    attrs: #{ text: all_quizzes[0].prompt },
                    style: #{ color: "#e2e8f0", fontSize: "28px", left: "40px", top: "40px" }
                }
            ]
        }));

        fs_write("project.json", to_json_pretty(#{
            version: "1.0",
            meta: #{ title: args.courseTitle, width: 640, height: 360, fps: 30 },
            scenes: [
                #{ "$ref": "scenes/01-intro.json" },
                #{ "$ref": "scenes/02-lesson.json" },
                #{ "$ref": "scenes/03-quiz.json" }
            ]
        }));

        // Generate transcript + practice workbook Markdown artifacts
        let total_words = word_count(lesson.narration);
        fs_write("transcript.md", `# Transcript\n\n## ${lesson.title}\n${lesson.narration}\n`);
        let wb = "# Workbook\n\n";
        for q in all_quizzes {
            wb += `- **Q:** ${q.prompt} _(Ans: ${q.answer})_\n`;
        }
        fs_write("practice-workbook.md", wb);

        #{
            lessons: all_lessons.len(),
            quizzes: all_quizzes.len(),
            words: total_words,
            anchors: anchors
        }
    "###;

    let rhai_res = handle_run_rhai_in_workspace(
        dir.path(),
        RunRhaiParams {
            project_id: None,
            workspace: None,
            script: build_script.to_string(),
            args: Some(json!({ "courseTitle": "Basic Arithmetic" })),
            timeout_ms: None,
        },
    );
    assert_eq!(
        rhai_res.is_error,
        Some(false),
        "run_rhai failed: {:?}",
        rhai_res.content
    );
    assert!(dir.path().join("project.json").exists());
    assert!(dir.path().join("assets/fraction.svg").exists());
    assert!(dir.path().join("transcript.md").exists());
    assert!(dir.path().join("practice-workbook.md").exists());

    // 2. Validate scene slice offline via native alignMode='estimate' + scenes=['1..2'] (no cloning).
    let proj_path = dir.path().join("project.json");
    let slice_val = handle_validate_project(ValidateProjectParams {
        project_id: None,
        project: None,
        project_path: Some(proj_path.to_string_lossy().to_string()),
        align_mode: Some("estimate".to_string()),
        scenes: Some(vec!["1..2".to_string()]),
    });
    assert_eq!(slice_val.is_error, Some(false), "{:?}", slice_val.content);
    let slice_json: serde_json::Value = match &slice_val.content[0] {
        rmcp::model::ContentBlock::Text(t) => serde_json::from_str(&t.text).unwrap(),
        _ => panic!("expected text"),
    };
    assert_eq!(slice_json["success"], true);
    assert_eq!(slice_json["summary"]["scenes"], 2);

    // 3. Generate paginated batched QA contact sheets across all 3 scenes (2 per sheet -> 2 sheets).
    let qa_out = dir.path().join(".j2v/qa.png");
    let strip_res = handle_capture_strip(CaptureStripParams {
        project_id: None,
        project: None,
        project_path: Some(proj_path.to_string_lossy().to_string()),
        times: None,
        every: None,
        count: None,
        scene: None,
        from: None,
        to: None,
        columns: None,
        thumb_width: Some(180),
        gap: Some(4),
        pad: Some(8),
        label_style: Some("bar".to_string()),
        output_path: Some(qa_out.to_string_lossy().to_string()),
        return_image: Some(true),
        scenes: Some(json!(["0..2"])),
        frames_per_scene: Some(2),
        scenes_per_sheet: Some(2),
        align_mode: Some("estimate".to_string()),
    });
    assert_eq!(strip_res.is_error, Some(false), "{:?}", strip_res.content);
    assert!(dir.path().join(".j2v/qa-01.png").exists());
    assert!(dir.path().join(".j2v/qa-02.png").exists());
}

#[tokio::test]
async fn test_mcp_list_audio_tags_and_narrator_tokens_stripping() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("project.json");
    let proj = json!({
        "version": "1.0",
        "meta": { "title": "tags-test", "width": 640, "height": 360, "fps": 30 },
        "tts": {
            "defaultModel": "eleven:eleven_v3",
            "align": { "mode": "estimate" },
            "services": {
                "eleven": {
                    "kind": "elevenlabs",
                    "defaultModel": "eleven_v3",
                    "models": [{
                        "name": "eleven_v3",
                        "displayName": "Eleven v3",
                        "defaultVoice": "rachel",
                        "languages": ["en"],
                        "voices": [{ "id": "rachel", "name": "Rachel", "gender": "female", "languages": ["en"] }],
                        "audioTags": [
                            "laugh",
                            {
                                "tag": "whisper",
                                "category": "delivery",
                                "description": "Soft whispered speech",
                                "example": "[whisper] Watch closely."
                            }
                        ]
                    }]
                }
            }
        },
        "scenes": [{
            "id": "s1",
            "duration": "4s",
            "nodes": [
                {
                    "id": "vo",
                    "tag": "narrator",
                    "attrs": {
                        "text": "[whisper] Hello [laugh] world!",
                        "model": "eleven:eleven_v3",
                        "voice": "rachel"
                    }
                },
                {
                    "id": "cap",
                    "tag": "captions",
                    "attrs": { "audioId": "vo", "wordHighlight": true }
                }
            ]
        }]
    });
    std::fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let server = J2vMcpServer::new();
    let tags_res = server
        .list_audio_tags(rmcp::handler::server::wrapper::Parameters(
            ListAudioTagsParams {
                service: Some("eleven".to_string()),
                model: None,
                category: None,
                query: None,
                project_path: Some(proj_path.to_string_lossy().to_string()),
                include_disabled: None,
            },
        ))
        .await;
    assert_eq!(tags_res.is_error, Some(false));
    let tags_text = match &tags_res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("expected text"),
    };
    let tags_json: serde_json::Value = serde_json::from_str(tags_text).unwrap();
    assert_eq!(tags_json["modelCount"], 1);
    assert_eq!(tags_json["models"][0]["supportsAudioTags"], true);
    assert_eq!(tags_json["models"][0]["audioTagCount"], 2);

    // Inspect narrator tokens: tags are stripped from @word: tokens and spokenText is exposed.
    let tok_res = server
        .inspect_narrator_tokens(rmcp::handler::server::wrapper::Parameters(
            InspectNarratorTokensParams {
                project_id: None,
                project: None,
                project_path: Some(proj_path.to_string_lossy().to_string()),
                scene: None,
                narrator_id: Some("vo".to_string()),
            },
        ))
        .await;
    assert_eq!(tok_res.is_error, Some(false));
    let tok_text = match &tok_res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("expected text"),
    };
    let tok_json: serde_json::Value = serde_json::from_str(tok_text).unwrap();
    let narrator = &tok_json["narrators"][0];
    assert_eq!(narrator["spokenText"], "Hello world!");
    assert_eq!(narrator["audioTags"], json!(["[whisper]", "[laugh]"]));
    let words: Vec<&str> = narrator["tokens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["word"].as_str().unwrap())
        .collect();
    assert_eq!(words, vec!["Hello", "world!"]);
}

fn write_test_silent_wav(path: &std::path::Path, secs: f64) -> Vec<u8> {
    let sr = 48_000u32;
    let samples = (secs * sr as f64) as u32;
    let data_bytes = samples * 2;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    buf.resize(44 + data_bytes as usize, 0);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, &buf).unwrap();
    buf
}

#[tokio::test]
async fn test_mcp_render_video_preserves_word_align_sidecars() {
    let dir = tempfile::tempdir().unwrap();
    let tts_dir = dir.path().join("assets").join("tts");
    let wav_path = tts_dir.join("vo.wav");
    let wav_bytes = write_test_silent_wav(&wav_path, 1.0);

    let endpoint = "http://127.0.0.1:1/unused";
    let aligner_id = format!("http:{}", endpoint);
    let key = j2v_audio::align::key_for_audio(&aligner_id, "en", "hello world", &wav_bytes);
    let sidecar_file = j2v_audio::align::sidecar_path(&tts_dir, &key);
    j2v_audio::align::write_sidecar(
        &sidecar_file,
        &j2v_audio::WordsSidecar {
            version: j2v_audio::align::SIDECAR_VERSION,
            aligner: aligner_id,
            lang: "en".to_string(),
            text: "hello world".to_string(),
            words: vec![
                j2v_types::WordTiming {
                    text: "hello".to_string(),
                    start: 0.0,
                    end: 0.4,
                    score: 1.0,
                    estimated: false,
                },
                j2v_types::WordTiming {
                    text: "world".to_string(),
                    start: 0.4,
                    end: 0.8,
                    score: 1.0,
                    estimated: false,
                },
            ],
        },
    )
    .unwrap();
    let stale_sidecar = tts_dir.join("align").join("stale.words.json");
    std::fs::write(&stale_sidecar, "{}").unwrap();

    let proj_path = dir.path().join("project.json");
    let proj = json!({
        "version": "1.0",
        "meta": { "title": "p0-1-sidecar", "width": 160, "height": 120, "fps": 10 },
        "tts": {
            "align": { "mode": "auto", "endpoint": endpoint }
        },
        "scenes": [{
            "id": "s1",
            "duration": "1s",
            "nodes": [
                {
                    "id": "vo",
                    "tag": "narrator",
                    "attrs": { "src": "assets/tts/vo.wav", "text": "hello world", "lang": "en" }
                },
                {
                    "id": "cap",
                    "tag": "text",
                    "start": "vo@word:world",
                    "duration": "0.4s",
                    "attrs": { "text": "world" }
                }
            ]
        }]
    });
    std::fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let out_mp4 = dir.path().join("out.mp4");
    let res = handle_render_video(RenderVideoParams {
        project: None,
        project_path: Some(proj_path.to_string_lossy().to_string()),
        output_path: Some(out_mp4.to_string_lossy().to_string()),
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

    assert_eq!(res.is_error, Some(false), "render failed: {:?}", res.content);
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert!(
        sidecar_file.exists(),
        "active word-align sidecar {:?} must not be wiped during render",
        sidecar_file
    );
    assert!(
        !stale_sidecar.exists(),
        "unreferenced stale sidecar should still be pruned"
    );
    assert_eq!(val["ttsPrunedSidecars"], 1);
}

#[test]
fn test_mcp_render_video_skips_prune_when_tts_synthesis_fails() {
    let dir = tempfile::tempdir().unwrap();
    let tts_dir = dir.path().join("assets").join("tts");
    std::fs::create_dir_all(&tts_dir).unwrap();
    let pre_existing_wav = tts_dir.join("vo-hash_0123456789abcdef.wav");
    write_test_silent_wav(&pre_existing_wav, 0.25);

    let proj_path = dir.path().join("project.json");
    let proj = json!({
        "version": "1.0",
        "meta": { "title": "p2-2-prune-guard", "width": 160, "height": 120, "fps": 10 },
        "tts": {
            "defaultModel": "offline-test-tts:m1",
            "services": {
                "offline-test-tts": {
                    "kind": "openaiCompatible",
                    "baseUrl": "http://127.0.0.1:1/v1/audio/speech",
                    "apiKeyEnv": "J2V_NONEXISTENT_KEY_FOR_P2_2_TEST",
                    "models": [{
                        "name": "m1",
                        "defaultVoice": "v1",
                        "languages": ["en"]
                    }]
                }
            }
        },
        "scenes": [{
            "id": "s1",
            "duration": "0.5s",
            "nodes": [{
                "id": "vo",
                "tag": "narrator",
                "attrs": {
                    "text": "Needs synthesis that fails offline",
                    "model": "offline-test-tts:m1",
                    "voice": "v1"
                }
            }]
        }]
    });
    std::fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let out_mp4 = dir.path().join("out.mp4");
    let res = handle_render_video(RenderVideoParams {
        project: None,
        project_path: Some(proj_path.to_string_lossy().to_string()),
        output_path: Some(out_mp4.to_string_lossy().to_string()),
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

    assert_eq!(res.is_error, Some(false), "render failed: {:?}", res.content);
    let text = match &res.content[0] {
        rmcp::model::ContentBlock::Text(t) => &t.text,
        _ => panic!("Expected text content"),
    };
    let val: serde_json::Value = serde_json::from_str(text).unwrap();
    assert_eq!(val["success"], true);
    assert_eq!(val["ttsPrunedWavs"], 0);
    assert!(
        pre_existing_wav.exists(),
        "prune_unused_for_project must be skipped when synthesize_project fails"
    );
}

#[tokio::test]
async fn test_mcp_capture_strip_estimate_skips_tts_synthesis() {
    let dir = tempfile::tempdir().unwrap();
    let proj_path = dir.path().join("project.json");
    let proj = json!({
        "version": "1.0",
        "meta": { "title": "p2-1-offline-align", "width": 160, "height": 120, "fps": 10 },
        "tts": {
            "defaultModel": "sarvam:bulbul:v3",
            "services": {
                "sarvam": {
                    "kind": "sarvam",
                    "apiKeyEnv": "J2V_NONEXISTENT_KEY_FOR_P2_1_TEST",
                    "models": [{
                        "name": "bulbul:v3",
                        "defaultVoice": "shubh",
                        "languages": ["en"]
                    }]
                }
            }
        },
        "scenes": [{
            "id": "s1",
            "duration": "2s",
            "nodes": [
                {
                    "id": "vo",
                    "tag": "narrator",
                    "attrs": { "text": "Hello offline world", "voice": "shubh" }
                },
                {
                    "id": "cap",
                    "tag": "text",
                    "start": "vo@word:world",
                    "duration": "0.5s",
                    "attrs": { "text": "world" }
                }
            ]
        }]
    });
    std::fs::write(&proj_path, serde_json::to_string_pretty(&proj).unwrap()).unwrap();

    let resolved_input = resolve_project_input_with_align(
        None,
        Some(proj_path.to_str().unwrap()),
        Some("estimate"),
    )
    .expect("estimate alignMode must succeed offline without TTS synthesis");
    assert!(
        !dir.path().join("assets").join("tts").exists(),
        "estimate alignMode must not synthesize TTS into assets/tts"
    );
    assert!(
        !resolved_input.project.scenes[0].nodes[0].words.is_empty(),
        "estimate alignMode should populate estimated word timings"
    );
}



