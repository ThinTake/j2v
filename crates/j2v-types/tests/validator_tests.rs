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
    let misplaced = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/src");
    assert!(misplaced.is_some());
    assert!(misplaced
        .unwrap()
        .suggestion
        .as_ref()
        .unwrap()
        .contains("attrs"));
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
    let font_size_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/style/font-size");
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
                            "fontSize": "12foo"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    let unit_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/style/fontSize");
    assert!(unit_err.is_some());
    assert!(unit_err
        .unwrap()
        .message
        .contains("Unsupported CSS unit 'foo'"));
}

#[test]
fn test_supported_relative_css_units() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "p",
                        "style": {
                            "fontSize": "2rem",
                            "padding": "1em 2vh 3vw 4vmin",
                            "paddingTop": "10ch",
                            "width": "50%",
                            "height": "10vmax",
                            "minWidth": "1in",
                            "maxWidth": "25.4mm",
                            "marginTop": "2lh",
                            "marginLeft": "1rlh",
                            "borderWidth": "12pt",
                            "letterSpacing": "1q"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    let unit_errors: Vec<_> = report
        .errors
        .iter()
        .filter(|e| e.message.contains("Unsupported CSS unit"))
        .collect();
    assert!(unit_errors.is_empty(), "{unit_errors:?}");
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
    let ref_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/1/triggerBy");
    assert!(ref_err.is_some());
    assert!(ref_err
        .unwrap()
        .message
        .contains("Unknown node ID 'missing-id'"));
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
    let dup_err = report
        .errors
        .iter()
        .find(|e| e.message.contains("Duplicate node ID 'card'"));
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
    let raw: j2v_types::RawProject =
        serde_json::from_value(project).expect("Failed to deserialize RawProject");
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
                            "text": "https://thintake.in"
                        }
                    },
                    {
                        "tag": "qrcode",
                        "id": "qr2",
                        "attrs": {
                            "value": "https://thintake.in"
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

#[test]
fn test_variable_expressions_in_typed_fields() {
    // 1. Defined variables with object { value: ... } and string formats
    let project = json!({
        "meta": {
            "title": "Var Test",
            "width": 400,
            "height": 300,
            "fps": 30
        },
        "variables": {
            "darkCard": { "value": "#101828" },
            "boxWidth": "250px",
            "boxPadding": "12px 24px",
            "mainFont": "Inter"
        },
        "scenes": [
            {
                "id": "s1",
                "duration": "2s",
                "nodes": [
                    {
                        "tag": "div",
                        "content": "hi",
                        "style": {
                            "backgroundColor": "${darkCard}",
                            "width": "${boxWidth}",
                            "padding": "${boxPadding}",
                            "fontFamily": "${mainFont}"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Validation errors: {:?}", report.errors);
    assert_eq!(report.errors.len(), 0);

    // 2. Unresolved variable token in standalone scene must not crash schema deserialization
    let standalone = json!({
        "meta": { "title": "t", "width": 400, "height": 300, "fps": 30 },
        "scenes": [
            {
                "id": "s1",
                "duration": "2s",
                "nodes": [
                    {
                        "tag": "div",
                        "content": "hi",
                        "style": {
                            "color": "${unresolvedColor}",
                            "width": "${unresolvedWidth}"
                        }
                    }
                ]
            }
        ]
    });

    let report2 = validate_project_value(&standalone);
    assert!(report2.success, "Validation errors: {:?}", report2.errors);
    assert_eq!(report2.errors.len(), 0);
}

#[test]
fn test_known_css_properties_invariants() {
    use j2v_types::validator::KNOWN_CSS_PROPERTIES;
    use j2v_types::Style;

    assert_eq!(KNOWN_CSS_PROPERTIES.len(), 292);
    // Phase 6 properties.
    for p in [
        "font", "fontStretch", "fontWidth", "fontKerning", "fontVariant", "fontVariantCaps",
        "fontVariantLigatures", "fontVariationSettings", "textIndent", "textAlignLast",
        "textDecorationLine", "textUnderlineOffset", "textUnderlinePosition",
        "textDecorationSkipInk", "textWrapMode", "textWrapStyle", "whiteSpaceCollapse", "tabSize",
        "WebkitTextFillColor",
    ] {
        assert!(KNOWN_CSS_PROPERTIES.contains(&p), "missing {p}");
    }

    // Assert that the remaining non-visual properties are excluded from KNOWN_CSS_PROPERTIES
    let phantoms = ["pointerEvents", "userSelect"];
    for p in phantoms {
        assert!(
            !KNOWN_CSS_PROPERTIES.contains(&p),
            "Phantom property '{}' should not be in KNOWN_CSS_PROPERTIES",
            p
        );
    }

    // Assert that renderer properties are present
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animation"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationName"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationDuration"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationTimingFunction"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationIterationCount"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationDirection"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationFillMode"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"animationComposition"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"x"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"y"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"mixBlendMode"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"backgroundClip"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"textStroke"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"lineClamp"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"borderCollapse"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"boxSizing"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"visibility"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"objectPosition"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"maskType"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"isolation"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"wordBreak"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"overflowWrap"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"order"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"overflowX"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"overflowY"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"justifyItems"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"justifySelf"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridAutoColumns"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridAutoRows"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridAutoFlow"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridColumnStart"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridColumnEnd"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridRowStart"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridRowEnd"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridGap"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridColumnGap"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridRowGap"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridTemplateAreas"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"gridArea"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"content"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"marginInlineStart"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"paddingBlock"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"insetInlineStart"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"inlineSize"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"borderStartStartRadius"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"borderInlineStartWidth"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"all"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"containerType"));
    assert!(KNOWN_CSS_PROPERTIES.contains(&"containerName"));

    // Assert that Style struct deserializes all 156 known properties without error
    let mut map = serde_json::Map::new();
    for &prop in KNOWN_CSS_PROPERTIES {
        map.insert(prop.to_string(), serde_json::Value::Null);
    }
    let res: Result<Style, _> = serde_json::from_value(serde_json::Value::Object(map));
    assert!(res.is_ok(), "Style failed to deserialize: {:?}", res.err());
}

#[test]
fn test_unsupported_css_property_warning() {
    let project = json!({
        "scenes": [
            {
                "id": "s1",
                "nodes": [
                    {
                        "tag": "div",
                        "style": {
                            "pointerEvents": "none"
                        }
                    }
                ]
            }
        ]
    });
    let report = validate_project_value(&project);
    let warn = report
        .warnings
        .iter()
        .find(|w| w.message.contains("'pointerEvents'"));
    assert!(
        warn.is_some(),
        "Expected warning for unsupported property 'pointerEvents', got: {:?}",
        report.warnings
    );
    assert!(warn
        .unwrap()
        .suggestion
        .as_ref()
        .unwrap()
        .contains("Interactive property 'pointerEvents' is ignored"));
}

#[test]
fn test_css_wide_keywords_and_all_are_valid_values() {
    for style in [
        json!({ "color": "inherit", "backgroundColor": "initial" }),
        json!({ "opacity": "unset", "borderRadius": "revert" }),
        json!({ "color": "revert-layer" }),
        json!({ "all": "unset" }),
        json!("color: inherit; background-color: initial; all: revert-layer;"),
    ] {
        let project = json!({
            "scenes": [{
                "id": "s1",
                "nodes": [{ "tag": "div", "style": style }]
            }]
        });
        let report = validate_project_value(&project);
        assert!(
            report.success,
            "wide keywords must not error for {style:?}: {:?}",
            report.errors
        );
        assert!(
            report.warnings.iter().all(|w| !w.message.contains("Unrecognized style property")),
            "wide keywords must not warn for {style:?}: {:?}",
            report.warnings
        );
    }
}

#[test]
fn test_table_sections_valid() {
    let project = json!({
        "scenes": [
            {
                "id": "s1",
                "nodes": [
                    {
                        "tag": "table",
                        "children": [
                            { "tag": "caption", "content": "My Table" },
                            { "tag": "colgroup", "children": [{ "tag": "col" }] },
                            { "tag": "thead", "children": [{ "tag": "tr", "children": [{ "tag": "th", "content": "A" }] }] },
                            { "tag": "tbody", "children": [{ "tag": "tr", "children": [{ "tag": "td", "content": "1" }] }] },
                            { "tag": "tfoot", "children": [{ "tag": "tr", "children": [{ "tag": "td", "content": "Total" }] }] }
                        ]
                    }
                ]
            }
        ]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
    let table_warnings: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.message.contains("Direct children of"))
        .collect();
    assert_eq!(
        table_warnings.len(),
        0,
        "Unexpected table child warnings: {:?}",
        table_warnings
    );
}

#[test]
fn test_string_style_unknown_property_warns_like_object_form() {
    let project = json!({
        "meta": { "title": "t", "width": 100, "height": 100, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "1s",
            "nodes": [{ "tag": "div", "style": "colr: #ff0000; font-size: 24px;" }]
        }]
    });
    let report = validate_project_value(&project);
    assert!(
        report.warnings.iter().any(|w| w.message.contains("colr")),
        "expected an 'Unrecognized style property' warning, got: {:?}",
        report.warnings
    );
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.suggestion.as_deref().unwrap_or("").contains("color")),
        "expected a 'did you mean color' suggestion, got: {:?}",
        report.warnings
    );
}

#[test]
fn test_string_style_kebab_case_is_legal() {
    let project = json!({
        "meta": { "title": "t", "width": 100, "height": 100, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "1s",
            "nodes": [{ "tag": "div", "style": "font-size: 24px; background-color: #fff;" }]
        }]
    });
    let report = validate_project_value(&project);
    assert!(
        !report
            .warnings
            .iter()
            .any(|w| w.message.contains("camelCase")),
        "kebab-case must not warn in string styles, got: {:?}",
        report.warnings
    );
}

#[test]
fn test_deprecated_attrs_duration_and_root_duration_warning() {
    let project = json!({
        "meta": { "title": "t", "width": 100, "height": 100, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "5s",
            "nodes": [
                { "tag": "counter", "duration": "1.2s", "attrs": { "from": 0, "to": 100, "duration": "1.2s" } },
                { "tag": "progress", "duration": "1.5s", "attrs": { "value": 50, "duration": "1.5s" } },
                { "tag": "chart", "attrs": { "drawDuration": "2s", "duration": "2s", "data": [{ "label": "a", "value": 1 }] } }
            ]
        }]
    });
    let report = validate_project_value(&project);
    assert!(report.warnings.iter().any(|w| w.message.contains("Deprecated 'attrs.duration'") && w.message.contains("counter")));
    assert!(report.warnings.iter().any(|w| w.message.contains("will unmount it from the stage") && w.message.contains("counter")));
    assert!(report.warnings.iter().any(|w| w.message.contains("Deprecated 'attrs.duration'") && w.message.contains("progress")));
    assert!(report.warnings.iter().any(|w| w.message.contains("Deprecated 'attrs.duration'") && w.message.contains("chart")));
}

#[test]
fn test_string_style_reactive_placeholders_do_not_error() {
    let project = json!({
        "meta": { "title": "t", "width": 100, "height": 100, "fps": 30 },
        "scenes": [{
            "id": "s",
            "duration": "1s",
            "nodes": [{ "tag": "div", "style": "width: 200px; opacity: ={{ 0.5 }};" }]
        }]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
}

#[test]
fn test_valid_project_with_overlays() {
    let project = json!({
        "meta": {
            "title": "Overlay Validation Test",
            "width": 1920,
            "height": 1080,
            "fps": 30
        },
        "overlays": [
            {
                "tag": "img",
                "id": "brand_logo",
                "attrs": { "src": "assets/logo.png" },
                "style": { "position": "absolute", "top": "20px", "right": "20px" }
            }
        ],
        "scenes": [
            {
                "id": "s1",
                "duration": "5s",
                "nodes": []
            }
        ]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
}

#[test]
fn test_invalid_overlay_node_reports_error() {
    let project = json!({
        "meta": { "title": "t", "width": 100, "height": 100, "fps": 30 },
        "overlays": [
            {
                "tag": "img",
                "src": "assets/logo.png" // Misplaced attribute! Should be in attrs.src
            }
        ],
        "scenes": [{ "id": "s", "duration": "1s", "nodes": [] }]
    });
    let report = validate_project_value(&project);
    assert!(!report.success);
    assert!(report.errors.iter().any(|e| e.path == "/overlays/0/src"));
}

#[test]
fn test_node_id_in_errors_and_warnings() {
    let project = json!({
        "meta": { "title": "Test", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            {
                "id": "scene-1",
                "duration": "5s",
                "nodes": [
                    {
                        "tag": "img",
                        "id": "hero-avatar",
                        // Missing attrs.src
                        "attrs": {}
                    },
                    {
                        "tag": "div",
                        "id": "banner-box",
                        "extraProp": "invalid", // Warning
                        "style": {
                            "unknownProp": "test" // Warning
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);

    // Verify error has node_id and tag#id in message
    let img_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/attrs");
    assert!(img_err.is_some());
    let err = img_err.unwrap();
    assert_eq!(err.node_id.as_deref(), Some("hero-avatar"));
    assert_eq!(err.node_tag.as_deref(), Some("img"));
    assert!(
        err.message.contains("img#hero-avatar"),
        "Actual message: {}",
        err.message
    );

    // Verify warnings have node_id and tag#id in message
    let extra_prop_warn = report
        .warnings
        .iter()
        .find(|w| w.path == "/scenes/0/nodes/1/extraProp");
    assert!(extra_prop_warn.is_some());
    let warn = extra_prop_warn.unwrap();
    assert_eq!(warn.node_id.as_deref(), Some("banner-box"));
    assert_eq!(warn.node_tag.as_deref(), Some("div"));
    assert!(
        warn.message.contains("div#banner-box"),
        "Actual message: {}",
        warn.message
    );

    let style_warn = report
        .warnings
        .iter()
        .find(|w| w.path == "/scenes/0/nodes/1/style/unknownProp");
    assert!(style_warn.is_some());
    let sw = style_warn.unwrap();
    assert_eq!(sw.node_id.as_deref(), Some("banner-box"));
    assert_eq!(sw.node_tag.as_deref(), Some("div"));
    assert!(
        sw.message.contains("div#banner-box"),
        "Actual message: {}",
        sw.message
    );
}

#[test]
fn test_tagless_node_with_id_reports_node_id() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "id": "orphan-box"
                        // Missing "tag"
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);

    let tag_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/tag");
    assert!(tag_err.is_some());
    let err = tag_err.unwrap();
    assert_eq!(err.node_id.as_deref(), Some("orphan-box"));
    assert_eq!(err.node_tag, None);
    assert!(
        err.message.contains("#orphan-box"),
        "Actual message: {}",
        err.message
    );
}

#[test]
fn test_style_error_reports_node_id_and_label() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-1",
                "nodes": [
                    {
                        "tag": "h1",
                        "id": "headline",
                        "style": {
                            "font-size": "32px",
                            "lineHeight": "10foo"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);

    let kebab_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/style/font-size");
    assert!(kebab_err.is_some());
    let k_err = kebab_err.unwrap();
    assert_eq!(k_err.node_id.as_deref(), Some("headline"));
    assert_eq!(k_err.node_tag.as_deref(), Some("h1"));
    assert!(
        k_err.message.contains("h1#headline"),
        "Actual message: {}",
        k_err.message
    );

    let unit_err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/style/lineHeight");
    assert!(unit_err.is_some());
    let u_err = unit_err.unwrap();
    assert_eq!(u_err.node_id.as_deref(), Some("headline"));
    assert_eq!(u_err.node_tag.as_deref(), Some("h1"));
    assert!(
        u_err.message.contains("h1#headline"),
        "Actual message: {}",
        u_err.message
    );
}

#[test]
fn test_node_type_alias_supported() {
    let json = serde_json::json!({
        "type": "h1",
        "id": "my-title",
        "content": "Hello"
    });
    let node: j2v_types::Node =
        serde_json::from_value(json).expect("failed to deserialize node with type");
    assert_eq!(node.tag, "h1");
    assert_eq!(node.id.as_deref(), Some("my-title"));
}

// --- Modular scene file provenance ----------------------------------------

fn write_scene(dir: &std::path::Path, name: &str, content: &str) {
    std::fs::write(dir.join(name), content).expect("write scene fixture");
}

fn modular_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("j2v_val_prov_{}_{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn test_provenance_points_at_referenced_scene_file() {
    let dir = modular_dir("ref");
    write_scene(
        &dir,
        "intro.json",
        r#"{"id": "intro", "nodes": [{"tag": "video", "id": "hero"}]}"#,
    );
    let raw = serde_json::json!({
        "meta": {"title": "mod"},
        "scenes": [
            {"$ref": "intro.json"},
            {"id": "inline", "nodes": [{"tag": "h1", "content": "ok"}]}
        ]
    });

    let bundled = j2v_types::bundle_project_value_with_provenance(&raw, &dir);
    assert_eq!(
        bundled.scene_sources,
        vec![Some("intro.json".to_string()), None]
    );
    assert!(bundled.issues.is_empty());

    let report = j2v_types::validate_project_value_with_sources(
        &bundled.value,
        &bundled.scene_sources,
        Some("project.json"),
    );
    assert!(!report.success);
    let err = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/attrs")
        .expect("expected missing src error");
    assert_eq!(err.file.as_deref(), Some("intro.json"));
    assert_eq!(err.scene_index, Some(0));
    // Fully-inline single-file projects still name the project file.
    let inline_report = j2v_types::validate_project_value_with_sources(
        &serde_json::json!({"scenes": [{"id": "s", "nodes": [{"tag": "video", "id": "v"}]}]}),
        &[None],
        Some("project.json"),
    );
    let inline_err = inline_report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/0/nodes/0/attrs")
        .expect("expected inline error");
    assert_eq!(inline_err.file.as_deref(), Some("project.json"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_failed_ref_does_not_hide_other_scene_errors() {
    let dir = modular_dir("partial");
    write_scene(
        &dir,
        "good.json",
        r#"{"id": "good", "nodes": [{"tag": "video", "id": "broken"}]}"#,
    );
    let raw = serde_json::json!({
        "scenes": [
            {"$ref": "missing.json"},
            {"$ref": "good.json"}
        ]
    });

    let bundled = j2v_types::bundle_project_value_with_provenance(&raw, &dir);
    assert_eq!(bundled.scene_sources.len(), 2);
    assert_eq!(bundled.issues.len(), 1);
    assert_eq!(bundled.issues[0].scene_index, Some(0));
    assert!(bundled.issues[0].message.contains("missing.json"));

    // The good scene was still bundled and its inner error is intact.
    assert_eq!(
        bundled.value["scenes"][1]["id"],
        serde_json::Value::String("good".to_string())
    );
    let mut report = j2v_types::validate_project_value_with_sources(
        &bundled.value,
        &bundled.scene_sources,
        Some("project.json"),
    );
    for mut issue in bundled.issues {
        if issue.file.is_none() {
            issue.file = Some("project.json".to_string());
        }
        report.errors.push(issue);
        report.success = false;
    }
    assert!(report
        .errors
        .iter()
        .any(|e| e.path == "/scenes/0" && e.file.as_deref() == Some("project.json")));
    let inner = report
        .errors
        .iter()
        .find(|e| e.path == "/scenes/1/nodes/0/attrs")
        .expect("inner error of good.json must survive a sibling failure");
    assert_eq!(inner.file.as_deref(), Some("good.json"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_legacy_validate_leaves_file_empty() {
    // Backward compatibility: callers without file context see no `file`
    // key in JSON output.
    let report = validate_project_value(&json!({
        "scenes": [{"id": "s", "nodes": [{"tag": "video", "id": "v"}]}]
    }));
    assert!(!report.success);
    let err = &report.errors[0];
    assert_eq!(err.file, None);
    let json = serde_json::to_value(&report).unwrap();
    assert!(json["errors"][0].get("file").is_none());
}

#[test]
fn test_sequential_narrators_trigger_by_no_overlap_warning() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-multilang",
                "nodes": [
                    {
                        "tag": "narrator",
                        "id": "vo_hinglish",
                        "attrs": {
                            "text": "Hello world welcome to J2V"
                        }
                    },
                    {
                        "tag": "narrator",
                        "id": "vo_hindi",
                        "triggerBy": "vo_hinglish@end + 0.15s",
                        "attrs": {
                            "text": "नमस्ते दोस्तों आपका स्वागत है"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    let overlap_warning = report
        .warnings
        .iter()
        .find(|w| w.message.contains("Overlapping narrator nodes"));
    assert!(
        overlap_warning.is_none(),
        "Expected no overlapping narrator warning for triggerBy sequential sequencing, got: {:?}",
        overlap_warning
    );
}

#[test]
fn test_math_accepts_latex_and_animated_states() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-math",
                "nodes": [
                    {
                        "tag": "math",
                        "id": "formula-1",
                        "attrs": {
                            "math": "x = \\quad \\frac{a}{b} + \\cdot"
                        }
                    },
                    {
                        "tag": "math",
                        "id": "formula-2",
                        "attrs": {
                            "mathStates": [
                                "\\frac{(a+b)^2}{2}",
                                "\\frac{a^2+2ab+b^2}{2}"
                            ],
                            "mathState": 0.5,
                            "mathTransition": { "type": "morph" }
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Expected LaTeX math and mathStates to validate: {:?}", report.errors);
}

#[test]
fn test_math_state_validation_uses_precise_paths() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-math",
                "nodes": [
                    {
                        "tag": "math",
                        "attrs": {
                            "mathStates": ["x=1", ""],
                            "mathState": "not-a-number",
                            "mathTransition": {
                                "type": "explode",
                                "direction": "diagonal",
                                "distance": -5
                            }
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    assert!(report.errors.iter().any(|error| error.path.ends_with("/attrs/mathStates/1")));
    assert!(report.errors.iter().any(|error| error.path.ends_with("/attrs/mathState")));
    assert!(report.errors.iter().any(|error| error.path.ends_with("/attrs/mathTransition/type")));
    assert!(report.errors.iter().any(|error| error.path.ends_with("/attrs/mathTransition/direction")));
    assert!(report.errors.iter().any(|error| error.path.ends_with("/attrs/mathTransition/distance")));
}

#[test]
fn test_math_allows_frame_expressions_and_escaped_backslash_before_begin() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-math-dyn",
                "nodes": [
                    {
                        "tag": "math",
                        "attrs": {
                            "mathStates": ["a \\\\begin{x}", "b", "\\\\\\begin{pmatrix}1\\end{pmatrix}"],
                            "mathState": "={{ progress }}",
                            "mathTransition": "${transitionVar}"
                        }
                    },
                    {
                        "tag": "math",
                        "attrs": {
                            "mathStates": ["x=1", "x=2"],
                            "mathTransition": {
                                "type": "={{ kind }}",
                                "direction": "${dir}",
                                "distance": "={{ dist }}"
                            }
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Expected dynamic mathState/mathTransition and \\\\begin to validate: {:?}", report.errors);
}

#[test]
fn test_math_rejects_unclosed_begin_after_odd_backslash_run() {
    let project = json!({
        "scenes": [
            {
                "id": "scene-math-err",
                "nodes": [
                    {
                        "tag": "math",
                        "attrs": {
                            "math": "a \\\\\\begin{pmatrix}1"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(!report.success);
    assert!(report.errors.iter().any(|error| error.message.contains("Unclosed LaTeX environment 'pmatrix'")));
}

#[test]
fn test_sarvam_voice_lang_validation() {
    let bad_project = json!({
        "scenes": [
            {
                "id": "scene-voice",
                "nodes": [
                    {
                        "tag": "narrator",
                        "id": "vo-bad",
                        "attrs": {
                            "text": "Hello this is English",
                            "voice": "shubh_hi_customer",
                            "lang": "en-IN"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&bad_project);
    assert!(!report.success);
    let voice_err = report.errors.iter().find(|e| e.message.contains("shubh_hi_customer"));
    assert!(voice_err.is_some(), "Expected voice mismatch error");
    let suggestion = voice_err.unwrap().suggestion.as_ref().unwrap();
    assert!(suggestion.contains("shubh_enhi_ads") || suggestion.contains("simran_enhi_customer"));

    let good_project = json!({
        "scenes": [
            {
                "id": "scene-voice",
                "nodes": [
                    {
                        "tag": "narrator",
                        "id": "vo-good",
                        "attrs": {
                            "text": "Hello this is English",
                            "voice": "shubh_enhi_ads",
                            "lang": "en-IN"
                        }
                    }
                ]
            }
        ]
    });
    let good_report = validate_project_value(&good_project);
    assert!(good_report.success);
}

#[test]
fn test_whitespace_padded_style_keys_warn_and_deserialize() {
    let project_json = json!({
        "scenes": [
            {
                "id": "scene-style",
                "nodes": [
                    {
                        "tag": "div",
                        "id": "box",
                        "style": {
                            " justifyContent": "center",
                            "alignItems ": "center"
                        }
                    }
                ]
            }
        ]
    });

    let report = validate_project_value(&project_json);
    let ws_warn = report
        .warnings
        .iter()
        .find(|w| w.message.contains("leading or trailing whitespace"));
    assert!(ws_warn.is_some(), "Expected whitespace warning on style key");

    // Also verify deserialization auto-trims keys
    let project: j2v_types::Project = serde_json::from_value(project_json).expect("deserialize");
    let style = project.scenes[0].nodes[0].style.as_ref().expect("has style");
    assert!(style.justify_content.is_some(), "justify_content must be deserialized");
    assert!(style.align_items.is_some(), "align_items must be deserialized");
}

#[test]
fn test_icon_valid_and_unknown() {
    let project = json!({
        "meta": { "title": "icons", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            { "id": "s1", "duration": "3s", "nodes": [
                { "tag": "icon", "id": "ok", "attrs": { "set": "lucide", "name": "terminal" } },
                { "tag": "icon", "id": "bad-name", "attrs": { "set": "lucide", "name": "termnal" } },
                { "tag": "icon", "id": "bad-set", "attrs": { "set": "nope", "name": "x" } },
                { "tag": "icon", "id": "no-name", "attrs": { "set": "lucide" } },
                { "tag": "icon", "id": "with-kids", "attrs": { "set": "lucide", "name": "heart" },
                  "children": [{ "tag": "p", "content": "hi" }] },
            ]}
        ]
    });
    let report = validate_project_value(&project);
    let errors: Vec<&str> = report.errors.iter().map(|e| e.message.as_str()).collect();
    let suggestions: Vec<&str> = report.errors.iter()
        .filter_map(|e| e.suggestion.as_deref()).collect();
    assert!(suggestions.iter().any(|m| m.contains("terminal")),
        "unknown name should suggest terminal: {suggestions:?}");
    assert!(errors.iter().any(|m| m.contains("Unknown icon set")),
        "unknown set: {errors:?}");
    assert!(errors.iter().any(|m| m.contains("requires attrs.name")),
        "missing name: {errors:?}");
    assert!(errors.iter().any(|m| m.contains("leaf node")),
        "children: {errors:?}");
    // The valid node must not produce an error on its own id.
    assert!(!report.errors.iter().any(|e| e.node_id.as_deref() == Some("ok")),
        "valid icon flagged: {:?}", report.errors);
}

#[test]
fn test_icon_variant_and_color_warnings() {    let project = json!({
        "meta": { "title": "icons", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [
            { "id": "s1", "duration": "3s", "nodes": [
                { "tag": "icon", "id": "bad-variant",
                  "attrs": { "set": "tabler", "name": "heart", "variant": "rounded" } },
                { "tag": "icon", "id": "stroke-on-fill",
                  "attrs": { "set": "simple", "name": "github", "strokeWidth": 2 } },
                { "tag": "icon", "id": "bad-color",
                  "attrs": { "set": "lucide", "name": "heart", "color": "notacolor" } },
            ]}
        ]
    });
    let report = validate_project_value(&project);
    let all: Vec<String> = report.errors.iter().chain(report.warnings.iter())
        .map(|e| e.message.clone()).collect();
    assert!(all.iter().any(|m| m.contains("Unknown variant")),
        "variant: {all:?}");
    assert!(all.iter().any(|m| m.contains("strokeWidth is ignored")),
        "strokeWidth: {all:?}");
    assert!(all.iter().any(|m| m.contains("not a valid color")),
        "color: {all:?}");
}

fn sfx_scene(nodes: serde_json::Value) -> serde_json::Value {
    json!({
        "meta": { "title": "sfx", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "6s", "nodes": nodes }]
    })
}

#[test]
fn test_audio_sfx_validates_without_src() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "audio", "id": "s", "start": "1s", "duration": "1s",
          "attrs": { "sfx": "whoosh", "volume": 0.5 } },
    ])));
    assert!(report.success, "Errors: {:?} Warnings: {:?}", report.errors, report.warnings);
}

#[test]
fn test_audio_neither_src_nor_sfx_errors() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "audio", "id": "s", "start": "1s", "duration": "1s", "attrs": {} },
    ])));
    assert!(!report.success);
    let err = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/0/attrs").unwrap();
    assert!(err.message.contains("'src' or 'sfx'"), "{}", err.message);
}

#[test]
fn test_audio_unknown_sfx_errors_with_suggestion() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "audio", "id": "s", "start": "1s", "duration": "1s",
          "attrs": { "sfx": "whosh" } },
    ])));
    assert!(!report.success);
    let err = report.errors.iter().find(|e| e.path == "/scenes/0/nodes/0/attrs").unwrap();
    assert!(err.message.contains("whosh"), "{}", err.message);
    assert!(err.suggestion.as_ref().unwrap().contains("whoosh"), "{:?}", err.suggestion);
}

#[test]
fn test_audio_src_and_sfx_warns_src_wins() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "audio", "id": "s", "start": "1s", "duration": "1s",
          "attrs": { "src": "a.wav", "sfx": "click" } },
    ])));
    assert!(report.success, "Errors: {:?}", report.errors);
    let warn = report.warnings.iter().find(|w| w.message.contains("'src' wins")).unwrap();
    assert!(warn.suggestion.as_ref().unwrap().contains("Remove one"));
}

#[test]
fn test_audio_sfx_out_of_range_warns() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "audio", "id": "s", "start": "1s", "duration": "1s",
          "attrs": { "sfx": "click", "pitch": 99.0 } },
    ])));
    assert!(report.success, "Errors: {:?}", report.errors);
    assert!(report.warnings.iter().any(|w| w.message.contains("'pitch'")), "{:?}", report.warnings);
}

#[test]
fn test_audio_sync_to_missing_node_errors() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "rich-code", "id": "code-1", "start": "0s", "duration": "2s",
          "attrs": { "code": "x = 1" } },
        { "tag": "audio", "id": "t", "start": "0s", "duration": "2s",
          "attrs": { "sfx": "typing", "syncTo": "nope" } },
    ])));
    assert!(!report.success);
    assert!(report.errors.iter().any(|e| e.message.contains("'nope'")), "{:?}", report.errors);
}

#[test]
fn test_audio_sync_to_existing_node_ok() {
    let report = validate_project_value(&sfx_scene(json!([
        { "tag": "rich-code", "id": "code-1", "start": "0s", "duration": "2s",
          "attrs": { "code": "x = 1" } },
        { "tag": "audio", "id": "t", "start": "0s", "duration": "2s",
          "attrs": { "sfx": "typing", "syncTo": "code-1" } },
    ])));
    assert!(report.success, "Errors: {:?} Warnings: {:?}", report.errors, report.warnings);
}

fn anim_scene(nodes: serde_json::Value) -> serde_json::Value {
    json!({
        "meta": { "title": "anim", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "6s", "nodes": nodes }]
    })
}

#[test]
fn test_in_end_with_animation_validates_clean() {
    let report = validate_project_value(&anim_scene(json!([
        { "tag": "div", "id": "card", "start": "1s", "duration": "4s",
          "animationIn": { "preset": "popIn", "duration": "0.6s", "delay": "0.2s" },
          "animationOut": { "preset": "fadeOut", "duration": "0.5s" } },
        { "tag": "audio", "id": "s", "start": "card@in:end",
          "attrs": { "sfx": "pop" } },
        { "tag": "audio", "id": "s2", "start": "card@out:start + 0.1s",
          "attrs": { "sfx": "click" } },
    ])));
    assert!(report.success, "Errors: {:?} Warnings: {:?}", report.errors, report.warnings);
}

#[test]
fn test_in_end_missing_animation_warns() {
    let report = validate_project_value(&anim_scene(json!([
        { "tag": "div", "id": "card", "start": "1s", "duration": "4s" },
        { "tag": "audio", "id": "s", "start": "card@in:end",
          "attrs": { "sfx": "pop" } },
    ])));
    assert!(report.success, "Errors: {:?}", report.errors);
    let warn = report.warnings.iter().find(|w| w.message.contains("@in:end")).unwrap();
    assert!(warn.message.contains("card@start"), "{}", warn.message);
}

#[test]
fn test_out_start_missing_animation_warns() {
    let report = validate_project_value(&anim_scene(json!([
        { "tag": "div", "id": "card", "start": "1s", "duration": "4s",
          "animationIn": { "preset": "popIn", "duration": "0.6s" } },
        { "tag": "audio", "id": "s", "start": "card@out:start",
          "attrs": { "sfx": "click" } },
    ])));
    assert!(report.success, "Errors: {:?}", report.errors);
    assert!(report.warnings.iter().any(|w| w.message.contains("@out:start") && w.message.contains("card@end")),
        "{:?}", report.warnings);
}

#[test]
fn test_animation_anchor_unknown_node_errors() {
    let report = validate_project_value(&anim_scene(json!([
        { "tag": "div", "id": "card", "start": "1s", "duration": "4s",
          "animationIn": { "preset": "popIn", "duration": "0.6s" } },
        { "tag": "audio", "id": "s", "start": "nope@in:end",
          "attrs": { "sfx": "pop" } },
    ])));
    assert!(!report.success);
    assert!(report.errors.iter().any(|e| e.message.contains("'nope'")), "{:?}", report.errors);
}

#[test]
fn test_animation_anchor_in_until_and_trigger_by() {
    let report = validate_project_value(&anim_scene(json!([
        { "tag": "div", "id": "card", "start": "1s", "duration": "4s",
          "animationIn": { "preset": "popIn", "duration": "0.6s" } },
        { "tag": "div", "id": "hold", "start": "0s",
          "duration": "until:card@in:end | 0.4s" },
        { "tag": "audio", "id": "s", "triggerBy": "card@in:end",
          "attrs": { "sfx": "pop" } },
    ])));
    assert!(report.success, "Errors: {:?} Warnings: {:?}", report.errors, report.warnings);
}

#[test]
fn test_gl_transition_aliases_validate_cleanly() {
    let project = json!({
        "scenes": [
            {
                "id": "s1",
                "duration": "2s",
                "nodes": [{ "tag": "div" }]
            },
            {
                "id": "s2",
                "duration": "2s",
                "transition": {
                    "preset": "shader",
                    "glTransition": "doom",
                    "duration": "0.5s"
                },
                "nodes": [{ "tag": "div" }]
            },
            {
                "id": "s3",
                "duration": "2s",
                "transition": {
                    "preset": "shader",
                    "glTransition": "circle",
                    "duration": "0.5s"
                },
                "nodes": [{ "tag": "div" }]
            },
            {
                "id": "s4",
                "duration": "2s",
                "transition": {
                    "preset": "shader",
                    "glTransition": "doomScreen",
                    "duration": "0.5s"
                },
                "nodes": [{ "tag": "div" }]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
    let gl_warnings: Vec<_> = report.warnings.iter().filter(|w| w.path.contains("glTransition")).collect();
    assert_eq!(gl_warnings.len(), 0, "Expected no glTransition warnings for valid aliases, got: {:?}", gl_warnings);
}

#[test]
fn test_gl_transition_typo_warns_with_suggestion() {
    let project = json!({
        "scenes": [
            { "id": "s1", "duration": "2s", "nodes": [{ "tag": "div" }] },
            {
                "id": "s2",
                "duration": "2s",
                "transition": {
                    "preset": "shader",
                    "glTransition": "rippl",
                    "duration": "0.5s"
                },
                "nodes": [{ "tag": "div" }]
            }
        ]
    });

    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
    let warning = report.warnings.iter().find(|w| w.path.contains("glTransition"))
        .expect("Expected warning for typo in glTransition");
    assert!(warning.message.contains("Unknown bundled GL-Transition 'rippl'"));
    assert_eq!(warning.suggestion.as_deref(), Some("Did you mean 'ripple'?"));
}

#[test]
fn test_presenter_tool_values_validate() {
    let project = json!({
        "meta": { "title": "tools", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "5s", "nodes": [
            { "tag": "presenter", "id": "ok", "attrs": {
                "tool": "pencil",
                "actions": [
                    { "at": "0.5s", "do": "point", "target": "#card" },
                    { "at": "1.5s", "do": "trace", "target": "#card", "ink": "highlight", "tool": "highlighter" }
                ]
            }},
            { "tag": "presenter", "id": "bad-node-tool", "attrs": {
                "tool": "crayon",
                "actions": [{ "at": "0.5s", "do": "point", "target": "#card" }]
            }},
            { "tag": "presenter", "id": "bad-action-tool", "attrs": {
                "actions": [{ "at": "0.5s", "do": "circle", "target": "#card", "tool": "wand" }]
            }},
            { "tag": "div", "id": "card" },
        ]}]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "Errors: {:?}", report.errors);
    let paths: Vec<&str> = report.warnings.iter().map(|w| w.path.as_str()).collect();
    assert!(paths.iter().any(|p| p.ends_with("/attrs/tool")),
        "node tool warning with RFC 6902 path: {paths:?}");
    assert!(paths.iter().any(|p| p.ends_with("/attrs/actions/0/tool")),
        "action tool warning with RFC 6902 path: {paths:?}");
    assert!(report.warnings.iter().any(|w| w.message.contains("crayon")));
    assert!(report.warnings.iter().any(|w| w.message.contains("wand")));
    assert!(!report.warnings.iter().any(|w| w.node_id.as_deref() == Some("ok")),
        "valid tools flagged: {:?}", report.warnings);
}

#[test]
fn test_custom_properties_and_math_validate_clean_in_both_forms() {
    let object_project = json!({
        "meta": { "title": "t", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "2s", "nodes": [{
            "tag": "div", "content": "hi",
            "style": {
                "--brand": "#2563eb",
                "color": "var(--brand)",
                "fontSize": "clamp(20px, 3vw, 48px)",
                "width": "calc(50vw - 32px)"
            }
        }]}]
    });
    let report = validate_project_value(&object_project);
    assert!(report.success, "object form errors: {:?}", report.errors);
    assert_eq!(report.errors.len(), 0);
    assert_eq!(report.warnings.len(), 0, "object form warnings: {:?}", report.warnings);

    let string_project = json!({
        "meta": { "title": "t", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "2s", "nodes": [{
            "tag": "div", "content": "hi",
            "style": "--brand: #2563eb; color: var(--brand); font-size: clamp(20px, 3vw, 48px); width: calc(50vw - 32px)"
        }]}]
    });
    let report = validate_project_value(&string_project);
    assert!(report.success, "string form errors: {:?}", report.errors);
    assert_eq!(report.errors.len(), 0);
    assert_eq!(report.warnings.len(), 0, "string form warnings: {:?}", report.warnings);
}

#[test]
fn test_html_phase1_sectioning_and_block_tags_accepted() {
    use j2v_types::validator::KNOWN_TAGS;
    let promoted = [
        "body", "header", "footer", "main", "section", "article", "aside", "nav", "hgroup",
        "search", "address", "blockquote", "figure", "figcaption", "dl", "dt", "dd", "pre",
        "menu",
    ];
    for tag in promoted {
        assert!(KNOWN_TAGS.contains(&tag), "{tag} missing from KNOWN_TAGS");
    }
    // The 14 excluded tags must stay out.
    for tag in [
        "ruby", "rt", "rp", "map", "area", "track", "iframe", "embed", "object", "picture",
        "source", "canvas", "datalist", "selectedcontent",
    ] {
        assert!(!KNOWN_TAGS.contains(&tag), "{tag} must remain excluded");
    }

    let nodes: Vec<serde_json::Value> = promoted
        .iter()
        .map(|t| json!({ "tag": t, "content": "x" }))
        .collect();
    let project = json!({
        "meta": { "title": "t", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "2s", "nodes": nodes }]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "errors: {:?}", report.errors);
    let unknown: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.message.contains("Unknown node tag"))
        .collect();
    assert!(unknown.is_empty(), "promoted tags must not warn: {unknown:?}");
}

#[test]
fn test_html_phase2_inline_tags_accepted() {
    use j2v_types::validator::KNOWN_TAGS;
    let promoted = [
        "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "dfn", "i", "kbd", "mark",
        "q", "s", "samp", "small", "sub", "sup", "time", "u", "var", "wbr", "del", "ins",
    ];
    assert_eq!(promoted.len(), 25);
    for tag in promoted {
        assert!(KNOWN_TAGS.contains(&tag), "{tag} missing from KNOWN_TAGS");
    }
    // HTML Phase 3 promoted these 9 tags and Phase 4 promoted these 6;
    // only the 14 excluded tags must still stay out.
    for tag in [
        "label", "button", "fieldset", "legend", "form", "meter", "details", "summary", "dialog",
    ] {
        assert!(KNOWN_TAGS.contains(&tag), "{tag} missing from KNOWN_TAGS (Phase 3)");
    }
    for tag in ["input", "textarea", "select", "option", "optgroup", "output"] {
        assert!(KNOWN_TAGS.contains(&tag), "{tag} missing from KNOWN_TAGS (Phase 4)");
    }
    for tag in [
        "ruby", "rt", "rp",
        "map", "area", "track", "iframe", "embed", "object", "picture", "source", "canvas",
        "datalist", "selectedcontent",
    ] {
        assert!(!KNOWN_TAGS.contains(&tag), "{tag} must remain excluded");
    }

    let nodes: Vec<serde_json::Value> = promoted
        .iter()
        .map(|t| json!({ "tag": t, "content": "x" }))
        .collect();
    let project = json!({
        "meta": { "title": "t", "width": 1920, "height": 1080, "fps": 30 },
        "scenes": [{ "id": "s1", "duration": "2s", "nodes": nodes }]
    });
    let report = validate_project_value(&project);
    assert!(report.success, "errors: {:?}", report.errors);
    let unknown: Vec<_> = report
        .warnings
        .iter()
        .filter(|w| w.message.contains("Unknown node tag"))
        .collect();
    assert!(unknown.is_empty(), "promoted tags must not warn: {unknown:?}");
}
