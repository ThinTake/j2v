use j2v_types::validator::{validate_project_value, ValidationSeverity};
use serde_json::json;

#[test]
fn test_valid_project() {
    let project = json!({
        "meta": {
            "title": "Valid Video",
            "width": 1920,
            "height": 1080,
            "fps": 30
        },
        "scenes": [
            {
                "id": "scene-1",
                "duration": "5s",
                "nodes": [
                    {
                        "tag": "h1",
                        "id": "title",
                        "content": "Hello World",
                        "style": {
                            "fontSize": 48,
                            "color": "#ffffff"
                        }
                    },
                    {
                        "tag": "p",
                        "id": "subtitle",
                        "content": "Subtitle text",
                        "start": "title@end + 0.5s",
                        "duration": "3s"
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
    assert_eq!(report.summary.scenes, 1);
    assert_eq!(report.summary.resolution, "1920x1080");
    assert_eq!(report.errors.len(), 0);
}

#[test]
fn test_misplaced_attribute_at_node_root() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "video",
                        "src": "assets/intro.mp4" // Misplaced! Should be in attrs.src
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    let misplaced = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/0/src");
    assert!(misplaced.is_some());
    assert!(misplaced.unwrap().suggestion.as_ref().unwrap().contains("attrs"));
}

#[test]
fn test_kebab_case_style_property() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "h1",
                        "style": {
                            "font-size": "32px",
                            "background-color": "#000000"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    let font_size_err = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/0/style/font-size");
    assert!(font_size_err.is_some());
    assert_eq!(
        font_size_err.unwrap().suggestion.as_deref(),
        Some("Rename property to 'fontSize'. J2V styles require camelCase naming.")
    );
}

#[test]
fn test_unsupported_css_unit() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "p",
                        "style": {
                            "fontSize": "2rem"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    let unit_err = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/0/style/fontSize");
    assert!(unit_err.is_some());
    assert!(unit_err.unwrap().message.contains("Unsupported CSS unit 'rem'"));
}

#[test]
fn test_unknown_referenced_node_id() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "h1",
                        "id": "main-title",
                        "content": "Title"
                    },
                    {
                        "tag": "p",
                        "id": "desc",
                        "content": "Description",
                        "triggerBy": "missing-id"
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    let ref_err = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/1/triggerBy");
    assert!(ref_err.is_some());
    assert!(ref_err.unwrap().message.contains("Unknown node ID 'missing-id'"));
}

#[test]
fn test_duplicate_node_id() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    { "tag": "div", "id": "card" },
                    { "tag": "div", "id": "card" }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    let dup_err = report.errors.iter().find(|e| e.message.contains("Duplicate node ID 'card'"));
    assert!(dup_err.is_some());
    assert_eq!(dup_err.unwrap().severity, ValidationSeverity::Error);
}

#[test]
fn test_style_with_css_length_strings_and_ratios() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "div",
                        "id": "box",
                        "style": {
                            "borderWidth": "3px",
                            "borderTopWidth": "3px",
                            "borderRightWidth": "4px",
                            "borderBottomWidth": "5px",
                            "borderLeftWidth": "6px",
                            "outlineWidth": "2px",
                            "outlineOffset": "1px",
                            "letterSpacing": "0.5px",
                            "wordSpacing": "1px",
                            "textStrokeWidth": "1px",
                            "textDecorationThickness": "2px",
                            "baselineShift": "0.5px",
                            "lineHeight": "1.6",
                            "opacity": "0.85",
                            "flexGrow": "1",
                            "flexShrink": "0",
                            "aspectRatio": "16/9"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Validation errors: {:?}", report.errors);
    assert_eq!(report.errors.len(), 0);

    // Ensure it also deserializes into RawProject and Scene
    let raw: j2v_types::RawProject = serde_json::from_value(project).expect("Failed to deserialize RawProject");
    assert_eq!(raw.scenes.len(), 1);
}

#[test]
fn test_qrcode_with_attrs_text_and_value() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "qrcode",
                        "id": "qr1",
                        "attrs": {
                            "text": "https://j2v.dev"
                        }
                    },
                    {
                        "tag": "qrcode",
                        "id": "qr2",
                        "attrs": {
                            "value": "https://j2v.dev"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Validation errors: {:?}", report.errors);
    assert_eq!(report.errors.len(), 0);
}

#[test]
fn test_known_animation_and_transition_presets() {
    let project = json!({
        "meta": {
            "title": "Preset Test",
            "width": 1920,
            "height": 1080,
            "fps": 30
        },
        "scenes": [
            {
                "id": "scene-1",
                "transition": {
                    "preset": "diagonalWipe",
                    "duration": "0.5s"
                },
                "nodes": [
                    {
                        "tag": "div",
                        "id": "animated-box",
                        "animationIn": {
                            "preset": "fadeInUp",
                            "duration": "0.5s"
                        },
                        "animationOut": {
                            "preset": "popOut",
                            "duration": "0.5s"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Validation errors: {:?}", report.errors);
    assert_eq!(report.warnings.len(), 0, "Warnings: {:?}", report.warnings);
}

