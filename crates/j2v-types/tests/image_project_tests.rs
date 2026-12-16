use std::path::PathBuf;

use j2v_types::validator::ValidationSeverity;
use j2v_types::{
    bundle_project_value, bundle_project_value_with_provenance, is_image_project_value,
    load_image_project_file, parse_image_project_json_with_base_dir, validate_project_value,
    ImageItem, ImageMeta, ImageOutputFormat, ImageProject, ImageSampleSpec, ImageSpec, Node,
    ProjectParseError,
};
use serde_json::{json, Value};

fn temp_image_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "j2v_image_test_{}_{}_{}",
        name,
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn image_output_format_helpers_and_aliases() {
    assert_eq!(ImageOutputFormat::default(), ImageOutputFormat::Png);
    assert_eq!(ImageOutputFormat::Png.extension(), "png");
    assert_eq!(ImageOutputFormat::Jpeg.extension(), "jpg");
    assert_eq!(ImageOutputFormat::Webp.extension(), "webp");
    assert_eq!(ImageOutputFormat::Png.mime_type(), "image/png");
    assert_eq!(ImageOutputFormat::Jpeg.mime_type(), "image/jpeg");
    assert_eq!(ImageOutputFormat::Webp.mime_type(), "image/webp");

    let jpeg_alias: ImageOutputFormat =
        serde_json::from_str("\"jpg\"").expect("jpg alias parses");
    assert_eq!(jpeg_alias, ImageOutputFormat::Jpeg);
    assert_eq!(
        serde_json::to_string(&ImageOutputFormat::Jpeg).expect("serialize jpeg"),
        "\"jpeg\""
    );
    assert_eq!(
        serde_json::from_str::<ImageOutputFormat>("\"webp\"").expect("webp parses"),
        ImageOutputFormat::Webp
    );
    assert!(serde_json::from_str::<ImageOutputFormat>("\"gif\"").is_err());
}

#[test]
fn image_meta_defaults_and_overrides_roundtrip() {
    let defaults: ImageMeta = serde_json::from_value(json!({})).expect("empty meta defaults");
    assert_eq!(defaults.title, "j2v_image");
    assert_eq!(defaults.width, 1080);
    assert_eq!(defaults.height, 1080);
    assert_eq!(defaults.background, "#000000");
    assert_eq!(defaults.format, ImageOutputFormat::Png);
    assert_eq!(defaults.quality, 92);
    assert!((defaults.scale - 1.0).abs() < 1e-6);
    assert_eq!(defaults.root_font_size, None);
    assert_eq!(defaults.root_color, None);
    assert_eq!(defaults.author, None);
    assert_eq!(defaults.description, None);

    let overridden: ImageMeta = serde_json::from_value(json!({
        "title": "Launch Pack",
        "width": 1200,
        "height": 630,
        "background": "linear-gradient(90deg, #0f172a, #1e293b)",
        "format": "jpg",
        "quality": 88,
        "scale": 2.0,
        "rootFontSize": "18px",
        "rootColor": "#f8fafc",
        "author": "ThinTake.in",
        "description": "Created using J2V"
    }))
    .expect("overridden meta parses");
    assert_eq!(overridden.title, "Launch Pack");
    assert_eq!(overridden.width, 1200);
    assert_eq!(overridden.height, 630);
    assert_eq!(overridden.format, ImageOutputFormat::Jpeg);
    assert_eq!(overridden.quality, 88);
    assert!((overridden.scale - 2.0).abs() < 1e-6);
    assert_eq!(overridden.root_font_size, Some(18.0));
    assert!(overridden.root_color.is_some());
    assert_eq!(overridden.author.as_deref(), Some("ThinTake.in"));
    assert_eq!(overridden.description.as_deref(), Some("Created using J2V"));

    let project_val = json!({
        "version": "1.0",
        "meta": {
            "title": "Round Trip",
            "width": 1080,
            "height": 1080,
            "background": "#0f172a",
            "format": "webp",
            "quality": 90,
            "scale": 1.5,
            "rootFontSize": 16,
            "rootColor": "#ffffff"
        },
        "variables": { "accent": "#2563eb" },
        "styles": [".card { color: red; }"],
        "overlays": [{ "tag": "img", "id": "wm", "attrs": { "src": "wm.png" } }],
        "images": [
            {
                "id": "instagram-square",
                "width": 1080,
                "height": 1080,
                "format": "png",
                "quality": 92,
                "scale": 1.0,
                "includeOverlays": true,
                "nodes": [
                    { "tag": "h1", "id": "title", "content": "Hello", "style": { "color": "${accent}" } }
                ]
            },
            {
                "id": "og-banner",
                "width": 1200,
                "height": 630,
                "format": "jpg",
                "quality": 90,
                "scale": 2.0,
                "output": "og-banner@2x.jpg",
                "includeOverlays": false,
                "at": "1.2s",
                "duration": "4s",
                "fps": 30,
                "nodes": []
            }
        ]
    });
    let parsed: ImageProject =
        serde_json::from_value(project_val.clone()).expect("image project parses");
    assert_eq!(parsed.images.len(), 2);
    assert_eq!(parsed.images[1].format, Some(ImageOutputFormat::Jpeg));
    assert_eq!(parsed.images[1].output.as_deref(), Some("og-banner@2x.jpg"));
    assert_eq!(parsed.images[1].include_overlays, Some(false));
    assert_eq!(parsed.images[1].at.as_deref(), Some("1.2s"));

    let serialized = serde_json::to_value(&parsed).expect("serialize image project");
    let reparsed: ImageProject =
        serde_json::from_value(serialized).expect("reparse serialized image project");
    assert_eq!(reparsed, parsed);

    assert!(is_image_project_value(&json!({ "images": [] })));
    assert!(!is_image_project_value(&json!({ "scenes": [] })));
    assert!(!is_image_project_value(
        &json!({ "scenes": [], "images": [] })
    ));
    assert!(!is_image_project_value(&json!({})));
}

#[test]
fn image_item_detects_reference_and_inline_forms() {
    let raw = json!({
        "images": [
            { "$ref": "images/a.json", "id": "a", "width": 1200 },
            { "src": "images/b.json", "format": "webp", "includeOverlays": false },
            { "id": "inline", "nodes": [{ "tag": "p", "content": "hi" }] }
        ]
    });
    let raw_project: j2v_types::RawImageProject =
        serde_json::from_value(raw).expect("raw image project parses");
    assert_eq!(raw_project.images.len(), 3);
    match &raw_project.images[0] {
        ImageItem::Reference(r) => {
            assert_eq!(r.ref_path, "images/a.json");
            assert_eq!(r.id.as_deref(), Some("a"));
            assert_eq!(r.width, Some(1200));
        }
        other => panic!("expected reference, got {:?}", other),
    }
    match &raw_project.images[1] {
        ImageItem::Reference(r) => {
            assert_eq!(r.ref_path, "images/b.json");
            assert_eq!(r.format, Some(ImageOutputFormat::Webp));
            assert_eq!(r.include_overlays, Some(false));
        }
        other => panic!("expected reference, got {:?}", other),
    }
    match &raw_project.images[2] {
        ImageItem::Inline(spec) => {
            assert_eq!(spec.id, "inline");
            assert_eq!(spec.nodes.len(), 1);
        }
        other => panic!("expected inline, got {:?}", other),
    }
}

#[test]
fn image_refs_bundle_and_parse_with_provenance_and_traversal_rejection() {
    let dir = temp_image_dir("refs");
    std::fs::create_dir_all(dir.join("images")).expect("create images dir");
    std::fs::write(
        dir.join("images").join("slide-04.json"),
        r##"{
            "id": "slide-04",
            "width": 800,
            "nodes": [
                { "tag": "h1", "content": "Slide ${accent}" }
            ]
        }"##,
    )
    .expect("write referenced image");
    std::fs::write(
        dir.join("no-id.json"),
        r#"{"nodes": [{"tag": "div", "content": "no id in file"}]}"#,
    )
    .expect("write no-id image");

    let root_val = json!({
        "version": "1.0",
        "meta": { "title": "Pack ${accent}", "width": 1080, "height": 1080 },
        "variables": { "accent": "#ff0000" },
        "theme": { "colors": { "primary": "#2563EB" } },
        "images": [
            {
                "$ref": "images/slide-04.json",
                "height": 630,
                "format": "webp",
                "output": "slide-04.webp",
                "background": "${theme.primary}"
            },
            { "src": "no-id.json", "id": "from-ref" },
            { "id": "inline", "nodes": [{ "tag": "p", "content": "${accent}" }] }
        ]
    });

    let bundled = bundle_project_value(&root_val, &dir).expect("bundle images");
    assert!(bundled["images"][0].get("$ref").is_none());
    assert_eq!(bundled["images"][0]["id"], "slide-04");
    assert_eq!(bundled["images"][0]["height"], 630);
    assert_eq!(bundled["images"][0]["format"], "webp");
    assert_eq!(bundled["images"][1]["id"], "from-ref");

    let provenance = bundle_project_value_with_provenance(&root_val, &dir);
    assert!(provenance.issues.is_empty(), "{:?}", provenance.issues);
    assert_eq!(
        provenance.scene_sources,
        vec![
            Some("images/slide-04.json".to_string()),
            Some("no-id.json".to_string()),
            None
        ]
    );

    let parsed = parse_image_project_json_with_base_dir(
        &serde_json::to_string(&root_val).expect("serialize root"),
        &dir,
    )
    .expect("parse image project refs");
    assert_eq!(parsed.images.len(), 3);
    assert_eq!(parsed.images[0].id, "slide-04");
    assert_eq!(parsed.images[0].width, Some(800));
    assert_eq!(parsed.images[0].height, Some(630));
    assert_eq!(parsed.images[0].format, Some(ImageOutputFormat::Webp));
    assert_eq!(parsed.images[0].output.as_deref(), Some("slide-04.webp"));
    assert_eq!(parsed.images[0].background.as_deref(), Some("#2563EB"));
    assert_eq!(
        parsed.images[0].nodes[0].content.as_deref(),
        Some("Slide #ff0000")
    );
    assert_eq!(parsed.images[1].id, "from-ref");
    assert_eq!(parsed.images[1].nodes[0].content.as_deref(), Some("no id in file"));
    assert_eq!(parsed.images[2].nodes[0].content.as_deref(), Some("#ff0000"));
    assert_eq!(parsed.meta.title, "Pack #ff0000");

    std::fs::write(
        dir.join("project.json"),
        serde_json::to_string(&root_val).expect("serialize file"),
    )
    .expect("write project file");
    let loaded = load_image_project_file(dir.join("project.json")).expect("load image project");
    assert_eq!(loaded.images.len(), 3);
    assert_eq!(loaded.images[0].id, "slide-04");
    assert_eq!(loaded.images[0].background.as_deref(), Some("#2563EB"));

    // Traversal / absolute / Windows-prefix refs must be rejected everywhere.
    for bad in [
        "../secret.json",
        "images/../../secret.json",
        "/etc/passwd",
        "\\secret.json",
        "C:secret.json",
    ] {
        let bad_val = json!({
            "meta": { "title": "Bad", "width": 100, "height": 100 },
            "images": [{ "$ref": bad }]
        });
        assert!(
            bundle_project_value(&bad_val, &dir).is_err(),
            "bundle should reject {bad}"
        );
        let prov = bundle_project_value_with_provenance(&bad_val, &dir);
        assert!(!prov.issues.is_empty(), "provenance should flag {bad}");
        assert_eq!(prov.issues[0].path, "/images/0");
        let parse_result = parse_image_project_json_with_base_dir(
            &serde_json::to_string(&bad_val).expect("serialize bad"),
            &dir,
        );
        assert!(
            matches!(parse_result, Err(ProjectParseError::Reference(_))),
            "parse should reject {bad}"
        );
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn into_single_frame_projects_settled_stripping_at_preservation_mixed_dims_and_overlays() {
    let project_val = json!({
        "version": "1.0",
        "meta": {
            "title": "Launch Pack",
            "width": 1080,
            "height": 1080,
            "background": "#000000",
            "format": "png",
            "quality": 92,
            "scale": 1.0,
            "rootFontSize": 18,
            "rootColor": "#ffffff",
            "author": "ThinTake.in",
            "description": "Created using J2V"
        },
        "styles": [".card { color: #fff; }"],
        "overlays": [{
            "tag": "img",
            "id": "watermark",
            "attrs": { "src": "wm.png" },
            "start": "0s",
            "animationIn": { "preset": "fadeIn", "duration": "0.5s" }
        }],
        "images": [
            {
                "id": "settled",
                "background": "#0f172a",
                "format": "webp",
                "quality": 250,
                "scale": 5.0,
                "nodes": [{
                    "tag": "div",
                    "id": "card",
                    "start": "1s",
                    "end": "4s",
                    "duration": "3s",
                    "triggerBy": "vo@start",
                    "animationIn": { "preset": "zoomIn", "duration": "1s" },
                    "animationOut": { "preset": "fadeOut", "duration": "0.5s" },
                    "animations": [{
                        "duration": "1s",
                        "properties": { "opacity": { "from": 0, "to": 1 } }
                    }],
                    "children": [{
                        "tag": "span",
                        "id": "child",
                        "start": "0.5s",
                        "animationIn": { "preset": "fadeIn", "duration": "0.3s" },
                        "content": "Child"
                    }]
                }]
            },
            {
                "id": "motion",
                "width": 1200,
                "height": 630,
                "background": "#112233",
                "format": "jpeg",
                "quality": 80,
                "scale": 2.0,
                "output": "og-banner@2x.jpg",
                "includeOverlays": false,
                "at": "50%",
                "duration": "4s",
                "fps": 24,
                "nodes": [{
                    "tag": "div",
                    "id": "animated",
                    "start": "1s",
                    "animationIn": { "preset": "slideInLeft", "duration": "0.8s" },
                    "animations": [{
                        "duration": "1s",
                        "properties": { "opacity": { "from": 0, "to": 1 } }
                    }],
                    "onFrame": "state.value = 1;",
                    "frameExprs": { "content": "state.value" }
                }]
            },
            {
                "id": "at-defaults",
                "height": 1920,
                "at": "1.5s",
                "nodes": [{ "tag": "p", "content": "Skyscraper" }]
            },
            {
                "id": "settled-no-overlay",
                "includeOverlays": false,
                "at": null,
                "nodes": [{
                    "tag": "p",
                    "content": "No watermark",
                    "animationIn": { "preset": "fadeIn", "duration": "0.5s" }
                }]
            }
        ]
    });

    let mut parsed: ImageProject =
        serde_json::from_value(project_val).expect("image project parses");
    // `at: null` means omitted; emulate absent field explicitly.
    parsed.images[3].at = None;

    let jobs = parsed.into_single_frame_projects();
    assert_eq!(jobs.len(), 4);

    // Settled job: timing/animations stripped recursively, fps 1, 60s, clamped.
    let settled = &jobs[0];
    assert_eq!(settled.id, "settled");
    assert_eq!(settled.index, 0);
    assert_eq!(settled.format, ImageOutputFormat::Webp);
    assert_eq!(settled.quality, 100);
    assert!((settled.scale - 4.0).abs() < 1e-6);
    assert_eq!(settled.output_override, None);
    assert_eq!(settled.sample_at, ImageSampleSpec::Settled);
    assert_eq!(settled.project.meta.title, "Launch Pack");
    assert_eq!(settled.project.meta.width, 1080);
    assert_eq!(settled.project.meta.height, 1080);
    assert_eq!(settled.project.meta.fps, 1);
    assert_eq!(settled.project.meta.background, "#0f172a");
    assert_eq!(settled.project.meta.root_font_size, Some(18.0));
    assert!(settled.project.meta.root_color.is_some());
    assert_eq!(settled.project.meta.author.as_deref(), Some("ThinTake.in"));
    assert_eq!(
        settled.project.meta.description.as_deref(),
        Some("Created using J2V")
    );
    assert_eq!(settled.project.styles, vec![".card { color: #fff; }".to_string()]);
    assert_eq!(settled.project.audio, None);
    assert_eq!(settled.project.scenes.len(), 1);
    let scene = &settled.project.scenes[0];
    assert_eq!(scene.id, "settled");
    assert_eq!(scene.duration.as_deref(), Some("60s"));
    assert_eq!(scene.background.as_deref(), Some("#0f172a"));
    let root_node = &scene.nodes[0];
    assert!(root_node.start.is_none());
    assert!(root_node.end.is_none());
    assert!(root_node.duration.is_none());
    assert!(root_node.trigger_by.is_none());
    assert!(root_node.animation_in.is_none());
    assert!(root_node.animation_out.is_none());
    assert!(root_node.animations.is_empty());
    let child = &root_node.children[0];
    assert!(child.start.is_none());
    assert!(child.animation_in.is_none());
    assert_eq!(child.content.as_deref(), Some("Child"));
    assert_eq!(settled.project.overlays.len(), 1);
    assert!(settled.project.overlays[0].start.is_none());
    assert!(settled.project.overlays[0].animation_in.is_none());

    // At-mode job: timing/animations/onFrame preserved, overlays opted out.
    let motion = &jobs[1];
    assert_eq!(motion.id, "motion");
    assert_eq!(motion.index, 1);
    assert_eq!(motion.format, ImageOutputFormat::Jpeg);
    assert_eq!(motion.quality, 80);
    assert!((motion.scale - 2.0).abs() < 1e-6);
    assert_eq!(motion.output_override.as_deref(), Some("og-banner@2x.jpg"));
    assert_eq!(
        motion.sample_at,
        ImageSampleSpec::At {
            selector: "50%".to_string(),
            fps: 24,
            duration_secs_hint: Some(4.0)
        }
    );
    assert_eq!(motion.project.meta.width, 1200);
    assert_eq!(motion.project.meta.height, 630);
    assert_eq!(motion.project.meta.fps, 24);
    assert_eq!(motion.project.meta.background, "#112233");
    let motion_scene = &motion.project.scenes[0];
    assert_eq!(motion_scene.duration.as_deref(), Some("4s"));
    assert_eq!(motion_scene.background.as_deref(), Some("#112233"));
    let animated = &motion_scene.nodes[0];
    assert_eq!(animated.start.as_deref(), Some("1s"));
    assert!(animated.animation_in.is_some());
    assert_eq!(animated.animations.len(), 1);
    assert_eq!(animated.on_frame.as_deref(), Some("state.value = 1;"));
    assert_eq!(
        animated.frame_exprs.get("content").map(String::as_str),
        Some("state.value")
    );
    assert!(motion.project.overlays.is_empty());

    // At-mode defaults: fps 30, duration "5s", overlays included and preserved.
    let at_defaults = &jobs[2];
    assert_eq!(at_defaults.project.meta.width, 1080);
    assert_eq!(at_defaults.project.meta.height, 1920);
    assert_eq!(at_defaults.project.meta.fps, 30);
    assert_eq!(
        at_defaults.sample_at,
        ImageSampleSpec::At {
            selector: "1.5s".to_string(),
            fps: 30,
            duration_secs_hint: Some(5.0)
        }
    );
    assert_eq!(
        at_defaults.project.scenes[0].duration.as_deref(),
        Some("5s")
    );
    assert_eq!(at_defaults.project.overlays.len(), 1);
    assert!(at_defaults.project.overlays[0].animation_in.is_some());
    assert_eq!(at_defaults.project.overlays[0].start.as_deref(), Some("0s"));

    // Settled + includeOverlays false omits overlays and strips animation.
    let settled_no_overlay = &jobs[3];
    assert_eq!(settled_no_overlay.id, "settled-no-overlay");
    assert!(settled_no_overlay.project.overlays.is_empty());
    assert!(settled_no_overlay.project.scenes[0].nodes[0]
        .animation_in
        .is_none());
    assert_eq!(settled_no_overlay.sample_at, ImageSampleSpec::Settled);
}

fn valid_image_project_json() -> Value {
    json!({
        "version": "1.0",
        "meta": {
            "title": "Valid Images",
            "width": 1080,
            "height": 1080,
            "background": "#0f172a",
            "format": "png",
            "quality": 92,
            "scale": 1.0
        },
        "variables": { "accent": "#2563eb" },
        "styles": [".card { color: red; }"],
        "overlays": [
            { "tag": "img", "id": "watermark", "attrs": { "src": "watermark.png" } }
        ],
        "images": [
            {
                "id": "square",
                "width": 1080,
                "height": 1080,
                "nodes": [
                    {
                        "tag": "div",
                        "id": "card",
                        "style": { "padding": "32px", "background": "${accent}" },
                        "children": [
                            { "tag": "h1", "content": "Hello Images" }
                        ]
                    }
                ]
            },
            {
                "id": "banner",
                "width": 1200,
                "height": 630,
                "format": "webp",
                "quality": 90,
                "scale": 2.0,
                "output": "banner@2x.webp",
                "nodes": [
                    { "tag": "p", "content": "Banner" }
                ]
            }
        ]
    })
}

#[test]
fn static_validator_clean_image_project_and_summary() {
    let report = validate_project_value(&valid_image_project_json());
    assert!(report.success, "errors: {:?}", report.errors);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(
        report.warnings.is_empty(),
        "expected 0 warnings, got {:?}",
        report.warnings
    );
    assert_eq!(report.summary.title, "Valid Images");
    assert_eq!(report.summary.scenes, 2);
    assert_eq!(report.summary.resolution, "1080x1080");
    assert!(report.summary.fps == 0 || report.summary.fps == 1);
    assert_eq!(report.summary.audio_tracks, 0);
}

#[test]
fn static_validator_rejects_both_scenes_and_images() {
    let project = json!({
        "meta": { "title": "Conflict", "width": 1080, "height": 1080 },
        "scenes": [{ "id": "s", "nodes": [] }],
        "images": [{ "id": "img", "nodes": [] }]
    });
    let report = validate_project_value(&project);
    assert!(!report.success);
    let conflict = report
        .errors
        .iter()
        .find(|e| e.path == "/" && e.message.contains("mutually exclusive"))
        .expect("mutual exclusion error at /");
    assert_eq!(conflict.severity, ValidationSeverity::Error);
    assert!(conflict.message.contains("scenes"));
    assert!(conflict.message.contains("images"));
}

#[test]
fn static_validator_catches_ids_formats_quality_scale_output_and_at() {
    let duplicate = json!({
        "meta": { "title": "Dup", "width": 1080, "height": 1080 },
        "images": [
            { "id": "same", "nodes": [] },
            { "id": "same", "nodes": [] },
            { "id": "   ", "nodes": [] },
            { "nodes": [] }
        ]
    });
    let report = validate_project_value(&duplicate);
    assert!(!report.success);
    assert!(report
        .errors
        .iter()
        .any(|e| e.path == "/images/1/id" && e.message.contains("Duplicate image ID 'same'")));
    assert!(report
        .errors
        .iter()
        .any(|e| e.path == "/images/2/id" && e.message.contains("must not be empty")));
    assert!(report
        .errors
        .iter()
        .any(|e| e.path == "/images/3/id" && e.message.contains("Missing required property 'id'")));

    let bad_fields = json!({
        "meta": {
            "title": "Bad Meta",
            "width": 0,
            "height": -5,
            "background": "not-a-color",
            "format": "gif",
            "quality": 0,
            "scale": 9.0
        },
        "audio": { "src": "bgm.mp3" },
        "images": [{
            "id": "bad",
            "width": 0,
            "height": "tall",
            "background": "nope",
            "format": "bmp",
            "quality": 101,
            "scale": 0.05,
            "output": "../escape.png",
            "at": "banana",
            "fps": 0,
            "nodes": []
        }, {
            "id": "bad-output-abs",
            "output": "/tmp/evil.png",
            "nodes": []
        }, {
            "id": "bad-output-win",
            "output": "C:evil.png",
            "nodes": []
        }]
    });
    let report = validate_project_value(&bad_fields);
    assert!(!report.success);
    for path in [
        "/meta/width",
        "/meta/height",
        "/meta/background",
        "/meta/format",
        "/meta/quality",
        "/meta/scale",
        "/images/0/width",
        "/images/0/height",
        "/images/0/background",
        "/images/0/format",
        "/images/0/quality",
        "/images/0/scale",
        "/images/0/output",
        "/images/0/at",
        "/images/0/fps",
        "/images/1/output",
        "/images/2/output",
    ] {
        assert!(
            report.errors.iter().any(|e| e.path == path),
            "missing error at {path}; got {:?}",
            report
                .errors
                .iter()
                .map(|e| (e.path.as_str(), e.message.as_str()))
                .collect::<Vec<_>>()
        );
    }
    assert!(report
        .warnings
        .iter()
        .any(|w| w.path == "/audio" && w.severity == ValidationSeverity::Warning));
}

#[test]
fn static_validator_warns_on_video_only_tags_and_timing_without_at() {
    let project = json!({
        "meta": { "title": "Warnings", "width": 1080, "height": 1080 },
        "images": [
            {
                "id": "settled",
                "nodes": [
                    {
                        "tag": "narrator",
                        "id": "vo",
                        "attrs": { "text": "Hello world" },
                        "content": "Hello world"
                    },
                    {
                        "tag": "div",
                        "id": "card",
                        "content": "Card",
                        "animationIn": { "preset": "fadeIn", "duration": "0.5s" },
                        "start": "0.2s",
                        "children": [{
                            "tag": "p",
                            "content": "Nested",
                            "animationOut": { "preset": "fadeOut", "duration": "0.5s" }
                        }]
                    }
                ]
            },
            {
                "id": "frozen",
                "at": "1.5s",
                "nodes": [
                    {
                        "tag": "narrator",
                        "id": "vo2",
                        "attrs": { "text": "Hello again" },
                        "content": "Hello again",
                        "animationIn": { "preset": "fadeIn", "duration": "0.5s" }
                    }
                ]
            }
        ]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "warnings only; errors: {:?}", report.errors);
    assert!(report
        .warnings
        .iter()
        .any(|w| w.path == "/images/0/nodes/0/tag" && w.message.contains("narrator")));
    assert!(report
        .warnings
        .iter()
        .any(|w| w.path == "/images/0/nodes/1/animationIn"));
    assert!(report
        .warnings
        .iter()
        .any(|w| w.path == "/images/0/nodes/1/start"));
    assert!(report
        .warnings
        .iter()
        .any(|w| w.path == "/images/0/nodes/1/children/0/animationOut"));
    // `at` mode preserves animation/timeline props and does not emit the
    // settled-mode vibration warnings for the narrator node.
    assert!(!report
        .warnings
        .iter()
        .any(|w| w.path == "/images/1/nodes/0/tag" && w.message.contains("Video-only tag")));
    assert!(!report
        .warnings
        .iter()
        .any(|w| w.path == "/images/1/nodes/0/animationIn"));
}

#[test]
fn static_validator_validates_nodes_and_warns_video_only_root_keys() {
    let project = json!({
        "meta": { "title": "Bad Node", "width": 1080, "height": 1080 },
        "tts": {},
        "images": [{
            "id": "broken",
            "nodes": [
                { "tag": "img", "id": "hero" },
                { "tag": "h1", "style": { "font-size": "20px" }, "content": "Wrong prop" }
            ]
        }]
    });
    let report = validate_project_value(&project);
    assert!(!report.success);
    assert!(report
        .errors
        .iter()
        .any(|e| e.path == "/images/0/nodes/0/attrs"));
    assert!(report
        .errors
        .iter()
        .any(|e| e.path == "/images/0/nodes/1/style/font-size"));
    assert!(report
        .warnings
        .iter()
        .any(|w| w.path == "/tts" && w.message.contains("video-only")));
}

#[test]
fn image_project_file_validation_annotates_referenced_image_provenance() {
    let dir = temp_image_dir("validator_prov");
    std::fs::write(
        dir.join("broken-image.json"),
        r#"{"id": "broken", "nodes": [{"tag": "img", "id": "hero"}]}"#,
    )
    .expect("write broken image");
    std::fs::write(
        dir.join("project.json"),
        r#"{
            "meta": {"title": "Modular Images", "width": 1080, "height": 1080},
            "images": [{"$ref": "broken-image.json"}]
        }"#,
    )
    .expect("write project");
    let report =
        j2v_types::validate_project_file(dir.join("project.json")).expect("validate image project");
    assert!(!report.success);
    let err = report
        .errors
        .iter()
        .find(|e| e.path == "/images/0/nodes/0/attrs")
        .expect("expected missing src error");
    assert_eq!(err.file.as_deref(), Some("broken-image.json"));
    assert_eq!(err.scene_index, Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn schema_spec_exposes_image_project_section_and_summary() {
    let image_spec = j2v_types::get_project_spec(Some("image"));
    let image_project = image_spec
        .get("imageProject")
        .expect("imageProject section present");
    assert!(image_project.get("meta").is_some());
    assert!(image_project.get("images").is_some());
    assert!(image_project.get("settledVsAt").is_some());
    assert!(image_spec.get("projectStructure").is_none());

    let all = j2v_types::get_project_spec(None);
    assert!(all.get("imageProject").is_some());
    assert!(all.get("projectStructure").is_some());
}

#[test]
fn node_type_is_unchanged_for_image_nodes() {
    // Simple compile-time/sanity check that nodes in image specs use the same
    // Node type as video scenes.
    let spec: ImageSpec = serde_json::from_value(json!({
        "id": "n",
        "nodes": [{ "tag": "div", "content": "x" }]
    }))
    .expect("spec parses");
    let node: &Node = &spec.nodes[0];
    assert_eq!(node.tag, "div");
}

#[test]
fn bundled_social_kit_images_example_validates_cleanly() {
    let example_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/social-kit-images.json");
    let report = j2v_types::validate_project_file(&example_path)
        .expect("validate examples/social-kit-images.json");
    assert!(
        report.success,
        "examples/social-kit-images.json errors: {:?}",
        report.errors
    );
    let non_template_warnings: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| !w.message.contains("Unknown node tag 'bento-card'"))
        .collect();
    assert!(
        non_template_warnings.is_empty(),
        "examples/social-kit-images.json unexpected warnings: {:?}",
        non_template_warnings
    );
    assert_eq!(report.summary.scenes, 3);
}
