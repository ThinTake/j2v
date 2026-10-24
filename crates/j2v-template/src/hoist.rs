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
    if let Some(style_val) = obj.get_mut("style") {
        if let Some(style) = style_val.as_object_mut() {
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
        } else if let Some(s) = style_val.as_str().map(|s| s.to_string()) {
            // Dual inline format: `"style": "color: ={{ x }}; width: 10px"`.
            // Hoist reactive declarations, keep the static remainder as a string.
            if s.contains("={{") || s.contains("\\={{") {
                let (kept, hoisted) = split_style_string_frame_exprs(&s);
                for (k, expr) in hoisted {
                    exprs.insert(format!("style.{}", k), Value::String(expr));
                }
                for (k, lit) in unescape_style_string(&kept) {
                    let _ = (k, lit);
                }
                let kept = apply_style_string_unescapes(&kept);
                if kept.trim().is_empty() {
                    obj.remove("style");
                } else {
                    *style_val = Value::String(kept);
                }
            }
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

fn split_style_string_frame_exprs(s: &str) -> (String, Vec<(String, String)>) {
    // Split `prop: value;` declarations respecting parens/quotes, hoist any
    // value starting with `={{`, keep the rest.
    let mut kept: Vec<String> = Vec::new();
    let mut hoisted: Vec<(String, String)> = Vec::new();
    for decl in split_css_declarations(s) {
        let decl = decl.trim();
        if decl.is_empty() {
            continue;
        }
        if let Some((name, value)) = split_css_declaration(decl) {
            let v = value.trim();
            if is_frame_expr(v) {
                hoisted.push((name.trim().to_string(), frame_inner(v).to_string()));
            } else if v.contains("={{") {
                // Mixed value (e.g. `translateX(={{ x }}px)`): hoist whole decl.
                hoisted.push((name.trim().to_string(), v.to_string()));
            } else {
                kept.push(decl.to_string());
            }
        }
    }
    (kept.join("; "), hoisted)
}

fn unescape_style_string(_s: &str) -> Vec<(String, String)> {
    Vec::new()
}

fn apply_style_string_unescapes(s: &str) -> String {
    s.replace("\\={{", "={{")
}

fn split_css_declarations(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut in_s = false;
    let mut in_d = false;
    let mut start = 0usize;
    for (i, c) in s.char_indices() {
        if c == '\'' && !in_d {
            in_s = !in_s;
        } else if c == '"' && !in_s {
            in_d = !in_d;
        } else if !in_s && !in_d {
            if c == '(' {
                depth += 1;
            } else if c == ')' && depth > 0 {
                depth -= 1;
            } else if c == ';' && depth == 0 {
                out.push(&s[start..i]);
                start = i + 1;
            }
        }
    }
    out.push(&s[start..]);
    out
}

fn split_css_declaration(decl: &str) -> Option<(&str, &str)> {
    let mut depth = 0i32;
    let mut in_s = false;
    let mut in_d = false;
    for (i, c) in decl.char_indices() {
        if c == '\'' && !in_d {
            in_s = !in_s;
        } else if c == '"' && !in_s {
            in_d = !in_d;
        } else if !in_s && !in_d {
            if c == '(' {
                depth += 1;
            } else if c == ')' && depth > 0 {
                depth -= 1;
            } else if c == ':' && depth == 0 {
                return Some((&decl[..i], &decl[i + 1..]));
            }
        }
    }
    None
}

fn contains_frame_expr(v: &Value) -> bool {
    match v {
        Value::String(s) => is_frame_expr(s),
        Value::Array(items) => items.iter().any(contains_frame_expr),
        Value::Object(map) => map.values().any(contains_frame_expr),
        _ => false,
    }
}
