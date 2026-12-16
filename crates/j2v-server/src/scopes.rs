//! Scope model for MCP tools and REST endpoints.
//!
//! Scope hierarchy:
//!   - `mcp`        — legacy super-scope, grants everything.
//!   - `mcp:read`   — read-only tools and GET endpoints.
//!   - `mcp:write`  — mutating tools and POST/PATCH/PUT endpoints
//!                    (implies `mcp:read`).
//!   - `mcp:admin`  — destructive operations: deletes, cancels
//!                    (implies read + write).

use std::collections::HashMap;
use std::sync::OnceLock;

pub const SCOPE_ALL: &str = "mcp";
pub const SCOPE_READ: &str = "mcp:read";
pub const SCOPE_WRITE: &str = "mcp:write";
pub const SCOPE_ADMIN: &str = "mcp:admin";

/// Returns true when `granted` satisfies `required`.
pub fn principal_has_scope(granted: &[String], required: &str) -> bool {
    if granted.iter().any(|s| s == SCOPE_ALL) {
        return true;
    }
    match required {
        SCOPE_READ => granted
            .iter()
            .any(|s| s == SCOPE_READ || s == SCOPE_WRITE || s == SCOPE_ADMIN),
        SCOPE_WRITE => granted
            .iter()
            .any(|s| s == SCOPE_WRITE || s == SCOPE_ADMIN),
        SCOPE_ADMIN => granted.iter().any(|s| s == SCOPE_ADMIN),
        other => granted.iter().any(|s| s == other),
    }
}

/// Tolerant scope parser: accepts a space-delimited string, a JSON array of
/// strings, or null/missing. Mirrors the Pocket ID demo's `scopeClaim`.
pub fn parse_scope_claim(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::String(s) => s
            .split_whitespace()
            .map(|p| p.to_string())
            .filter(|p| !p.is_empty())
            .collect(),
        serde_json::Value::Array(items) => items
            .iter()
            .filter_map(|v| v.as_str().map(|s| s.to_string()))
            .flat_map(|s| {
                s.split_whitespace()
                    .map(|p| p.to_string())
                    .collect::<Vec<_>>()
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Map of MCP tool name → required scope.
pub fn tool_scope_map() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut m = HashMap::new();
        // Render job lifecycle
        m.insert("start_render", SCOPE_WRITE);
        m.insert("submit_render_job", SCOPE_WRITE);
        m.insert("get_render_status", SCOPE_READ);
        m.insert("check_render_job", SCOPE_READ);
        m.insert("cancel_render", SCOPE_ADMIN);
        // Assets
        m.insert("upload_asset", SCOPE_WRITE);
        m.insert("list_assets", SCOPE_READ);
        // Projects
        m.insert("create_project", SCOPE_WRITE);
        m.insert("list_projects", SCOPE_READ);
        m.insert("get_project", SCOPE_READ);
        m.insert("delete_project", SCOPE_ADMIN);
        m.insert("write_project_file", SCOPE_WRITE);
        m.insert("batch_write_project_files", SCOPE_WRITE);
        m.insert("read_project_file", SCOPE_READ);
        m.insert("patch_project_file", SCOPE_WRITE);
        m.insert("delete_project_file", SCOPE_ADMIN);
        m.insert("list_project_files", SCOPE_READ);
        // Inspection / analysis (read-only)
        m.insert("validate_project", SCOPE_READ);
        m.insert("inspect_timeline", SCOPE_READ);
        m.insert("inspect_narrator_tokens", SCOPE_READ);
        m.insert("get_duration", SCOPE_READ);
        m.insert("capture_frame", SCOPE_READ);
        m.insert("preview_svg", SCOPE_READ);
        m.insert("capture_strip", SCOPE_READ);
        m.insert("render_images", SCOPE_READ);
        m.insert("patch_project", SCOPE_WRITE);
        // Docs & reference (read-only)
        m.insert("list_docs", SCOPE_READ);
        m.insert("get_doc", SCOPE_READ);
        m.insert("search_docs", SCOPE_READ);
        m.insert("list_nodes", SCOPE_READ);
        m.insert("list_styles", SCOPE_READ);
        m.insert("check_connected_services", SCOPE_READ);
        m.insert("get_project_schema", SCOPE_READ);
        // TTS voice discovery (read-only; preview writes a cached WAV)
        m.insert("list_languages", SCOPE_READ);
        m.insert("list_voices", SCOPE_READ);
        m.insert("list_audio_tags", SCOPE_READ);
        m.insert("preview_voice", SCOPE_READ);
        m
    })
}

/// Required scope for a tool name. Unknown tools default to `mcp:read` so a
/// newly added tool is visible but a restrictive token cannot invoke it
/// unless it carries at least read scope; unknown mutating tools should be
/// registered here explicitly.
pub fn required_scope_for_tool(tool_name: &str) -> &'static str {
    tool_scope_map().get(tool_name).copied().unwrap_or(SCOPE_READ)
}

/// Required scope for a REST request. Deletes and job cancellation need
/// admin; mutations need write; everything else needs read.
pub fn required_scope_for_rest(method: &str, path: &str) -> &'static str {
    if method == "DELETE" || path.ends_with("/cancel") {
        return SCOPE_ADMIN;
    }
    match method {
        "POST" | "PUT" | "PATCH" => SCOPE_WRITE,
        _ => SCOPE_READ,
    }
}

/// Extract tool names from a JSON-RPC body for `tools/call` requests.
/// Handles single objects and batch arrays. Returns `None` when the body is
/// not JSON-RPC (the caller then applies a default scope).
pub fn tool_names_from_jsonrpc_body(body: &[u8]) -> Option<Vec<String>> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let mut names = Vec::new();
    let mut visit = |req: &serde_json::Value| {
        if req.get("method").and_then(|m| m.as_str()) == Some("tools/call") {
            if let Some(name) = req
                .get("params")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str())
            {
                names.push(name.to_string());
            }
        }
    };
    match &value {
        serde_json::Value::Array(items) => {
            for item in items {
                visit(item);
            }
        }
        serde_json::Value::Object(_) => visit(&value),
        _ => return None,
    }
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scope_hierarchy() {
        assert!(principal_has_scope(&["mcp".into()], SCOPE_ADMIN));
        assert!(principal_has_scope(&["mcp:admin".into()], SCOPE_READ));
        assert!(principal_has_scope(&["mcp:write".into()], SCOPE_READ));
        assert!(!principal_has_scope(&["mcp:read".into()], SCOPE_WRITE));
        assert!(!principal_has_scope(&["mcp:read".into()], SCOPE_ADMIN));
        assert!(!principal_has_scope(&[], SCOPE_READ));
    }

    #[test]
    fn test_parse_scope_claim_shapes() {
        let s = serde_json::json!("mcp:read mcp:write");
        assert_eq!(parse_scope_claim(&s), vec!["mcp:read", "mcp:write"]);
        let a = serde_json::json!(["mcp:read", "mcp:admin"]);
        assert_eq!(parse_scope_claim(&a), vec!["mcp:read", "mcp:admin"]);
        assert!(parse_scope_claim(&serde_json::Value::Null).is_empty());
    }

    #[test]
    fn test_tool_scope_mapping() {
        assert_eq!(required_scope_for_tool("start_render"), SCOPE_WRITE);
        assert_eq!(required_scope_for_tool("cancel_render"), SCOPE_ADMIN);
        assert_eq!(required_scope_for_tool("list_assets"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("list_languages"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("list_voices"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("list_audio_tags"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("preview_voice"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("preview_svg"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("render_images"), SCOPE_READ);
        assert_eq!(required_scope_for_tool("unknown_future_tool"), SCOPE_READ);
    }

    #[test]
    fn test_jsonrpc_tool_extraction() {
        let single = br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"start_render"}}"#;
        assert_eq!(
            tool_names_from_jsonrpc_body(single).unwrap(),
            vec!["start_render"]
        );
        let batch = br#"[{"method":"tools/call","params":{"name":"list_assets"}},{"method":"tools/list"}]"#;
        assert_eq!(
            tool_names_from_jsonrpc_body(batch).unwrap(),
            vec!["list_assets"]
        );
        let other = br#"{"method":"initialize"}"#;
        assert!(tool_names_from_jsonrpc_body(other).unwrap().is_empty());
    }
}
