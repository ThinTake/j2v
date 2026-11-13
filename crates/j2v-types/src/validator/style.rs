use serde_json::Value;

use super::fuzzy::{find_best_match, kebab_to_camel, KNOWN_CSS_PROPERTIES};
use super::issue::{format_node_label, ValidationError, ValidationSeverity};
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
    let node_label = format_node_label(node_tag, node_id);

    let map = match style_val.as_object() {
        Some(m) => m,
        None => {
            // Dual inline format: string declarations are parsed by
            // `style_string` at load time. Validate declaration-by-declaration
            // so typos get the same guidance as the object form (kebab-case
            // is legal in strings, unlike in objects).
            if let Some(s) = style_val.as_str() {
                validate_style_string(
                    s, ptr, scene, scene_index, node_id, node_tag, issues,
                );
                return;
            }
            issues.push(ValidationError {
                path: ptr.to_rfc6902(),
                message: format!("Expected 'style' on {} to be a JSON object of CSS properties or a CSS declaration string", node_label),
                severity: ValidationSeverity::Error,
                suggestion: Some("Provide style as an object: {\"style\": {\"fontSize\": 24, \"color\": \"#ffffff\"}} or string: {\"style\": \"font-size: 24px; color: #fff\"}".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
            return;
        }
    };

    for (key, val) in map {
        let prop_ptr = ptr.join(key);

        // 0. Check for leading/trailing whitespace
        if key != key.trim() {
            let trimmed = key.trim();
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Style property '{}' on {} has leading or trailing whitespace", key, node_label),
                severity: ValidationSeverity::Warning,
                suggestion: Some(format!("Remove whitespace from property key: use '{}' instead of '{}'.", trimmed, key)),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
        }

        // 1. Check for kebab-case or snake_case
        if key.contains('-') || key.contains('_') {
            let camel = kebab_to_camel(key);
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Style property '{}' on {} should be camelCase", key, node_label),
                severity: ValidationSeverity::Error,
                suggestion: Some(format!("Rename property to '{}'. J2V styles require camelCase naming.", camel)),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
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
                message: format!("Style property '{}' on {} is not supported by the native engine", key, node_label),
                severity: ValidationSeverity::Warning,
                suggestion: Some(reason.to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
        } else if !KNOWN_CSS_PROPERTIES.contains(&key.as_str()) {
            let suggestion = if let Some(best) = find_best_match(key, KNOWN_CSS_PROPERTIES, 3) {
                Some(format!("Did you mean '{}'? Property names must match camelCase CSS.", best))
            } else {
                Some("Remove or correct this unrecognized style property.".to_string())
            };

            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Unrecognized style property '{}' on {}", key, node_label),
                severity: ValidationSeverity::Warning,
                suggestion,
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
        }

        // 3. Check for transform object instead of string
        if key == "transform" && val.is_object() {
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Shorthand transform object on {} is not supported", node_label),
                severity: ValidationSeverity::Error,
                suggestion: Some("Use a single CSS transform string: \"transform\": \"translateX(100px) scale(1.2)\"".to_string()),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
            continue;
        }

        // 4. Check for unsupported CSS units
        if let Some(s) = val.as_str() {
            check_unsupported_units(
                s,
                &prop_ptr,
                scene,
                scene_index,
                node_id,
                node_tag,
                issues,
            );
        }
    }
}

/// Validates a CSS declaration-string style (`"color: #fff; font-size: 2em"`)
/// declaration by declaration, mirroring the object-form checks: unknown
/// property names become guidance warnings (kebab-case is legal here and is
/// normalized before lookup), unsupported units are errors. Declarations
/// carrying reactive (`={{ }}`), template (`${…}`), or `var(--…)` values
/// still get their names checked but their values are left to the hoisting
/// and computed-style passes.
fn validate_style_string(
    s: &str,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    use crate::style_string::{norm_key, split_declaration, split_declarations};

    if s.trim().is_empty() {
        return;
    }
    let node_label = format_node_label(node_tag, node_id);
    let mut any_decl = false;
    for decl in split_declarations(s) {
        let decl = decl.trim();
        if decl.is_empty() {
            continue;
        }
        let Some((raw_name, raw_value)) = split_declaration(decl) else {
            issues.push(ValidationError {
                path: ptr.to_rfc6902(),
                message: format!(
                    "Style string declaration '{decl}' on {node_label} has no ':' separator (expected 'prop: value')"
                ),
                severity: ValidationSeverity::Error,
                suggestion: Some(
                    "Write declarations as \"prop: value\" pairs separated by ';'.".to_string(),
                ),
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
            continue;
        };
        any_decl = true;
        let name = raw_name.trim();
        let value = raw_value.trim();
        if name.is_empty() {
            continue;
        }
        let prop_ptr = ptr.join(name);
        // Kebab-case is legal in strings: normalize the same way the loader
        // does, and compare case-insensitively like `find_best_match`.
        let key = norm_key(name);
        let known = KNOWN_CSS_PROPERTIES.iter().any(|k| {
            k.to_lowercase() == key.to_lowercase()
        });
        if !known {
            let suggestion = if let Some(best) = find_best_match(&key, KNOWN_CSS_PROPERTIES, 3) {
                Some(format!("Did you mean '{}'? Property names may be camelCase or kebab-case.", best))
            } else {
                Some("Remove or correct this unrecognized style property.".to_string())
            };
            issues.push(ValidationError {
                path: prop_ptr.clone(),
                message: format!("Unrecognized style property '{}' on {}", name, node_label),
                severity: ValidationSeverity::Warning,
                suggestion,
                scene: scene.map(|s| s.to_string()),
                scene_index,
                node_id: node_id.map(|s| s.to_string()),
                node_tag: node_tag.map(|s| s.to_string()),
                file: None,
            });
            continue;
        }
        // Values with placeholders are resolved later; units are unchecked.
        if value.contains("{{") || value.contains("${") || value.contains("var(--") {
            continue;
        }
        check_unsupported_units(
            value,
            &prop_ptr,
            scene,
            scene_index,
            node_id,
            node_tag,
            issues,
        );
    }
    if !any_decl {
        issues.push(ValidationError {
            path: ptr.to_rfc6902(),
            message: format!(
                "Style string '{s}' on {node_label} has no declarations (expected 'prop: value; ...')"
            ),
            severity: ValidationSeverity::Error,
            suggestion: Some(
                "Provide style as an object or CSS string: {\"style\": \"color: #fff; fontSize: 24px\"}"
                    .to_string(),
            ),
            scene: scene.map(|s| s.to_string()),
            scene_index,
            node_id: node_id.map(|s| s.to_string()),
            node_tag: node_tag.map(|s| s.to_string()),
            file: None,
        });
    }
}

/// Shared unsupported-unit check for object values and string declarations.
#[allow(clippy::too_many_arguments)]
fn check_unsupported_units(
    s: &str,
    prop_path: &str,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    let s_trimmed = s.trim();
    let node_label = format_node_label(node_tag, node_id);
    for unit in UNSUPPORTED_UNITS {
        if let Some(num_str) = s_trimmed.strip_suffix(unit) {
            if num_str.trim().parse::<f64>().is_ok() {
                let message = if node_tag.is_some() || node_id.is_some() {
                    format!("Unsupported CSS unit '{}' in value \"{}\" on {}", unit, s, node_label)
                } else {
                    format!("Unsupported CSS unit '{}' in value \"{}\"", unit, s)
                };
                issues.push(ValidationError {
                    path: prop_path.to_string(),
                    message,
                    severity: ValidationSeverity::Error,
                    suggestion: Some(format!("Unit '{}' cannot be resolved by the layout engine. Use px (e.g. \"32px\" or 32), percentage (e.g. \"50%\"), or a supported relative unit (em, rem, vh, vw, vmin, vmax).", unit)),
                    scene: scene.map(|s| s.to_string()),
                    scene_index,
                    node_id: node_id.map(|s| s.to_string()),
                    node_tag: node_tag.map(|s| s.to_string()),
                    file: None,
                });
                break;
            }
        }
    }
}
