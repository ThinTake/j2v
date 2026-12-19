use serde_json::Value;

use super::fuzzy::{find_best_match, kebab_to_camel, KNOWN_CSS_PROPERTIES};
use super::issue::{format_node_label, ValidationError, ValidationSeverity};
use super::pointer::JsonPointer;

/// Units with a defined resolution in the engine (length, angle, time,
/// frequency, and flex units). A bare `<number><unit>` value whose unit is
/// not in this list (e.g. `12foo`) is a validation error.
const SUPPORTED_UNITS: &[&str] = &[
    "px", "%", "em", "rem", "vh", "vw", "vmin", "vmax", "ch", "ex", "lh", "rlh", "in", "cm",
    "mm", "q", "pt", "pc", "deg", "rad", "grad", "turn", "s", "ms", "hz", "khz", "fr", "dpi",
    "dpcm", "dppx", "x",
];

fn trailing_unit(s: &str) -> Option<(&str, &str)> {
    let trimmed = s.trim();
    let suffix_start = trimmed
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_ascii_alphabetic() || *c == '%')
        .last()
        .map(|(i, _)| i)?;
    if suffix_start == 0 {
        return None;
    }
    let (number, unit) = trimmed.split_at(suffix_start);
    if number.trim().parse::<f64>().is_ok() {
        Some((number, unit))
    } else {
        None
    }
}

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

        // Custom CSS properties (`--token`) are valid in style objects.
        if key.trim().starts_with("--") {
            continue;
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
        if name.starts_with("--") {
            continue;
        }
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
        if value.contains("{{")
            || value.contains("${")
            || value.contains("var(--")
            || crate::runtime_ctx::contains_el_fn(value)
        {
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
    // CSS-wide keywords (`inherit`, `initial`, … and `all: unset`) are
    // valid values for any property and carry no unit to check.
    if crate::style::parse_css_wide_keyword(s_trimmed).is_some() {
        return;
    }
    if crate::css_math::contains_deferred_css_fn(s_trimmed) {
        return;
    }
    let node_label = format_node_label(node_tag, node_id);
    if let Some((_, unit)) = trailing_unit(s_trimmed) {
        let unit_lc = unit.to_ascii_lowercase();
        if SUPPORTED_UNITS.contains(&unit_lc.as_str()) {
            return;
        }
        let message = if node_tag.is_some() || node_id.is_some() {
            format!("Unsupported CSS unit '{}' in value \"{}\" on {}", unit, s, node_label)
        } else {
            format!("Unsupported CSS unit '{}' in value \"{}\"", unit, s)
        };
        issues.push(ValidationError {
            path: prop_path.to_string(),
            message,
            severity: ValidationSeverity::Error,
            suggestion: Some(format!("Unit '{}' cannot be resolved by the layout engine. Use px (e.g. \"32px\" or 32), percentage (e.g. \"50%\"), or a supported relative unit (em, rem, vh, vw, vmin, vmax, ch, ex, lh, rlh) or absolute unit (in, cm, mm, q, pt, pc).", unit)),
            scene: scene.map(|s| s.to_string()),
            scene_index,
            node_id: node_id.map(|s| s.to_string()),
            node_tag: node_tag.map(|s| s.to_string()),
            file: None,
        });
    }
}

/// Validates theme `guardrails` against the raw project value.
///
/// - `flatFirst == true`: warns when a node sets `boxShadow` or a
///   `linear-gradient` background.
/// - `forbiddenPairs`: warns when a node's resolved `color` matches `fg`
///   and its nearest ancestor `backgroundColor` matches `bg`.
///   The warning path is the exact RFC 6902 pointer to the node's
///   `style/color` (or `style` for string styles).
pub fn validate_theme_guardrails(root: &serde_json::Value, issues: &mut Vec<ValidationError>) {
    let theme_val = match root.get("theme") {
        None => return,
        Some(v) if v.is_null() => return,
        Some(v) => v,
    };
    let theme: crate::theme::Theme = if let Some(s) = theme_val.as_str() {
        match crate::theme::Theme::builtin(s) {
            Some(t) => t,
            None => return,
        }
    } else {
        match crate::theme::Theme::from_value(theme_val) {
            Ok(t) => t,
            Err(_) => return,
        }
    };
    let guardrails = match theme.guardrails.as_ref() {
        Some(g) => g,
        None => return,
    };
    if !guardrails.flat_first && guardrails.forbidden_pairs.is_empty() {
        return;
    }

    let scenes = match root.get("scenes").and_then(|v| v.as_array()) {
        Some(s) => s,
        None => return,
    };
    for (s_idx, scene_val) in scenes.iter().enumerate() {
        let scene_id = scene_val.get("id").and_then(|v| v.as_str());
        let mut base = JsonPointer::root();
        base.push("scenes");
        base.push_index(s_idx);
        if let Some(nodes) = scene_val.get("nodes").and_then(|v| v.as_array()) {
            walk_theme_nodes(
                nodes,
                &base,
                scene_id,
                Some(s_idx),
                &theme,
                guardrails,
                &[],
                issues,
            );
        }
    }
    if let Some(overlays) = root.get("overlays").and_then(|v| v.as_array()) {
        let mut base = JsonPointer::root();
        base.push("overlays");
        walk_theme_nodes(
            overlays,
            &base,
            None,
            None,
            &theme,
            guardrails,
            &[],
            issues,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_theme_nodes(
    nodes: &[serde_json::Value],
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    theme: &crate::theme::Theme,
    guardrails: &crate::theme::Guardrails,
    ancestors: &[AncestorColors],
    issues: &mut Vec<ValidationError>,
) {
    for (i, node_val) in nodes.iter().enumerate() {
        let mut node_ptr = ptr.clone();
        // `ptr` already ends with "nodes" (scene) or is "overlays".
        if ptr.to_rfc6902().ends_with("overlays") {
            node_ptr.push_index(i);
        } else {
            node_ptr.push("nodes");
            node_ptr.push_index(i);
        }
        let obj = match node_val.as_object() {
            Some(o) => o,
            None => continue,
        };
        let node_id = obj.get("id").and_then(|v| v.as_str());
        let node_tag = obj.get("tag").and_then(|v| v.as_str());
        let node_label = format_node_label(node_tag, node_id);

        let (inline_fg, inline_bg, inline_bg_image, has_shadow, style_is_string) =
            inline_style_colors(obj.get("style"));
        let themed_fg = themed_color(obj, theme, true).or(inline_fg.clone());
        let themed_bg = themed_color(obj, theme, false).or(inline_bg.clone());

        // flatFirst: boxShadow or linear-gradient.
        if guardrails.flat_first {
            let has_gradient = inline_bg
                .as_deref()
                .is_some_and(|s| s.to_ascii_lowercase().contains("linear-gradient"))
                || inline_bg_image
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains("linear-gradient"));
            if has_shadow || has_gradient {
                let path = if style_is_string {
                    node_ptr.join("style")
                } else if has_shadow {
                    ptr_style_prop(&node_ptr, "boxShadow")
                } else {
                    ptr_style_prop(&node_ptr, "backgroundImage")
                };
                issues.push(ValidationError {
                    path,
                    message: format!(
                        "Theme guardrail 'flatFirst' violated on {}: avoid shadows and gradients for a flat design system",
                        node_label
                    ),
                    severity: ValidationSeverity::Warning,
                    suggestion: Some(
                        "Remove 'boxShadow' / 'linear-gradient' or disable 'guardrails.flatFirst' in the theme."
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

        // forbiddenPairs: fg = node resolved color, bg = nearest ancestor bg.
        if !guardrails.forbidden_pairs.is_empty() {
            let fg_resolved = themed_fg
                .clone()
                .or(inline_fg.clone())
                .or_else(|| nearest_ancestor_color(ancestors));
            if let Some(fg) = fg_resolved.as_deref() {
                let bg = nearest_ancestor_bg(ancestors)
                    .or(themed_bg.clone())
                    .or(inline_bg.clone());
                if let Some(bg) = bg.as_deref() {
                    for pair in &guardrails.forbidden_pairs {
                        if eq_color(fg, &pair.fg) && eq_color(bg, &pair.bg) {
                            let path = if style_is_string {
                                node_ptr.join("style")
                            } else {
                                ptr_style_prop(&node_ptr, "color")
                            };
                            let reason = pair.reason.clone().unwrap_or_else(|| {
                                format!(
                                    "avoid '{}' on '{}'",
                                    pair.fg, pair.bg
                                )
                            });
                            issues.push(ValidationError {
                                path,
                                message: format!(
                                    "Theme guardrail forbidden pair on {}: '{}' on '{}' — {}",
                                    node_label, pair.fg, pair.bg, reason
                                ),
                                severity: ValidationSeverity::Warning,
                                suggestion: Some(reason),
                                scene: scene.map(|s| s.to_string()),
                                scene_index,
                                node_id: node_id.map(|s| s.to_string()),
                                node_tag: node_tag.map(|s| s.to_string()),
                                file: None,
                            });
                        }
                    }
                }
            }
        }

        // Descend with this node's bg/color pushed for children.
        let mut child_ancestors = ancestors.to_vec();
        child_ancestors.push(AncestorColors {
            color: themed_fg.clone().or(inline_fg.clone()),
            background: themed_bg.clone().or(inline_bg.clone()).or(inline_bg_image.clone()),
        });
        if let Some(children) = obj.get("children").and_then(|v| v.as_array()) {
            // Children pointer base is the node itself: `/.../N/children`.
            let mut child_base = node_ptr.clone();
            child_base.push("children");
            // walk_theme_nodes expects base ending with "children"-parent?
            // Re-enter with a synthetic wrapper: iterate manually.
            for (c_idx, child) in children.iter().enumerate() {
                let mut c_ptr = child_base.clone();
                c_ptr.push_index(c_idx);
                if let Some(c_obj) = child.as_object() {
                    // Reuse single-node logic via a one-element slice with
                    // a pointer prefix that already includes the index.
                    let _ = c_obj;
                    walk_single_theme_node(
                        child,
                        &c_ptr,
                        scene,
                        scene_index,
                        theme,
                        guardrails,
                        &child_ancestors,
                        issues,
                    );
                    if let Some(grand) = child.get("children").and_then(|v| v.as_array()) {
                        // Recurse deeper: grandchildren live under c_ptr/children.
                        let mut g_base = c_ptr.clone();
                        g_base.push("children");
                        walk_theme_children_raw(
                            grand,
                            &g_base,
                            scene,
                            scene_index,
                            theme,
                            guardrails,
                            &{
                                let mut v = child_ancestors.clone();
                                let (cf, cb, cbi, _, _) =
                                    inline_style_colors(c_obj.get("style"));
                                let tf = themed_color_map(c_obj, theme, true).or(cf);
                                let tb = themed_color_map(c_obj, theme, false)
                                    .or(cb.clone())
                                    .or(cbi);
                                v.push(AncestorColors {
                                    color: tf,
                                    background: tb.or(cb),
                                });
                                v
                            },
                            issues,
                        );
                    }
                }
            }
        }
    }
}

#[derive(Debug, Clone, Default)]
struct AncestorColors {
    color: Option<String>,
    background: Option<String>,
}

fn nearest_ancestor_bg(ancestors: &[AncestorColors]) -> Option<String> {
    ancestors.iter().rev().find_map(|a| a.background.clone())
}

fn nearest_ancestor_color(ancestors: &[AncestorColors]) -> Option<String> {
    ancestors.iter().rev().find_map(|a| a.color.clone())
}

/// Single node check when the pointer already includes the node index.
#[allow(clippy::too_many_arguments)]
fn walk_single_theme_node(
    node_val: &serde_json::Value,
    node_ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    theme: &crate::theme::Theme,
    guardrails: &crate::theme::Guardrails,
    ancestors: &[AncestorColors],
    issues: &mut Vec<ValidationError>,
) {
    let obj = match node_val.as_object() {
        Some(o) => o,
        None => return,
    };
    let node_id = obj.get("id").and_then(|v| v.as_str());
    let node_tag = obj.get("tag").and_then(|v| v.as_str());
    let node_label = format_node_label(node_tag, node_id);
    let (inline_fg, inline_bg, inline_bg_image, has_shadow, style_is_string) =
        inline_style_colors(obj.get("style"));
    let themed_fg = themed_color(obj, theme, true).or(inline_fg.clone());
    let themed_bg = themed_color(obj, theme, false).or(inline_bg.clone());

    if guardrails.flat_first {
        let has_gradient = inline_bg
            .as_deref()
            .is_some_and(|s| s.to_ascii_lowercase().contains("linear-gradient"))
            || inline_bg_image
                .as_deref()
                .is_some_and(|s| s.to_ascii_lowercase().contains("linear-gradient"));
        if has_shadow || has_gradient {
            let path = if style_is_string {
                node_ptr.join("style")
            } else if has_shadow {
                ptr_style_prop(node_ptr, "boxShadow")
            } else {
                ptr_style_prop(node_ptr, "backgroundImage")
            };
            issues.push(ValidationError {
                path,
                message: format!(
                    "Theme guardrail 'flatFirst' violated on {}: avoid shadows and gradients for a flat design system",
                    node_label
                ),
                severity: ValidationSeverity::Warning,
                suggestion: Some(
                    "Remove 'boxShadow' / 'linear-gradient' or disable 'guardrails.flatFirst' in the theme."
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

    if !guardrails.forbidden_pairs.is_empty() {
        let fg_resolved = themed_fg
            .clone()
            .or(inline_fg.clone())
            .or_else(|| nearest_ancestor_color(ancestors));
        if let Some(fg) = fg_resolved.as_deref() {
            let bg = nearest_ancestor_bg(ancestors)
                .or(themed_bg.clone())
                .or(inline_bg.clone());
            if let Some(bg) = bg.as_deref() {
                for pair in &guardrails.forbidden_pairs {
                    if eq_color(fg, &pair.fg) && eq_color(bg, &pair.bg) {
                        let path = if style_is_string {
                            node_ptr.join("style")
                        } else {
                            ptr_style_prop(node_ptr, "color")
                        };
                        let reason = pair.reason.clone().unwrap_or_else(|| {
                            format!("avoid '{}' on '{}'", pair.fg, pair.bg)
                        });
                        issues.push(ValidationError {
                            path,
                            message: format!(
                                "Theme guardrail forbidden pair on {}: '{}' on '{}' — {}",
                                node_label, pair.fg, pair.bg, reason
                            ),
                            severity: ValidationSeverity::Warning,
                            suggestion: Some(reason),
                            scene: scene.map(|s| s.to_string()),
                            scene_index,
                            node_id: node_id.map(|s| s.to_string()),
                            node_tag: node_tag.map(|s| s.to_string()),
                            file: None,
                        });
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn walk_theme_children_raw(
    children: &[serde_json::Value],
    base: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    theme: &crate::theme::Theme,
    guardrails: &crate::theme::Guardrails,
    ancestors: &[AncestorColors],
    issues: &mut Vec<ValidationError>,
) {
    for (i, child) in children.iter().enumerate() {
        let mut c_ptr = base.clone();
        c_ptr.push_index(i);
        walk_single_theme_node(
            child,
            &c_ptr,
            scene,
            scene_index,
            theme,
            guardrails,
            ancestors,
            issues,
        );
        if let Some(obj) = child.as_object() {
            if let Some(grand) = obj.get("children").and_then(|v| v.as_array()) {
                let mut g_base = c_ptr.clone();
                g_base.push("children");
                let mut next_anc = ancestors.to_vec();
                let (cf, cb, cbi, _, _) = inline_style_colors(obj.get("style"));
                let tf = themed_color_map(obj, theme, true).or(cf);
                let tb = themed_color_map(obj, theme, false)
                    .or(cb.clone())
                    .or(cbi);
                next_anc.push(AncestorColors {
                    color: tf,
                    background: tb.or(cb),
                });
                walk_theme_children_raw(
                    grand,
                    &g_base,
                    scene,
                    scene_index,
                    theme,
                    guardrails,
                    &next_anc,
                    issues,
                );
            }
        }
    }
}

fn inline_style_colors(
    style: Option<&serde_json::Value>,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
    bool,
) {
    match style {
        None => (None, None, None, false, false),
        Some(serde_json::Value::String(s)) => {
            let lower = s.to_ascii_lowercase();
            let has_shadow = lower.contains("box-shadow");
            // String styles: try to extract color/background tokens coarsely.
            (None, None, None, has_shadow, true)
        }
        Some(serde_json::Value::Object(map)) => {
            let fg = map
                .get("color")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let bg = map
                .get("backgroundColor")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .or_else(|| {
                    map.get("background")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                });
            let bg_image = map
                .get("backgroundImage")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let has_shadow = map.get("boxShadow").is_some_and(|v| {
                v.as_str().is_some_and(|s| !s.trim().is_empty())
                    || v.is_object()
            });
            (fg, bg, bg_image, has_shadow, false)
        }
        _ => (None, None, None, false, false),
    }
}

fn themed_color(
    obj: &serde_json::Map<String, serde_json::Value>,
    theme: &crate::theme::Theme,
    foreground: bool,
) -> Option<String> {
    themed_color_map(obj, theme, foreground)
}

fn themed_color_map(
    obj: &serde_json::Map<String, serde_json::Value>,
    theme: &crate::theme::Theme,
    foreground: bool,
) -> Option<String> {
    // Inline always wins; theme is only a fallback when inline is absent.
    let style_obj = obj.get("style").and_then(|v| v.as_object());
    if foreground {
        if style_obj.is_some_and(|m| m.contains_key("color")) {
            return None;
        }
        if let Some(role) = obj.get("role").and_then(|v| v.as_str()) {
            if let Some(st) = theme.role_style(role.trim()) {
                if let Some(c) = st.color {
                    return Some(c.to_string());
                }
            }
        }
        if let Some(surface) = obj.get("surface").and_then(|v| v.as_str()) {
            if let Some(st) = theme.surface_style(surface.trim()) {
                if let Some(c) = st.color {
                    return Some(c.to_string());
                }
            }
        }
    } else {
        let has_bg = style_obj.is_some_and(|m| {
            m.contains_key("backgroundColor")
                || m.contains_key("background")
                || m.contains_key("backgroundImage")
        });
        if has_bg {
            return None;
        }
        if let Some(surface) = obj.get("surface").and_then(|v| v.as_str()) {
            if let Some(st) = theme.surface_style(surface.trim()) {
                if let Some(c) = st.background_color {
                    return Some(c.to_string());
                }
            }
        }
        if let Some(role) = obj.get("role").and_then(|v| v.as_str()) {
            if let Some(st) = theme.role_style(role.trim()) {
                if let Some(c) = st.background_color {
                    return Some(c.to_string());
                }
            }
        }
    }
    None
}

fn ptr_style_prop(base: &JsonPointer, prop: &str) -> String {
    let mut p = base.clone();
    p.push("style");
    p.push(prop);
    p.to_rfc6902()
}

fn eq_color(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

#[cfg(test)]
mod theme_guardrail_tests {
    use super::*;

    fn report_for(root: serde_json::Value) -> Vec<ValidationError> {
        let mut issues = Vec::new();
        validate_theme_guardrails(&root, &mut issues);
        issues
    }

    #[test]
    fn forbidden_pairs_triggers_a_warning_with_exact_rfc6902_pointer() {
        let root = serde_json::json!({
            "theme": {
                "name": "studio-flat",
                "colors": { "primary": "#2563EB", "surfaceDark": "#090D16" },
                "guardrails": {
                    "flatFirst": false,
                    "forbiddenPairs": [
                        { "fg": "#2563EB", "bg": "#090D16", "reason": "Use #FFFFFF or #F97316 on dark surfaces" }
                    ]
                }
            },
            "scenes": [{
                "id": "s",
                "nodes": [
                    { "tag": "div", "id": "bg", "style": { "backgroundColor": "#090D16" }, "children": [
                        { "tag": "text", "id": "t", "style": { "color": "#2563EB" } }
                    ]}
                ]
            }]
        });
        let issues = report_for(root);
        assert_eq!(issues.len(), 1, "expected one forbidden-pair warning, got {issues:?}");
        assert_eq!(issues[0].path, "/scenes/0/nodes/0/children/0/style/color");
        assert!(issues[0].message.contains("Use #FFFFFF or #F97316 on dark surfaces"));
        assert_eq!(issues[0].severity, ValidationSeverity::Warning);
    }

    #[test]
    fn flat_first_warns_on_box_shadow_and_gradient() {
        let root = serde_json::json!({
            "theme": {
                "name": "t",
                "guardrails": { "flatFirst": true, "forbiddenPairs": [] }
            },
            "scenes": [{
                "id": "s",
                "nodes": [
                    { "tag": "div", "id": "a", "style": { "boxShadow": "0 4px 12px rgba(0,0,0,0.5)" } },
                    { "tag": "div", "id": "b", "style": { "backgroundImage": "linear-gradient(red, blue)" } }
                ]
            }]
        });
        let issues = report_for(root);
        assert_eq!(issues.len(), 2, "got {issues:?}");
        assert_eq!(issues[0].path, "/scenes/0/nodes/0/style/boxShadow");
    }
}
