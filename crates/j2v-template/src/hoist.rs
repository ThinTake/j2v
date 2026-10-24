//! Frame-expression hoisting.
//!
//! Inline `={{ ... }}` strings cannot live inside typed style fields
//! (`opacity: Option<f32>`, enums, ...): serde would reject them before
//! baking ever runs. This pass moves every one-level `={{ }}` site into a
//! node-level `"frameExprs"` map (`"content"` / `"style.<prop>"` /
//! `"attrs.<prop>"` -> Rhai source) and removes the placeholder, so the
//! expanded tree always parses with the stock typed schema.
//!
//! The pass is idempotent and runs as the final step of node-list
//! expansion (including inside fragments and slot fallbacks).

use serde_json::Value;

use crate::error::{TemplateError, TemplateResult};

/// Hoists `={{ }}` sites in `node` and its entire subtree into per-node
/// `"frameExprs"` maps.
pub fn hoist_frame_exprs_deep(node: &mut Value) -> TemplateResult<()> {
    hoist_own(node)?;
    if let Some(children) = node.get_mut("children").and_then(|v| v.as_array_mut()) {
        for child in children.iter_mut() {
            if child.is_object() {
                hoist_frame_exprs_deep(child)?;
            }
        }
    }
    Ok(())
}

fn hoist_own(node: &mut Value) -> TemplateResult<()> {
    let obj = match node.as_object_mut() {
        Some(o) => o,
        None => return Ok(()),
    };
    let mut exprs: serde_json::Map<String, Value> = obj
        .get("frameExprs")
        .and_then(|v| v.as_object())
        .cloned()
        .unwrap_or_default();

    // content
    if let Some(s) = obj.get("content").and_then(|v| v.as_str()).map(|s| s.to_string()) {
        if is_frame_expr(&s) {
            exprs.insert("content".to_string(), Value::String(frame_inner(&s).to_string()));
            obj.remove("content");
        } else if let Some(lit) = unescape_frame(&s) {
            obj.insert("content".to_string(), Value::String(lit));
        }
    }

    // style.<prop> (one level; style values are scalars)
    if let Some(style) = obj.get_mut("style").and_then(|v| v.as_object_mut()) {
        let mut hoisted: Vec<(String, String)> = Vec::new();
        let mut unescaped: Vec<(String, String)> = Vec::new();
        for (k, v) in style.iter() {
            if let Some(s) = v.as_str() {
                if is_frame_expr(s) {
                    hoisted.push((k.clone(), frame_inner(s).to_string()));
                } else if let Some(lit) = unescape_frame(s) {
                    unescaped.push((k.clone(), lit));
                }
            }
        }
        for (k, expr) in hoisted {
            style.remove(&k);
            exprs.insert(format!("style.{}", k), Value::String(expr));
        }
        for (k, lit) in unescaped {
            style.insert(k, Value::String(lit));
        }
    }

    // attrs.<prop> (one level; nested ={{ is rejected with guidance)
    if let Some(attrs) = obj.get_mut("attrs").and_then(|v| v.as_object_mut()) {
        let mut hoisted: Vec<(String, String)> = Vec::new();
        let mut unescaped: Vec<(String, String)> = Vec::new();
        for (k, v) in attrs.iter() {
            match v {
                Value::String(s) if is_frame_expr(s) => {
                    hoisted.push((k.clone(), frame_inner(s).to_string()));
                }
                Value::String(s) => {
                    if let Some(lit) = unescape_frame(s) {
                        unescaped.push((k.clone(), lit));
                    }
                }
                Value::Number(_) | Value::Bool(_) | Value::Null => {}
                nested => {
                    if contains_frame_expr(nested) {
                        return Err(TemplateError::Expression {
                            path: "<project>".to_string(),
                            at: format!("attrs.{}", k),
                            reason: "frame expressions (={{ ... }}) are supported on content, style.<prop>, and attrs.<prop> (one level deep). Move this logic into an onFrame hook or a template helper instead.".to_string(),
                        });
                    }
                }
            }
        }
        for (k, expr) in hoisted {
            attrs.remove(&k);
            exprs.insert(format!("attrs.{}", k), Value::String(expr));
        }
        for (k, lit) in unescaped {
            attrs.insert(k, Value::String(lit));
        }
    }

    if !exprs.is_empty() {
        obj.insert("frameExprs".to_string(), Value::Object(exprs));
    }
    Ok(())
}

fn is_frame_expr(s: &str) -> bool {
    s.trim_start().starts_with("={{")
}

/// `\={{` renders a literal `={{` (the backslash is consumed).
fn unescape_frame(s: &str) -> Option<String> {
    let t = s.trim();
    if t.starts_with("\\={{") {
        Some(t.replacen("\\={{", "={{", 1))
    } else {
        None
    }
}

fn frame_inner(s: &str) -> &str {
    let t = s.trim();
    let t = t.strip_prefix("={{").unwrap_or(t);
    let t = t.strip_suffix("}}").unwrap_or(t);
    t.trim()
}

fn contains_frame_expr(v: &Value) -> bool {
    match v {
        Value::String(s) => is_frame_expr(s),
        Value::Array(items) => items.iter().any(contains_frame_expr),
        Value::Object(map) => map.values().any(contains_frame_expr),
        _ => false,
    }
}
