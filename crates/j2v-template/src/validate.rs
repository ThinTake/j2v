//! Template-aware validation for `j2v validate`.
//!
//! Checks template *usage* in the raw (pre-expansion) project JSON against
//! the loaded registry: unknown tags, missing required props, prop type
//! mismatches, unknown props, and unknown slots. Emits
//! [`j2v_types::ValidationError`] values that plug straight into the
//! existing diagnostic pipeline.

use std::collections::HashSet;

use serde_json::Value;

use j2v_types::validator::KNOWN_TAGS;
use j2v_types::{format_node_label, JsonPointer, ValidationError, ValidationSeverity};

use crate::registry::TemplateRegistry;
use crate::schema::{caller_slot, slot_name, PropType};

/// Validates template usages in the raw project JSON. `scenes` must already
/// be bundled (external `$ref`s inlined) but NOT template-expanded.
pub fn check_template_usage(raw: &Value, registry: &TemplateRegistry) -> Vec<ValidationError> {
    let mut issues = Vec::new();
    let scenes = match raw.get("scenes").and_then(|s| s.as_array()) {
        Some(s) => s,
        None => return issues,
    };
    let mut seen_tags: HashSet<String> = HashSet::new();
    for (s_idx, scene) in scenes.iter().enumerate() {
        let scene_id = scene.get("id").and_then(|v| v.as_str());
        let mut ptr = JsonPointer::root();
        ptr.push("scenes");
        ptr.push_index(s_idx);
        if let Some(nodes) = scene.get("nodes").and_then(|n| n.as_array()) {
            // Top-level slot designations have no parent template to fill.
            for (n_idx, node) in nodes.iter().enumerate() {
                let name = slot_designation(node);
                if let Some(slot) = name {
                    issues.push(mk(
                        format!("/scenes/{}/nodes/{}/slot", s_idx, n_idx),
                        format!("Slot '{}' has no effect: top-level nodes have no parent template to fill", slot),
                        ValidationSeverity::Warning,
                        Some("Remove the 'slot' designation, or move this node inside a template instance's children.".to_string()),
                        scene_id,
                        Some(s_idx),
                        node.get("id").and_then(|v| v.as_str()),
                        node.get("tag").and_then(|v| v.as_str()),
                    ));
                }
            }
            ptr.push("nodes");
            for (n_idx, node) in nodes.iter().enumerate() {
                ptr.push_index(n_idx);
                check_node(node, &ptr, scene_id, Some(s_idx), registry, &mut seen_tags, &mut issues);
                ptr.pop();
            }
            ptr.pop();
        }
    }
    if let Some(overlays) = raw.get("overlays").and_then(|o| o.as_array()) {
        let mut ptr = JsonPointer::root();
        ptr.push("overlays");
        for (o_idx, node) in overlays.iter().enumerate() {
            let name = slot_designation(node);
            if let Some(slot) = name {
                issues.push(mk(
                    format!("/overlays/{}/slot", o_idx),
                    format!("Slot '{}' has no effect: top-level nodes have no parent template to fill", slot),
                    ValidationSeverity::Warning,
                    Some("Remove the 'slot' designation, or move this node inside a template instance's children.".to_string()),
                    None,
                    None,
                    node.get("id").and_then(|v| v.as_str()),
                    node.get("tag").and_then(|v| v.as_str()),
                ));
            }
        }
        for (o_idx, node) in overlays.iter().enumerate() {
            ptr.push_index(o_idx);
            check_node(node, &ptr, None, None, registry, &mut seen_tags, &mut issues);
            ptr.pop();
        }
    }
    issues
}

#[allow(clippy::too_many_arguments)]
fn check_node(
    node_val: &Value,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    registry: &TemplateRegistry,
    seen_tags: &mut HashSet<String>,
    issues: &mut Vec<ValidationError>,
) {
    let obj = match node_val.as_object() {
        Some(o) => o,
        None => return,
    };
    let tag = match obj.get("tag").and_then(|v| v.as_str()) {
        Some(t) => t,
        None => return,
    };
    let node_id = obj.get("id").and_then(|v| v.as_str());

    let loaded = match registry.get(tag) {
        Some(l) => l,
        None => {
            // Not a template — still recurse into children (templates can be
            // nested at any depth).
            warn_dead_slots(obj, ptr, scene, scene_index, node_id, Some(tag), issues);
            recurse_children(obj, ptr, scene, scene_index, registry, seen_tags, issues, tag, node_id);
            // Unknown tags are reported by the core validator with fuzzy
            // matching; here we only add template-aware hints when the tag
            // is close to a known template. Native engine tags never warn
            // here (e.g. `compare` is close to builtin template `computer`
            // but is a first-class node).
            if !KNOWN_TAGS.contains(&tag) && !seen_tags.contains(tag) {
                seen_tags.insert(tag.to_string());
                if let Some(similar) = registry.suggest(tag) {
                    issues.push(mk(
                        ptr.join("tag"),
                        format!("Unknown node tag '{}'", tag),
                        ValidationSeverity::Warning,
                        Some(format!(
                            "Did you mean template '{}' (from {})? Custom tags must match a template in \"templates\" or templates/.",
                            similar,
                            registry.get(&similar).map(|t| t.source.clone()).unwrap_or_default()
                        )),
                        scene,
                        scene_index,
                        node_id,
                        Some(tag),
                    ));
                }
            }
            return;
        }
    };

    // ---- known template usage ----
    let template_label = format_node_label(Some(tag), node_id);
    let mut props = serde_json::Map::new();
    for key in ["props", "attrs"] {
        if let Some(o) = obj.get(key).and_then(|v| v.as_object()) {
            for (k, v) in o {
                if k == "slot" {
                    continue;
                }
                props.insert(k.clone(), v.clone());
            }
        }
    }

    // Required props + type checks.
    for (name, spec) in &loaded.def.props {
        match props.get(name) {
            None if spec.required => {
                issues.push(mk(
                    ptr.join("attrs"),
                    format!(
                        "Template {} missing required prop '{}' (expected {})",
                        template_label,
                        name,
                        spec.prop_type.name()
                    ),
                    ValidationSeverity::Error,
                    Some(format!(
                        "Add \"{}\": ... inside \"attrs\" (defined in {}).",
                        name, loaded.def.path
                    )),
                    scene,
                    scene_index,
                    node_id,
                    Some(tag),
                ));
            }
            Some(v) if !spec.prop_type.matches(v) => {
                issues.push(mk(
                    format!("{}/attrs/{}", ptr.to_rfc6902(), name),
                    format!(
                        "Template {} prop '{}' expects {} but got {}",
                        template_label,
                        name,
                        spec.prop_type.name(),
                        PropType::json_kind(v)
                    ),
                    ValidationSeverity::Error,
                    Some(format!(
                        "Check the prop type in {} (expected {}).",
                        loaded.def.path,
                        spec.prop_type.name()
                    )),
                    scene,
                    scene_index,
                    node_id,
                    Some(tag),
                ));
            }
            _ => {}
        }
    }

    // Unknown props (warning with suggestion).
    let declared: Vec<&str> = loaded.def.props.keys().map(|s| s.as_str()).collect();
    for key in props.keys() {
        if !loaded.def.props.contains_key(key) {
            let suggestion =
                crate::error::best_match(key, &declared, 3).map(|s| format!("Did you mean '{}'?", s));
            issues.push(mk(
                format!("{}/attrs/{}", ptr.to_rfc6902(), key),
                format!("Unknown prop '{}' passed to template {}", key, template_label),
                ValidationSeverity::Warning,
                Some(format!(
                    "Template {} declares props: [{}].{}",
                    template_label,
                    declared.join(", "),
                    suggestion.map(|s| format!(" {}", s)).unwrap_or_default()
                )),
                scene,
                scene_index,
                node_id,
                Some(tag),
            ));
        }
    }

    // Unknown slots (warning with suggestion).
    let declared_slots = loaded.def.declared_slots();
    if let Some(children) = obj.get("children").and_then(|c| c.as_array()) {
        for (c_idx, child) in children.iter().enumerate() {
            // Explicit slot groups.
            if child.get("tag").and_then(|t| t.as_str()) == Some("slot") {
                if let Some(name) = slot_name(child) {
                    if !declared_slots.iter().any(|s| s == &name) {
                        let cands: Vec<&str> =
                            declared_slots.iter().map(|s| s.as_str()).collect();
                        let suggestion = crate::error::best_match(&name, &cands, 3)
                            .map(|s| format!("Did you mean slot '{}'?", s));
                        issues.push(mk(
                            format!("{}/children/{}", ptr.to_rfc6902(), c_idx),
                            format!(
                                "Unknown slot '{}' on template {} (defines slots: [{}])",
                                name,
                                template_label,
                                declared_slots.join(", ")
                            ),
                            ValidationSeverity::Warning,
                            suggestion,
                            scene,
                            scene_index,
                            node_id,
                            Some(tag),
                        ));
                    }
                }
                continue;
            }
            let name = caller_slot(child);
            let routed = if name == "default"
                && !declared_slots.iter().any(|s| s == "default")
                && declared_slots.iter().any(|s| s == "body")
            {
                "body".to_string()
            } else {
                name
            };
            if !declared_slots.iter().any(|s| s == &routed) {
                let cands: Vec<&str> = declared_slots.iter().map(|s| s.as_str()).collect();
                let suggestion = crate::error::best_match(&routed, &cands, 3)
                    .map(|s| format!("Did you mean slot '{}'?", s));
                issues.push(mk(
                    format!("{}/children/{}", ptr.to_rfc6902(), c_idx),
                    format!(
                        "Unknown slot '{}' on template {} (defines slots: [{}])",
                        routed,
                        template_label,
                        declared_slots.join(", ")
                    ),
                    ValidationSeverity::Warning,
                    suggestion,
                    scene,
                    scene_index,
                    node_id,
                    Some(tag),
                ));
            }
        }
    }

    recurse_children(obj, ptr, scene, scene_index, registry, seen_tags, issues, tag, node_id);
}

#[allow(clippy::too_many_arguments)]
fn recurse_children(
    obj: &serde_json::Map<String, Value>,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    registry: &TemplateRegistry,
    seen_tags: &mut HashSet<String>,
    issues: &mut Vec<ValidationError>,
    _tag: &str,
    _node_id: Option<&str>,
) {
    if let Some(children) = obj.get("children").and_then(|c| c.as_array()) {
        let mut child_ptr = ptr.clone();
        child_ptr.push("children");
        for (i, child) in children.iter().enumerate() {
            child_ptr.push_index(i);
            check_node(child, &child_ptr, scene, scene_index, registry, seen_tags, issues);
            child_ptr.pop();
        }
    }
}

/// `slot` designation of a caller child (explicit field, `attrs.slot`,
/// or `{tag: slot, name}` group naming a target slot). `None` when the
/// child targets no slot.
fn slot_designation(child: &Value) -> Option<String> {
    let obj = child.as_object()?;
    if obj.get("tag").and_then(|t| t.as_str()) == Some("slot") {
        // Explicit group: always a slot routing (name or default).
        return Some(slot_name(child).unwrap_or_else(|| "default".to_string()));
    }
    if obj.contains_key("slot") {
        return slot_name(child);
    }
    if let Some(attrs) = obj.get("attrs").and_then(|v| v.as_object()) {
        if attrs.contains_key("slot") {
            return slot_name(child);
        }
    }
    None
}

/// Warns when children carry `slot` designations but their parent is not a
/// template instance (the routing is dead config).
#[allow(clippy::too_many_arguments)]
fn warn_dead_slots(
    obj: &serde_json::Map<String, Value>,
    ptr: &JsonPointer,
    scene: Option<&str>,
    scene_index: Option<usize>,
    _node_id: Option<&str>,
    node_tag: Option<&str>,
    issues: &mut Vec<ValidationError>,
) {
    if let Some(children) = obj.get("children").and_then(|c| c.as_array()) {
        for (c_idx, child) in children.iter().enumerate() {
            if let Some(slot) = slot_designation(child) {
                issues.push(mk(
                    format!("{}/children/{}", ptr.to_rfc6902(), c_idx),
                    format!(
                        "Slot '{}' has no effect: parent <{}> is not a template instance",
                        slot,
                        node_tag.unwrap_or("node")
                    ),
                    ValidationSeverity::Warning,
                    Some(
                        "Remove the 'slot' designation, or move this node inside a template instance's children.".to_string(),
                    ),
                    scene,
                    scene_index,
                    child.get("id").and_then(|v| v.as_str()),
                    child.get("tag").and_then(|v| v.as_str()),
                ));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn mk(
    path: String,
    message: String,
    severity: ValidationSeverity,
    suggestion: Option<String>,
    scene: Option<&str>,
    scene_index: Option<usize>,
    node_id: Option<&str>,
    node_tag: Option<&str>,
) -> ValidationError {
    ValidationError {
        path,
        message,
        severity,
        suggestion,
        scene: scene.map(|s| s.to_string()),
        scene_index,
        node_id: node_id.map(|s| s.to_string()),
        node_tag: node_tag.map(|s| s.to_string()),
        file: None,
    }
}
