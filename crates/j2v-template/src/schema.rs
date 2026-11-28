//! Template file schema (`templates/<tag>.json`).
//!
//! ```json
//! {
//!   "name": "ui-card",
//!   "description": "...",
//!   "props": {
//!     "title": { "type": "string", "required": true },
//!     "accent": { "type": "color", "default": "#38bdf8" }
//!   },
//!   "script": "ui-card.rhai",
//!   "inlineScript": "fn badge_bg(c) { ... }",
//!   "root": { "tag": "div", ... },
//!   "fragments": { "row_item": { "tag": "div", ... } }
//! }
//! ```

use std::collections::HashMap;

use serde_json::Value;

use crate::error::{TemplateError, TemplateResult};

/// Declared type of a template prop (used for validation + diagnostics).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropType {    String,
    Number,
    Bool,
    Color,
    Array,
    Object,
}

impl PropType {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "string" => Some(PropType::String),
            "number" => Some(PropType::Number),
            "bool" | "boolean" => Some(PropType::Bool),
            "color" => Some(PropType::Color),
            "array" => Some(PropType::Array),
            "object" | "map" => Some(PropType::Object),
            _ => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            PropType::String => "string",
            PropType::Number => "number",
            PropType::Bool => "bool",
            PropType::Color => "color",
            PropType::Array => "array",
            PropType::Object => "object",
        }
    }

    /// Human-readable JSON type name of `value` for mismatch messages.
    pub fn json_kind(value: &Value) -> &'static str {
        match value {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    /// Loose check: numbers accept numeric strings, bools accept `"true"`,
    /// colors accept any string (validated as color at render time).
    pub fn matches(&self, value: &Value) -> bool {
        match self {
            PropType::String | PropType::Color => value.is_string(),
            PropType::Number => {
                value.is_number()
                    || value
                        .as_str()
                        .map(|s| s.trim().parse::<f64>().is_ok())
                        .unwrap_or(false)
            }
            PropType::Bool => {
                value.is_boolean() || matches!(value.as_str(), Some("true") | Some("false"))
            }
            PropType::Array => value.is_array(),
            PropType::Object => value.is_object(),
        }
    }
}

/// One declared template prop.
#[derive(Debug, Clone)]
pub struct PropSpec {
    pub prop_type: PropType,
    pub required: bool,
    pub default: Option<Value>,
}

/// Parsed template definition (before Rhai script compilation).
#[derive(Debug, Clone)]
pub struct TemplateDefinition {
    /// Template tag name (from `"name"` or the file stem).
    pub name: String,
    /// Source file path (for diagnostics).
    pub path: String,
    pub description: String,
    /// Discovery category (`"devices"`, `"layout"`, …; defaults to `"general"`).
    /// Bundled templates must declare one explicitly; user templates may omit it.
    pub category: String,
    pub props: HashMap<String, PropSpec>,
    /// Optional companion Rhai script path (as declared or auto-discovered).
    pub script_path: Option<String>,
    /// Optional companion Rhai script source.
    pub script_source: Option<String>,
    /// Optional inline Rhai helpers (`"inlineScript"`).
    pub inline_script: Option<String>,
    /// Root node JSON (must be an object with a `"tag"`).
    pub root: Value,
    /// Named reusable JSON sub-trees callable via `fragment(name, vars)`.
    pub fragments: HashMap<String, Value>,
}

/// Returns true when `tag` matches a built-in J2V primitive or slot tag
/// that templates must not shadow.
pub fn is_reserved_primitive_tag(tag: &str) -> bool {
    let lower = tag.trim().to_ascii_lowercase();
    lower == "slot"
        || j2v_types::validator::fuzzy::KNOWN_TAGS
            .iter()
            .any(|t| *t == lower)
}

impl TemplateDefinition {
    /// Parses a template JSON value. `fallback_name` is the file stem used
    /// when `"name"` is omitted; `path` is the file path for diagnostics.
    pub fn parse(value: &Value, fallback_name: &str, path: &str) -> TemplateResult<Self> {
        let obj = value.as_object().ok_or_else(|| TemplateError::InvalidDefinition {
            path: path.to_string(),
            reason: "template root must be a JSON object with 'root' (and optional 'props', 'fragments')".to_string(),
        })?;

        let name = obj
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(fallback_name)
            .to_string();
        if is_reserved_primitive_tag(&name) || is_reserved_primitive_tag(fallback_name) {
            return Err(TemplateError::InvalidDefinition {
                path: path.to_string(),
                reason: format!(
                    "template name '{}' shadows a built-in J2V primitive tag",
                    if is_reserved_primitive_tag(&name) { &name } else { fallback_name }
                ),
            });
        }
        let description = obj
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let category = crate::registry::normalize_category(
            obj.get("category").and_then(|v| v.as_str()),
        );

        // ---- props ----
        let mut props = HashMap::new();
        if let Some(p) = obj.get("props") {
            let pmap = p.as_object().ok_or_else(|| TemplateError::InvalidDefinition {
                path: path.to_string(),
                reason: "'props' must be an object mapping prop names to specs".to_string(),
            })?;
            for (prop_name, spec) in pmap {
                props.insert(prop_name.clone(), parse_prop_spec(prop_name, spec, path)?);
            }
        }

        // ---- root ----
        let root = obj.get("root").ok_or_else(|| TemplateError::InvalidDefinition {
            path: path.to_string(),
            reason: "template is missing required 'root' node object (e.g. \"root\": {\"tag\": \"div\", ...})".to_string(),
        })?.clone();
        if root.get("tag").and_then(|t| t.as_str()).is_none() {
            return Err(TemplateError::InvalidDefinition {
                path: path.to_string(),
                reason: "template 'root' must be a node object with a string 'tag'".to_string(),
            });
        }

        // ---- fragments ----
        let mut fragments = HashMap::new();
        if let Some(f) = obj.get("fragments") {
            let fmap = f.as_object().ok_or_else(|| TemplateError::InvalidDefinition {
                path: path.to_string(),
                reason: "'fragments' must be an object mapping names to node objects".to_string(),
            })?;
            for (frag_name, frag) in fmap {
                if frag.get("tag").and_then(|t| t.as_str()).is_none() {
                    return Err(TemplateError::InvalidDefinition {
                        path: path.to_string(),
                        reason: format!("fragment '{}' must be a node object with a string 'tag'", frag_name),
                    });
                }
                fragments.insert(frag_name.clone(), frag.clone());
            }
        }

        let script_path = obj
            .get("script")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());
        let inline_script = obj
            .get("inlineScript")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        Ok(TemplateDefinition {
            name,
            path: path.to_string(),
            description,
            category,
            props,
            script_path,
            script_source: None,
            inline_script,
            root,
            fragments,
        })
    }

    /// Slot names declared by `<slot>` placeholders in root + fragments.
    pub fn declared_slots(&self) -> Vec<String> {
        let mut slots = Vec::new();
        collect_slots(&self.root, &mut slots);
        for frag in self.fragments.values() {
            collect_slots(frag, &mut slots);
        }
        slots.sort();
        slots.dedup();
        slots
    }
}

fn parse_prop_spec(name: &str, spec: &Value, path: &str) -> TemplateResult<PropSpec> {
    // Shorthand: "title": "string"
    if let Some(t) = spec.as_str() {
        let prop_type = PropType::parse(t).ok_or_else(|| TemplateError::InvalidDefinition {
            path: path.to_string(),
            reason: format!("prop '{}' has unknown type '{}' (use string, number, bool, color, array, object)", name, t),
        })?;
        return Ok(PropSpec { prop_type, required: false, default: None });
    }
    let obj = spec.as_object().ok_or_else(|| TemplateError::InvalidDefinition {
        path: path.to_string(),
        reason: format!("prop '{}' must be a type name or a spec object {{\"type\": ..., \"required\": ..., \"default\": ...}}", name),
    })?;
    let type_str = obj.get("type").and_then(|v| v.as_str()).ok_or_else(|| TemplateError::InvalidDefinition {
        path: path.to_string(),
        reason: format!("prop '{}' spec is missing required 'type' field", name),
    })?;
    let prop_type = PropType::parse(type_str).ok_or_else(|| TemplateError::InvalidDefinition {
        path: path.to_string(),
        reason: format!("prop '{}' has unknown type '{}' (use string, number, bool, color, array, object)", name, type_str),
    })?;
    let required = obj.get("required").and_then(|v| v.as_bool()).unwrap_or(false);
    let default = obj.get("default").cloned();
    if required && default.is_some() {
        return Err(TemplateError::InvalidDefinition {
            path: path.to_string(),
            reason: format!("prop '{}' cannot be both 'required' and have a 'default'", name),
        });
    }
    Ok(PropSpec { prop_type, required, default })
}

fn collect_slots(value: &Value, out: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            let is_slot = map.get("tag").and_then(|t| t.as_str()) == Some("slot");
            if is_slot {
                let name = slot_name(value).unwrap_or_else(|| "default".to_string());
                out.push(name);
            }
            for child in map.values() {
                collect_slots(child, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_slots(item, out);
            }
        }
        _ => {}
    }
}

/// Slot name of a `<slot>` node: `"name"`, `"slot"`, `"attrs.name"`,
/// `"attrs.slot"`, or `"default"`.
pub fn slot_name(node: &Value) -> Option<String> {
    let obj = node.as_object()?;
    if let Some(n) = obj.get("name").and_then(|v| v.as_str()) {
        return Some(n.to_string());
    }
    if let Some(n) = obj.get("slot").and_then(|v| v.as_str()) {
        return Some(n.to_string());
    }
    if let Some(attrs) = obj.get("attrs").and_then(|v| v.as_object()) {
        if let Some(n) = attrs.get("name").and_then(|v| v.as_str()) {
            return Some(n.to_string());
        }
        if let Some(n) = attrs.get("slot").and_then(|v| v.as_str()) {
            return Some(n.to_string());
        }
    }
    None
}

/// Effective slot routing of a caller child: explicit `"slot"` field (or
/// `attrs.slot`), defaulting to `"default"`.
pub fn caller_slot(child: &Value) -> String {
    slot_name(child).unwrap_or_else(|| "default".to_string())
}
