use serde_json::Value;

use super::fuzzy::{find_best_match, kebab_to_camel, KNOWN_CSS_PROPERTIES};
use super::issue::{ValidationError, ValidationSeverity};
use super::pointer::JsonPointer;

const UNSUPPORTED_UNITS: &[&str] = &[
    "ch", "ex", "pt", "pc", "cm", "mm", "in",
];

pub fn validate_style_object(
    style_val: &Value,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let map = match style_val.as_object() {
        Some(m) => m,
        None => {
            // Dual inline format: string declarations are parsed by
            // `style_string`; validate lightly here (full diagnostics come
            // from `j2v-css` at load time).
            if let Some(s) = style_val.as_str() {
                if s.contains("{{") || s.contains("${") {
                    return;
                }
                // Basic sanity: must contain at least one ':'.
                if !s.contains(':') && !s.trim().is_empty() {
                    issues.push(ValidationError {
                        path: ptr.to_rfc6902(),
                        message: format!("Style string '{s}' has no declarations (expected 'prop: value; ...')"),
                        severity: ValidationSeverity::Error,
                        suggestion: Some("Provide style as an object or CSS string: {\"style\": \"color: #fff; fontSize: 24px\"}".to_string()),
                        scene: scene.map(|s| s.to_string()),
                        scene_index,
                        node_id: node_id.map(|s| s.to_string()),
                        node_tag: node_tag.map(|s| s.to_string()),
                    });
                }
                return;
            }
            issues.push(ValidationError {
                path: ptr.to_rfc6902(),
                message: "Expected 'style' to be a JSON object of CSS properties or a CSS declaration string".to_string(),
                severity: ValidationSeverity::Error,
                suggestion: Some("Provide style as an object: {\"style\": {\"fontSize\": 24, \"color\": \"#ffffff\"}} or string: {\"style\": \"font-size: 24px; color: #fff\"}".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
            });
            return;
        }
    };

    for (key, val) in map {
        let prop_ptr = ptr.join(key);

        // 1. Check for kebab-case or snake_case
        if key.contains('-') || key.contains('_') {
            let camel = kebab_to_camel(key);
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Style property '{}' should be camelCase", key),
                severity: ValidationSeverity::Error,
                suggestion: Some(format!("Rename property to '{}'. J2V styles require camelCase naming.", camel)),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
            });
            continue;
        }

const IGNORED_OR_UNSUPPORTED_CSS_PROPERTIES: &[(&str, &str)] = &[
    ("pointerEvents", "Interactive property 'pointerEvents' is ignored in video rendering."),
    ("userSelect", "Interactive property 'userSelect' is ignored in video rendering."),
];

        // 2. Check for unsupported or unknown properties (typo detection)
        if let Some((_, reason)) = IGNORED_OR_UNSUPPORTED_CSS_PROPERTIES.iter().find(|(p, _)| *p == key.as_str()) {
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Style property '{}' is not supported by the native engine", key),
                severity: ValidationSeverity::Warning,
                suggestion: Some(reason.to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
            });
        } else if !KNOWN_CSS_PROPERTIES.contains(&key.as_str()) {
            let suggestion = if let Some(best) = find_best_match(key, KNOWN_CSS_PROPERTIES, 3) {
                Some(format!("Did you mean '{}'? Property names must match camelCase CSS.", best))
            } else {
                Some("Remove or correct this unrecognized style property.".to_string())
            };

            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Unrecognized style property '{}'", key),
                severity: ValidationSeverity::Warning,
                suggestion,
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
            });
        }

        // 3. Check for transform object instead of string
        if key == "transform" && val.is_object() {
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: "Shorthand transform object is not supported".to_string(),
                severity: ValidationSeverity::Error,
                suggestion: Some("Use a single CSS transform string: \"transform\": \"translateX(100px) scale(1.2)\"".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
            });
            continue;
        }

        // 4. Check for unsupported CSS units
        if let Some(s) = val.as_str() {
            let s_trimmed = s.trim();
            for unit in UNSUPPORTED_UNITS {
                if let Some(num_str) = s_trimmed.strip_suffix(unit) {
                    if num_str.trim().parse::<f64>().is_ok() {
                        issues.push(ValidationError {
                            path: prop_ptr.clone(),
                            message: format!("Unsupported CSS unit '{}' in value \"{}\"", unit, s),
                            severity: ValidationSeverity::Error,
                            suggestion: Some(format!("Unit '{}' cannot be resolved by the layout engine. Use px (e.g. \"32px\" or 32), percentage (e.g. \"50%\"), or a supported relative unit (em, rem, vh, vw, vmin, vmax).", unit)),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: node_tag.map(|s| s.to_string()),
                        });
                        break;
                    }
                }
            }
        }
    }
}
