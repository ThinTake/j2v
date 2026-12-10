use j2v_cli::mcp::handlers::handle_preview_svg;
use j2v_cli::mcp::server::J2vMcpServer;
use j2v_cli::mcp::types::PreviewSvgParams;
use rmcp::model::ContentBlock;
use rmcp::ServerHandler;
use serde_json::Value;
use std::fs;

const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#f43f5e"/></svg>"##;

fn scratch_dir() -> tempfile::TempDir {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(".j2v");
    fs::create_dir_all(&root).unwrap();
    tempfile::Builder::new()
        .prefix("svg-mcp-test-")
        .tempdir_in(root)
        .unwrap()
}

#[test]
fn preview_svg_returns_metadata_and_image_block() {
    let dir = scratch_dir();
    let output = dir.path().join("inline.png");
    let result = handle_preview_svg(PreviewSvgParams {
        project_id: None,
        svg: Some(SVG.to_string()),
        svg_path: None,
        output_path: Some(output.to_string_lossy().to_string()),
        width: Some(80),
        height: None,
        background: None,
        time: None,
        return_image: None,
    });
    assert_eq!(result.is_error, Some(false));
    assert_eq!(result.content.len(), 2);
    let text = match &result.content[0] {
        ContentBlock::Text(text) => &text.text,
        _ => panic!("expected metadata text"),
    };
    let payload: Value = serde_json::from_str(text).unwrap();
    assert_eq!(payload["width"], 80);
    assert_eq!(payload["height"], 40);
    match &result.content[1] {
        ContentBlock::Image(image) => {
            assert_eq!(image.mime_type, "image/png");
            assert!(!image.data.is_empty());
        }
        _ => panic!("expected PNG image content"),
    }
    assert!(output.is_file());
}

#[test]
fn preview_svg_accepts_file_and_can_omit_image() {
    let dir = scratch_dir();
    let input = dir.path().join("file.svg");
    let output = dir.path().join("file.png");
    fs::write(&input, SVG).unwrap();
    let result = handle_preview_svg(PreviewSvgParams {
        project_id: None,
        svg: None,
        svg_path: Some(input.to_string_lossy().to_string()),
        output_path: Some(output.to_string_lossy().to_string()),
        width: None,
        height: Some(10),
        background: Some("#ffffff".to_string()),
        time: None,
        return_image: Some(false),
    });
    assert_eq!(result.is_error, Some(false));
    assert_eq!(result.content.len(), 1);
    assert!(output.is_file());
}

#[test]
fn preview_svg_rejects_both_or_neither_source() {
    for params in [
        PreviewSvgParams {
            project_id: None,
            svg: Some(SVG.to_string()),
            svg_path: Some("unused.svg".to_string()),
            output_path: None,
            width: None,
            height: None,
            background: None,
            time: None,
            return_image: None,
        },
        PreviewSvgParams {
            project_id: None,
            svg: None,
            svg_path: None,
            output_path: None,
            width: None,
            height: None,
            background: None,
            time: None,
            return_image: None,
        },
    ] {
        let result = handle_preview_svg(params);
        assert_eq!(result.is_error, Some(true));
    }
}

#[test]
fn preview_svg_accepts_snake_case_aliases() {
    let params: PreviewSvgParams = serde_json::from_value(serde_json::json!({
        "svg_path": "diagram.svg",
        "output_path": "preview.png",
        "time": 1.75,
        "return_image": false
    }))
    .unwrap();
    assert_eq!(params.svg_path.as_deref(), Some("diagram.svg"));
    assert_eq!(params.output_path.as_deref(), Some("preview.png"));
    assert_eq!(params.time, Some(1.75));
    assert_eq!(params.return_image, Some(false));
}

#[test]
fn preview_svg_samples_smil_at_requested_time() {
    let dir = scratch_dir();
    let out0 = dir.path().join("smil-t0.png");
    let out2 = dir.path().join("smil-t2.png");
    let anim_svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
        <rect x="0" y="0" width="20" height="20" fill="#ff0000">
            <animate attributeName="x" from="0" to="20" dur="2s" fill="freeze"/>
        </rect>
    </svg>"##;

    for (time, out) in [(Some(0.0), &out0), (Some(2.0), &out2)] {
        let res = handle_preview_svg(PreviewSvgParams {
            project_id: None,
            svg: Some(anim_svg.to_string()),
            svg_path: None,
            output_path: Some(out.to_string_lossy().to_string()),
            width: None,
            height: None,
            background: None,
            time,
            return_image: Some(false),
        });
        assert_eq!(res.is_error, Some(false));
    }

    let img0 = image::open(&out0).unwrap().to_rgba8();
    let img2 = image::open(&out2).unwrap().to_rgba8();
    assert_eq!(img0.get_pixel(5, 10).0, [255, 0, 0, 255]);
    assert_eq!(img0.get_pixel(30, 10).0, [0, 0, 0, 0]);
    assert_eq!(img2.get_pixel(5, 10).0, [0, 0, 0, 0]);
    assert_eq!(img2.get_pixel(30, 10).0, [255, 0, 0, 255]);
}

#[test]
fn preview_svg_is_registered_without_file_tools() {
    let server = J2vMcpServer::new();
    let tool = server
        .get_tool("preview_svg")
        .expect("preview_svg registered");
    assert_eq!(tool.name, "preview_svg");
}
