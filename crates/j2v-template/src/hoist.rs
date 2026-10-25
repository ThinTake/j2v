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
                    } else if s.contains("={{") {
                        // Mixed value (e.g. `translateX(={{ x }}px)`): a frame
                        // expression embedded in a larger string cannot be
                        // hoisted per-property. Fail loudly like nested
                        // `={{ }}` in attrs instead of rendering garbage.
                        return Err(TemplateError::Expression {
                            path: "<project>".to_string(),
                            at: format!("style.{}", k),
                            reason: "frame expressions (={{ ... }}) are supported on content, style.<prop>, and attrs.<prop> (one level deep). Move this logic into an onFrame hook or a template helper instead.".to_string(),
                        });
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
                let (kept, hoisted) = split_style_string_frame_exprs(&s)?;
                for (k, expr) in hoisted {
                    exprs.insert(format!("style.{}", k), Value::String(expr));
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

/// Merges a caller-provided `style` (object or CSS declaration string) into
/// a template root's `style` slot, returning the merged style plus any
/// reactive (`={{ }}`) declarations that must go straight into the
/// instance's `frameExprs` map.
///
/// Caller properties win over template defaults. String sides are split
/// declaration-wise: static declarations merge as string values (a string
/// base is parsed the same way), while reactive declarations are hoisted
/// immediately — the typed object form cannot hold them, and parsing the
/// string without extracting them would drop instance overrides silently.
/// Pure object/object merges behave exactly as before.
pub(crate) fn merge_caller_style(
    base: Option<&Value>,
    caller: &Value,
) -> TemplateResult<(Option<Value>, Vec<(String, String)>)> {
    /// Splits one style side into static entries + reactive hoists.
    /// String-side names are normalized to camelCase (the typed object
    /// schema has no kebab aliases), so a caller `"font-size: 40px;"` lands
    /// on the same key as a base `{"fontSize": "12px"}` instead of shadowing
    /// past it. Object-side names are kept verbatim (camelCase is enforced
    /// there by validation).
    fn split_side(
        v: &Value,
        normalize_names: bool,
    ) -> TemplateResult<(Vec<(String, Value)>, Vec<(String, String)>)> {
        let mut statics = Vec::new();
        let mut reactive = Vec::new();
        let norm = |name: &str| {
            if normalize_names {
                j2v_types::style::normalize_style_patch_key(name)
            } else {
                name.to_string()
            }
        };
        match v {
            Value::Object(m) => {
                for (k, val) in m {
                    match val.as_str() {
                        Some(s) if is_frame_expr(s) => {
                            reactive.push((k.clone(), frame_inner(s).to_string()));
                        }
                        Some(s) if s.contains("={{") => {
                            return Err(mixed_value_error(k));
                        }
                        _ => statics.push((k.clone(), val.clone())),
                    }
                }
            }
            Value::String(s) => {
                for decl in split_css_declarations(s) {
                    let decl = decl.trim();
                    if decl.is_empty() {
                        continue;
                    }
                    let Some((name, value)) = split_css_declaration(decl) else {
                        continue;
                    };
                    let (name, value) = (name.trim(), value.trim());
                    if name.is_empty() {
                        continue;
                    }
                    if is_frame_expr(value) {
                        reactive.push((norm(name), frame_inner(value).to_string()));
                    } else if value.contains("={{") {
                        return Err(mixed_value_error(name));
                    } else if !value.is_empty() {
                        statics.push((norm(name), Value::String(value.to_string())));
                    }
                }
            }
            _ => {}
        }
        Ok((statics, reactive))
    }

    fn mixed_value_error(prop: &str) -> crate::error::TemplateError {
        crate::error::TemplateError::Expression {
            path: "<project>".to_string(),
            at: format!("style.{}", prop),
            reason: "frame expressions (={{ ... }}) are supported on content, style.<prop>, and attrs.<prop> (one level deep). Move this logic into an onFrame hook or a template helper instead.".to_string(),
        }
    }

    let (mut merged, mut hoists) = match base {
        Some(Value::Object(m)) => (m.clone(), Vec::new()),
        Some(Value::String(s)) => {
            let owned = s.clone();
            let (statics, reactive) = split_side(&Value::String(owned), true)?;
            let mut map = serde_json::Map::new();
            for (k, v) in statics {
                map.insert(k, v);
            }
            (map, reactive)
        }
        _ => (serde_json::Map::new(), Vec::new()),
    };
    let (caller_statics, mut caller_reactive) = split_side(caller, !caller.is_object())?;
    for (k, v) in caller_statics {
        merged.insert(k, v);
    }
    hoists.append(&mut caller_reactive);
    if merged.is_empty() {
        Ok((None, hoists))
    } else {
        Ok((Some(Value::Object(merged)), hoists))
    }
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

fn split_style_string_frame_exprs(s: &str) -> TemplateResult<(String, Vec<(String, String)>)> {
    // Split `prop: value;` declarations respecting parens/quotes, hoist any
    // value starting with `={{`, keep the rest. A `={{ }}` embedded inside
    // a larger value cannot be hoisted per-property: reject it with the same
    // guidance as nested `={{ }}` in attrs instead of baking garbage.
    let mut kept: Vec<String> = Vec::new();
    let mut hoisted: Vec<(String, String)> = Vec::new();
    for decl in split_css_declarations(s) {
        let decl = decl.trim();
        if decl.is_empty() {
            continue;
        }
        if let Some((name, value)) = split_css_declaration(decl) {
            let (name, v) = (name.trim(), value.trim());
            if is_frame_expr(v) {
                hoisted.push((name.to_string(), frame_inner(v).to_string()));
            } else if v.contains("={{") {
                return Err(TemplateError::Expression {
                    path: "<project>".to_string(),
                    at: format!("style.{}", name),
                    reason: "frame expressions (={{ ... }}) are supported on content, style.<prop>, and attrs.<prop> (one level deep). Move this logic into an onFrame hook or a template helper instead.".to_string(),
                });
            } else {
                kept.push(decl.to_string());
            }
        }
    }
    Ok((kept.join("; "), hoisted))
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn merge_prefers_caller_string_over_object_base() {
        // Template root has an object style; the instance overrides with a
        // CSS declaration string. The declaration must survive (previously
        // dropped) and reactive entries must hoist immediately.
        let mut root = json!({ "style": { "padding": "28px", "color": "#000000" } });
        let caller = json!({ "style": "color: #ffffff; padding: ={{ pad }};" });
        let (merged, hoists) = merge_caller_style(
            root.get("style"),
            caller.get("style").unwrap(),
        )
        .unwrap();
        let merged = merged.expect("merged style");
        assert_eq!(merged["color"], json!("#ffffff"));
        assert_eq!(merged["padding"], json!("28px"), "base survives");
        assert_eq!(hoists, vec![("padding".to_string(), "pad".to_string())]);
    }

    #[test]
    fn merge_two_strings_concatenates_statics() {
        let base = json!("width: 10px;");
        let caller = json!("color: #fff;");
        let (merged, hoists) = merge_caller_style(Some(&base), &caller).unwrap();
        assert!(hoists.is_empty());
        let merged = merged.unwrap();
        assert_eq!(merged["width"], json!("10px"));
        assert_eq!(merged["color"], json!("#fff"));
    }

    #[test]
    fn merge_object_into_string_base_keeps_caller_values_typed() {
        // Caller object values (e.g. numeric lineClamp) must not be
        // stringified away: the base string parses to an object first.
        let base = json!("width: 10px;");
        let caller = json!({ "lineClamp": 3 });
        let (merged, hoists) = merge_caller_style(Some(&base), &caller).unwrap();
        assert!(hoists.is_empty());
        let merged = merged.unwrap();
        assert_eq!(merged["width"], json!("10px"));
        assert_eq!(merged["lineClamp"], json!(3));
    }

    #[test]
    fn merge_normalizes_kebab_string_keys_to_camel_case() {
        // `font-size` in a caller string must land on the same key as a base
        // `fontSize`, or the typed parse silently drops it (Style is
        // camelCase-only). Reproduces the multiword-property drop.
        let base = json!({ "fontSize": "12px" });
        let caller = json!("font-size: 40px;");
        let (merged, _) =
            merge_caller_style(Some(&base), &caller).expect("merge works");
        let merged = merged.unwrap();
        assert_eq!(merged.get("fontSize"), Some(&json!("40px")));
        assert!(
            merged.get("font-size").is_none(),
            "no shadowing kebab key may remain: {}",
            merged
        );
    }

    #[test]
    fn merge_rejects_mixed_reactive_values_with_guidance() {
        // `translateX(={{ x }}px)` cannot hoist per-property; reject loudly
        // with the same guidance as nested `={{ }}` in attrs.
        let base = json!({ "padding": "28px" });
        let caller = json!("transform: translateX(={{ x }}px);");
        let err = merge_caller_style(Some(&base), &caller).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("style.transform"), "{msg}");
        assert!(msg.contains("onFrame"), "{msg}");
    }
}

#[cfg(test)]
mod hoist_rejection_tests {
    use super::*;
    use serde_json::json;

    fn hoist(mut node: Value) -> Result<Value, TemplateError> {
        hoist_frame_exprs_deep(&mut node)?;
        Ok(node)
    }

    #[test]
    fn mixed_reactive_in_string_style_is_rejected_with_guidance() {
        let err = hoist(json!({
            "tag": "div",
            "style": "transform: translateX(={{ x }}px);"
        }))
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("style.transform"), "{msg}");
        assert!(msg.contains("onFrame"), "{msg}");
    }

    #[test]
    fn mixed_reactive_in_object_style_is_rejected_with_guidance() {
        let err = hoist(json!({
            "tag": "div",
            "style": { "transform": "translateX(={{ x }}px)" }
        }))
        .unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("style.transform"), "{msg}");
        assert!(msg.contains("onFrame"), "{msg}");
    }

    #[test]
    fn whole_value_reactive_still_hoists_in_both_forms() {
        let node = hoist(json!({
            "tag": "div",
            "style": "opacity: ={{ o }};"
        }))
        .unwrap();
        assert_eq!(node["frameExprs"]["style.opacity"], json!("o"));

        let node = hoist(json!({
            "tag": "div",
            "style": { "opacity": "={{ o }}" }
        }))
        .unwrap();
        assert_eq!(node["frameExprs"]["style.opacity"], json!("o"));
    }
}
