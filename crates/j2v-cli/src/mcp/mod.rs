pub mod handlers;
pub mod schema;
pub mod server;
pub mod types;

use rmcp::ServiceExt;
pub use server::{J2vMcpServer, MCP_ICON_BASE_URL, mcp_server_icons};

/// Returns true if the tool name corresponds to a workspace file-editing tool
/// that duplicates native coding-agent filesystem capabilities (write_file, edit_file).
pub fn is_file_editing_tool(name: &str) -> bool {
    matches!(
        name,
        "patch_project"
            | "write_project_file"
            | "batch_write_project_files"
            | "patch_project_file"
            | "delete_project_file"
            | "read_project_file"
    )
}

pub async fn run_mcp_stdio() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let enable_file_tools = std::env::var("J2V_ENABLE_FILE_TOOLS")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("yes"))
        .unwrap_or(false);
    run_mcp_stdio_with_options(enable_file_tools).await
}

pub async fn run_mcp_stdio_with_options(
    enable_file_tools: bool,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let workspace_root = std::env::var("J2V_WORKSPACE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")));
    run_mcp_stdio_with_workspace(enable_file_tools, workspace_root).await
}

pub async fn run_mcp_stdio_with_workspace(
    enable_file_tools: bool,
    workspace_root: std::path::PathBuf,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    eprintln!("[j2v-mcp] Initializing J2V stdio MCP server (Rust native)...");
    let server = J2vMcpServer::new_with_options(enable_file_tools).with_workspace_root(workspace_root);
    let running = server.serve(rmcp::transport::stdio()).await?;
    eprintln!(
        "[j2v-mcp] Listening for MCP requests on stdio. Tools registered (file_tools={}):",
        enable_file_tools
    );
    eprintln!("  - validate_project");
    eprintln!("  - inspect_timeline");
    eprintln!("  - inspect_narrator_tokens");
    eprintln!("  - get_duration");
    eprintln!("  - capture_frame");
    eprintln!("  - preview_svg");
    eprintln!("  - capture_strip");
    eprintln!("  - run_rhai");
    if enable_file_tools {
        eprintln!("  - patch_project");
    }
    eprintln!("  - render_video");
    eprintln!("  - render_images");
    eprintln!("  - list_voices");
    eprintln!("  - list_languages");
    eprintln!("  - list_audio_tags");
    eprintln!("  - list_docs / get_doc / search_docs");
    eprintln!("  - list_nodes / get_node / list_styles / search_styles");
    eprintln!("  - get_project_schema");
    eprintln!("  - list_templates / search_templates / get_template");

    running.waiting().await?;
    eprintln!("[j2v-mcp] MCP server shutting down.");
    Ok(())
}
