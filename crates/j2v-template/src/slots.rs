//! `<slot>` placeholder extraction and splicing.
//!
//! - Inside a template: `{ "tag": "slot", "attrs": { "name": "header" } }`
//!   (or `"name": "header"`, or bare `{ "tag": "slot" }` = default slot).
//!   Any `children` on the `<slot>` node are fallback content used when the
//!   caller provides nothing for that slot.
//! - In the caller: any child may carry `"slot": "header"` (field or inside
//!   `attrs`) to target a named slot; `{ "tag": "slot", "name": "header",
//!   "children": [...] }` groups several nodes into one slot. Children
//!   without a slot designation go to `"default"` (or `"body"` when the
//!   template declares a single `body` slot and no `default` slot).

use std::collections::HashMap;

use serde_json::Value;

use crate::error::{TemplateError, TemplateResult};
use crate::schema::{caller_slot, slot_name};

/// Splits caller `children` into per-slot node lists + detects unknown slots.
pub struct SlotAssignment {
    /// slot name -> caller nodes for that slot (in document order).
    pub slots: HashMap<String, Vec<Value>>,
}

impl SlotAssignment {
    /// Groups caller children by their `slot` designation. Explicit
    /// `{tag: slot, name, children}` groups are unwrapped into the target
    /// slot. Errors on unknown slot names (with "did you mean" hints).
    pub fn from_caller_children(
        children: &[Value],
        tag: &str,
        declared: &[String],
        at: &str,
    ) -> TemplateResult<Self> {
        let mut slots: HashMap<String, Vec<Value>> = HashMap::new();
        for child in children {
            // Explicit grouping node: { "tag": "slot", "name": "x", "children": [...] }
            if child.get("tag").and_then(|t| t.as_str()) == Some("slot") {
                if let Some(name) = slot_name(child) {
                    check_slot(tag, &name, declared, at)?;
                    let group: Vec<Value> = child
                        .get("children")
                        .and_then(|c| c.as_array())
                        .cloned()
                        .unwrap_or_default();
                    slots.entry(name).or_default().extend(group);
                    continue;
                }
            }
            let name = caller_slot(child);
            // Route default-targeted children to `body` or `screen` when the template
            // declares that slot and no `default` slot. Conversely, route `screen`/`body`
            // to `default` if the template only declares `default`.
            let name = if name == "default" && !declared.iter().any(|s| s == "default") {
                if declared.iter().any(|s| s == "screen") {
                    "screen".to_string()
                } else if declared.iter().any(|s| s == "body") {
                    "body".to_string()
                } else {
                    name
                }
            } else if (name == "screen" || name == "body")
                && !declared.iter().any(|s| s == &name)
                && declared.iter().any(|s| s == "default")
            {
                "default".to_string()
            } else {
                name
            };
            check_slot(tag, &name, declared, at)?;
            slots.entry(name).or_default().push(child.clone());
        }
        Ok(SlotAssignment { slots })
    }
}

fn check_slot(tag: &str, name: &str, declared: &[String], at: &str) -> TemplateResult<()> {
    if declared.iter().any(|s| s == name) {
        return Ok(());
    }
    let candidates: Vec<&str> = declared.iter().map(|s| s.as_str()).collect();
    let suggestion = crate::error::best_match(name, &candidates, 3)
        .map(|s| format!("Did you mean slot '{}'?", s));
    Err(TemplateError::UnknownSlot {
        tag: tag.to_string(),
        slot: name.to_string(),
        defines: declared.join(", "),
        at: at.to_string(),
        suggestion,
    })
}

/// Replaces every `<slot>` placeholder in `root` (in place):
/// - known slot with caller content -> splice caller nodes in place
/// - known slot without caller content -> keep the `<slot>` node's own
///   `children` as fallback (or drop the placeholder when empty)
/// - unknown slot names inside the template itself are left as-is and
///   reported by validation (they indicate an authoring error in the
///   template file, not the caller).
pub fn splice_slots(root: &mut Value, assignment: &SlotAssignment) {
    splice_in(root, assignment);
}

/// Lenient fallback for unknown slot names: keeps children assigned to
/// known slots, and routes everything else to `default`/`body`.
impl SlotAssignment {
    pub fn lenient_route(caller_children: &[Value], declared: &[String]) -> Self {
        let mut slots: HashMap<String, Vec<Value>> = HashMap::new();
        let has_default = declared.iter().any(|s| s == "default");
        let has_body = declared.iter().any(|s| s == "body");
        for child in caller_children {
            if child.get("tag").and_then(|t| t.as_str()) == Some("slot") {
                if let Some(name) = slot_name(child) {
                    if declared.iter().any(|s| s == &name) {
                        let group: Vec<Value> = child
                            .get("children")
                            .and_then(|c| c.as_array())
                            .cloned()
                            .unwrap_or_default();
                        slots.entry(name).or_default().extend(group);
                        continue;
                    }
                }
            }
            let name = caller_slot(child);
            let routed = if declared.iter().any(|s| s == &name) {
                name
            } else if name == "default" && !has_default && has_body {
                "body".to_string()
            } else if has_default {
                "default".to_string()
            } else if has_body {
                "body".to_string()
            } else if let Some(first) = declared.first() {
                first.clone()
            } else {
                "default".to_string()
            };
            slots.entry(routed).or_default().push(child.clone());
        }
        SlotAssignment { slots }
    }
}

fn splice_in(value: &mut Value, assignment: &SlotAssignment) {
    match value {
        Value::Object(map) => {
            // Recurse first so nested templates' slots resolve bottom-up.
            for child in map.values_mut() {
                splice_in(child, assignment);
            }
            if let Some(children) = map.get_mut("children").and_then(|c| c.as_array_mut()) {
                let mut spliced: Vec<Value> = Vec::with_capacity(children.len());
                for child in children.drain(..) {
                    if child.get("tag").and_then(|t| t.as_str()) == Some("slot") {
                        let name = slot_name(&child).unwrap_or_else(|| "default".to_string());
                        if let Some(provided) = assignment.slots.get(&name) {
                            spliced.extend(provided.iter().cloned());
                        } else if let Some(fallback) =
                            child.get("children").and_then(|c| c.as_array())
                        {
                            spliced.extend(fallback.iter().cloned());
                        }
                        // else: placeholder with no fallback -> dropped.
                    } else {
                        spliced.push(child);
                    }
                }
                *children = spliced;
            }
        }
        Value::Array(items) => {
            for item in items {
                splice_in(item, assignment);
            }
        }
        _ => {}
    }
}
