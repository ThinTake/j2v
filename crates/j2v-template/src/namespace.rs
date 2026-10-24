//! Template instance ID namespacing.
//!
//! Every internal node `id` declared inside a template is prefixed with the
//! caller's instance id (`<card1> -> card1__header_row`) so multiple
//! instances of one template never collide in `SceneResolver`. Relative
//! timeline references (`"header@end + 0.2s"`, `"until:footer@start"`) are
//! rewritten to the prefixed ids.

use std::collections::HashSet;

use serde_json::Value;

use crate::error::TemplateResult;

/// Fields whose strings may contain node-id timeline references.
const REF_FIELDS: &[&str] = &["start", "end", "duration", "triggerBy", "trigger"];

/// Prefixes internal node ids and rewrites references in `root`.
/// `prefix` is the caller node's instance id. The root node's own id is
/// the instance identity and is never prefixed; when the template declared
/// its own root id (`old_root`), references to it are rewritten to the
/// instance id (`new_root`).
pub fn namespace_instance(
    root: &mut Value,
    prefix: &str,
    old_root: Option<&str>,
    new_root: &str,
) -> TemplateResult<()> {
    let mut ids = HashSet::new();
    collect_ids(root, &mut ids);
    if let Some(old) = old_root {
        ids.remove(old);
    }
    // Longest-first so `row_10` wins over `row_1` in shared scans.
    let mut ids: Vec<String> = ids.into_iter().collect();
    ids.sort_by(|a, b| b.len().cmp(&a.len()));

    prefix_descendant_ids(root, prefix, true);
    rewrite_refs(root, prefix, &ids, old_root, new_root);
    Ok(())
}

fn collect_ids(value: &Value, out: &mut HashSet<String>) {
    match value {
        Value::Object(map) => {
            if let Some(id) = map.get("id").and_then(|v| v.as_str()) {
                if !id.trim().is_empty() {
                    out.insert(id.to_string());
                }
            }
            for child in map.values() {
                collect_ids(child, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect_ids(item, out);
            }
        }
        _ => {}
    }
}

/// Prefixes every descendant id (the root's own id is the instance
/// identity and stays untouched).
fn prefix_descendant_ids(value: &mut Value, prefix: &str, is_root: bool) {
    match value {
        Value::Object(map) => {
            if !is_root {
                if let Some(id) = map.get("id").and_then(|v| v.as_str()).map(|s| s.to_string()) {
                    let tag = format!("{}__", prefix);
                    if !id.starts_with(&tag) {
                        map.insert("id".to_string(), Value::String(format!("{}{}", tag, id)));
                    }
                }
            }
            for child in map.values_mut() {
                prefix_descendant_ids(child, prefix, false);
            }
        }
        Value::Array(items) => {
            for item in items {
                prefix_descendant_ids(item, prefix, false);
            }
        }
        _ => {}
    }
}

fn rewrite_refs(
    value: &mut Value,
    prefix: &str,
    ids: &[String],
    old_root: Option<&str>,
    new_root: &str,
) {
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if REF_FIELDS.contains(&key.as_str()) {
                    rewrite_ref_value(child, prefix, ids, old_root, new_root);
                } else {
                    rewrite_refs(child, prefix, ids, old_root, new_root);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                rewrite_refs(item, prefix, ids, old_root, new_root);
            }
        }
        _ => {}
    }
}

fn rewrite_ref_value(
    value: &mut Value,
    prefix: &str,
    ids: &[String],
    old_root: Option<&str>,
    new_root: &str,
) {
    match value {
        Value::String(s) => {
            let rewritten = rewrite_ref_string(s, prefix, ids, old_root, new_root);
            *s = rewritten;
        }
        Value::Array(items) => {
            for item in items {
                rewrite_ref_value(item, prefix, ids, old_root, new_root);
            }
        }
        _ => {}
    }
}

/// Rewrites bare `id@anchor` / `until:id@anchor` references:
/// - the template's old root id -> the instance id (unprefixed),
/// - every other internal id -> `prefix__id@anchor`.
/// An occurrence matches only when the next char is `@` and the previous
/// char is not an identifier char (so `row_1` never matches inside
/// `row_10@...` or `myrow_1@...`), and already-prefixed references are
/// left alone.
fn rewrite_ref_string(
    s: &str,
    prefix: &str,
    ids: &[String],
    old_root: Option<&str>,
    new_root: &str,
) -> String {
    let tag = format!("{}__", prefix);
    let mut out = String::with_capacity(s.len() + 16);
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        // Case 1: template's old root id -> instance id (unprefixed).
        let mut consumed: Option<usize> = None;
        if let Some(old) = old_root {
            if s[i..].starts_with(old) {
                let end = i + old.len();
                let next_is_anchor = s[end..].starts_with('@');
                let prev_is_ident = i > 0 && is_ident_char(bytes[i - 1] as char);
                if next_is_anchor && !prev_is_ident {
                    out.push_str(new_root);
                    consumed = Some(old.len());
                }
            }
        }
        // Case 2: internal id -> `prefix__id`.
        if consumed.is_none() {
            for id in ids {
                if s[i..].starts_with(id.as_str()) {
                    let end = i + id.len();
                    let next_is_anchor = s[end..].starts_with('@');
                    let prev_is_ident = i > 0 && is_ident_char(bytes[i - 1] as char);
                    let already_prefixed =
                        i >= tag.len() && s[..i].ends_with(tag.as_str());
                    if next_is_anchor && !prev_is_ident && !already_prefixed {
                        out.push_str(&tag);
                        out.push_str(id);
                        consumed = Some(id.len());
                        break;
                    }
                }
            }
        }
        match consumed {
            Some(len) => i += len,
            None => {
                // Advance by one UTF-8 char.
                let ch = s[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.'
}
