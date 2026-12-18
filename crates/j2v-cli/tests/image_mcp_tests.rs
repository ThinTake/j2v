use j2v_cli::mcp::handlers::{
    handle_get_project_schema, handle_render_images, handle_validate_project,
};
use j2v_cli::mcp::server::J2vMcpServer;
use j2v_cli::mcp::types::{GetProjectSchemaParams, RenderImagesParams, ValidateProjectParams};
use rmcp::model::ContentBlock;
use rmcp::ServerHandler;
use serde_json::json;
use std::fs;

fn scratch_dir() -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".j2v");
    fs::create_dir_all(&root).unwrap();
    tempfile::Builder::new()
        .prefix("image-mcp-test-")
        .tempdir_in(root)
        .unwrap()
}

fn mcp_text(res: &rmcp::model::CallToolResult) -> serde_json::Value {
    assert_eq!(res.is_error, Some(false), "unexpected error: {:?}", res.content);
    match &res.content[0] {
        ContentBlock::Text(t) => serde_json::from_str(&t.text).unwrap(),
        _ => panic!("Expected text content block"),
    }
}

fn mcp_error_text(res: &rmcp::model::CallToolResult) -> String {
    assert_eq!(res.is_error, Some(true), "expected error: {:?}", res.content);
    match &res.content[0] {
        ContentBlock::Text(t) => t.text.clone(),
        _ => panic!("Expected text content block"),
    }
}

fn sample_images_project() -> serde_json::Value {
    json!({
        "version": "1.0",
        "meta": {
            "title": "Image MCP Test",
            "width": 160,
            "height": 120,
            "background": "#0f172a",
            "format": "png"
        },
        "images": [
            {
                "id": "hero",
                "nodes": [
                    {
                        "tag": "text",
                        "attrs": { "text": "Hello" },
                        "style": {
                            "color": "#ffffff",
                            "fontSize": "20px",
                            "left": "10px",
                            "top": "10px"
                        }
                    }
                ]
            },
            {
                "id": "banner",
                "width": 120,
                "height": 60,
                "format": "webp",
                "quality": 80,
                "nodes": []
            }
        ]
    })
}

fn params_inline(project: serde_json::Value, output: Option<&str>) -> RenderImagesParams {
    RenderImagesParams {
        project_path: None,
        project_json: Some(project),
        output: output.map(str::to_string),
        only: None,
        format: None,
        quality: None,
        scale: None,
        width: None,
        inspect_overlay: None,
        include_images: None,
    }
}

#[test]
fn handle_render_images_inline_writes_outputs_and_metadata() {
    let dir = scratch_dir();
    let out_dir = dir.path().join("renders");
    let res = handle_render_images(params_inline(
        sample_images_project(),
        Some(&out_dir.to_string_lossy()),
    ));
    let payload = mcp_text(&res);
    assert_eq!(payload["success"], true);
    assert_eq!(payload["count"], 2);
    assert!(payload["outputDir"].as_str().is_some());
    let images = payload["images"].as_array().unwrap();
    assert_eq!(images.len(), 2);
    assert_eq!(images[0]["id"], "hero");
    assert_eq!(images[0]["index"], 0);
    assert_eq!(images[0]["width"], 160);
    assert_eq!(images[0]["height"], 120);
    assert_eq!(images[0]["logicalWidth"], 160);
    assert_eq!(images[0]["logicalHeight"], 120);
    assert_eq!(images[0]["scale"], 1.0);
    assert_eq!(images[0]["format"], "png");
    assert!(images[0]["bytes"].as_u64().unwrap() > 0);
    assert!(images[0]["renderTimeMs"].as_f64().unwrap() >= 0.0);
    assert!(payload["warnings"].is_array());
    let p0 = images[0]["outputPath"].as_str().unwrap();
    assert!(std::path::Path::new(p0).is_file());
    let p1 = images[1]["outputPath"].as_str().unwrap();
    assert!(std::path::Path::new(p1).is_file());
    assert_eq!(images[1]["format"], "webp");
    assert_eq!(images[1]["width"], 120);
    assert_eq!(images[1]["height"], 60);

    let image_blocks = res
        .content
        .iter()
        .filter(|c| matches!(c, ContentBlock::Image { .. }))
        .count();
    assert_eq!(image_blocks, 2, "default includeImages keeps <=4 previews");
}

#[test]
fn handle_render_images_from_file_with_only_and_inferred_file_format() {
    let dir = scratch_dir();
    let project_file = dir.path().join("project.json");
    fs::write(
        &project_file,
        serde_json::to_string_pretty(&sample_images_project()).unwrap(),
    )
    .unwrap();
    let out_file = dir.path().join("hero-single.jpg");
    let res = handle_render_images(RenderImagesParams {
        project_path: Some(project_file.to_string_lossy().to_string()),
        project_json: None,
        output: Some(out_file.to_string_lossy().to_string()),
        only: Some(vec!["hero".to_string()]),
        format: None,
        quality: Some(85),
        scale: None,
        width: None,
        inspect_overlay: None,
        include_images: Some(true),
    });
    let payload = mcp_text(&res);
    assert_eq!(payload["success"], true);
    assert_eq!(payload["count"], 1);
    let images = payload["images"].as_array().unwrap();
    assert_eq!(images.len(), 1);
    assert_eq!(images[0]["id"], "hero");
    assert_eq!(images[0]["format"], "jpeg");
    assert_eq!(images[0]["outputPath"].as_str().unwrap(), out_file.to_string_lossy());
    assert!(out_file.is_file());
    let bytes = fs::read(&out_file).unwrap();
    assert!(bytes.len() > 2);
    assert_eq!(&bytes[..2], &[0xFF, 0xD8], "jpeg magic bytes from .jpg output");
    match &res.content[1] {
        ContentBlock::Image(img) => assert_eq!(img.mime_type, "image/jpeg"),
        _ => panic!("expected inline JPEG preview"),
    }
}

#[test]
fn handle_render_images_include_images_defaults_off_above_four() {
    let images: Vec<serde_json::Value> = (0..5)
        .map(|i| json!({ "id": format!("img-{i}"), "nodes": [] }))
        .collect();
    let project = json!({
        "version": "1.0",
        "meta": { "width": 32, "height": 32, "background": "#111111" },
        "images": images
    });
    let dir = scratch_dir();
    let out_dir = dir.path().join("many");
    let res = handle_render_images(params_inline(
        project.clone(),
        Some(&out_dir.to_string_lossy()),
    ));
    let payload = mcp_text(&res);
    assert_eq!(payload["count"], 5);
    let image_blocks = res
        .content
        .iter()
        .filter(|c| matches!(c, ContentBlock::Image { .. }))
        .count();
    assert_eq!(image_blocks, 0, ">4 images must not include previews by default");

    // Explicit includeImages: false suppresses previews even for small batches.
    let res_off = handle_render_images(RenderImagesParams {
        include_images: Some(false),
        ..params_inline(sample_images_project(), Some(&dir.path().join("off").to_string_lossy()))
    });
    let _ = mcp_text(&res_off);
    assert!(!res_off
        .content
        .iter()
        .any(|c| matches!(c, ContentBlock::Image { .. })));
}

#[test]
fn handle_render_images_rejects_path_traversal_and_bad_sources() {
    let dir = scratch_dir();
    let out_dir = dir.path().join("renders");
    let escaped = dir.path().join("escape.png");
    let evil = json!({
        "version": "1.0",
        "meta": { "width": 64, "height": 64, "background": "#000000" },
        "images": [
            { "id": "evil", "output": "../escape.png", "nodes": [] }
        ]
    });
    let res = handle_render_images(params_inline(
        evil,
        Some(&out_dir.to_string_lossy()),
    ));
    let err = mcp_error_text(&res);
    let parsed: serde_json::Value = serde_json::from_str(&err).unwrap();
    assert!(parsed.get("validation").is_some(), "structured validation errors expected: {err}");
    assert!(!escaped.exists(), "traversal output must never be written");

    // Absolute / Windows-prefixed output overrides are rejected too.
    for bad_output in ["/tmp/j2v-evil.png", "C:\\j2v-evil.png"] {
        let evil = json!({
            "version": "1.0",
            "meta": { "width": 64, "height": 64, "background": "#000000" },
            "images": [
                { "id": "evil", "output": bad_output, "nodes": [] }
            ]
        });
        let res = handle_render_images(params_inline(evil, Some(&dir.path().join("r2").to_string_lossy())));
        assert_eq!(res.is_error, Some(true), "expected rejection for {bad_output}");
    }

    // Both or neither source is rejected cleanly.
    let both = RenderImagesParams {
        project_path: Some("a.json".to_string()),
        project_json: Some(sample_images_project()),
        output: None,
        only: None,
        format: None,
        quality: None,
        scale: None,
        width: None,
        inspect_overlay: None,
        include_images: None,
    };
    let err_both = mcp_error_text(&handle_render_images(both));
    assert!(err_both.contains("not both"), "unexpected: {err_both}");
    let neither = RenderImagesParams {
        project_path: None,
        project_json: None,
        output: None,
        only: None,
        format: None,
        quality: None,
        scale: None,
        width: None,
        inspect_overlay: None,
        include_images: None,
    };
    let err_neither = mcp_error_text(&handle_render_images(neither));
    assert!(err_neither.contains("Provide either"), "unexpected: {err_neither}");
}

#[test]
fn handle_validate_project_autodetects_images_projects() {
    let ok = handle_validate_project(ValidateProjectParams {
        project_id: None,
        project: Some(sample_images_project()),
        project_path: None,
        align_mode: None,
        scenes: None,
    });
    let val = mcp_text(&ok);
    assert_eq!(val["success"], true);
    assert_eq!(val["summary"]["scenes"], 2);
    assert_eq!(val["errors"].as_array().unwrap().len(), 0);

    let both = json!({
        "version": "1.0",
        "meta": { "width": 64, "height": 64, "background": "#000000", "fps": 30 },
        "images": [{ "id": "card", "nodes": [] }],
        "scenes": [{ "id": "s1", "duration": "1s", "nodes": [] }]
    });
    let bad = handle_validate_project(ValidateProjectParams {
        project_id: None,
        project: Some(both),
        project_path: None,
        align_mode: None,
        scenes: None,
    });
    let bad_text = mcp_error_text(&bad);
    let bad_val: serde_json::Value = serde_json::from_str(&bad_text).unwrap();
    assert_eq!(bad_val["success"], false);
    assert!(
        bad_val["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["message"].as_str().unwrap_or("").contains("mutually exclusive")),
        "expected mutual exclusion error: {bad_text}"
    );
}

#[test]
fn handle_get_project_schema_supports_image_section() {
    let res = handle_get_project_schema(GetProjectSchemaParams {
        section: Some("image".to_string()),
    });
    let val = mcp_text(&res);
    assert!(val.get("imageProject").is_some());
    assert!(val["imageProject"].get("images").is_some());
    assert!(val.get("projectStructure").is_none());
}

#[test]
fn render_images_tool_schema_is_sanitized_for_mcp_clients() {
    let server = J2vMcpServer::new();
    let tool = server
        .get_tool("render_images")
        .expect("render_images should be registered");
    assert_eq!(tool.name, "render_images");
    let sanitized = j2v_cli::mcp::schema::sanitize_tools(vec![tool.clone()]);
    let schema_val = serde_json::Value::Object((*sanitized[0].input_schema).clone());
    let props = schema_val["properties"].as_object().expect("schema properties");
    for field in [
        "projectPath",
        "projectJson",
        "output",
        "only",
        "format",
        "quality",
        "scale",
        "width",
        "inspectOverlay",
        "includeImages",
    ] {
        let prop = props
            .get(field)
            .unwrap_or_else(|| panic!("render_images schema missing '{field}'"));
        if let Some(type_val) = prop.get("type") {
            assert!(
                !type_val.is_array(),
                "property '{field}' must not use array type: {prop:?}"
            );
        }
        let has_validation = prop.get("type").is_some()
            || prop.get("anyOf").is_some()
            || prop.get("oneOf").is_some()
            || prop.get("allOf").is_some()
            || prop.get("$ref").is_some()
            || prop.get("enum").is_some()
            || prop.get("const").is_some();
        assert!(
            has_validation,
            "property '{field}' carries no validation keywords: {prop:?}"
        );
    }
}

#[test]
fn handle_render_images_rejects_bad_shader() {
    let dir = scratch_dir();
    let out_dir = dir.path().join("renders");
    let bad_proj = json!({
        "version": "1.0",
        "meta": {
            "title": "Bad Shader Image Test",
            "width": 160,
            "height": 120,
            "format": "png"
        },
        "images": [{
            "id": "broken",
            "nodes": [{
                "id": "bad-fx",
                "tag": "shader",
                "attrs": {
                    "glsl": "void mainImage(out vec4 fragColor, in vec2 fragCoord) { float x = fragCoord; fragColor = vec4(x); }"
                }
            }]
        }]
    });
    let res = handle_render_images(params_inline(
        bad_proj,
        Some(&out_dir.to_string_lossy()),
    ));
    let err = mcp_error_text(&res);
    assert!(
        err.contains("Shader") || err.contains("shader"),
        "expected shader error, got: {err}"
    );
    assert!(!out_dir.join("broken.png").exists());
}
