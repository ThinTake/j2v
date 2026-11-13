pub mod handlers;
pub mod schema;
pub mod server;
pub mod types;

use rmcp::ServiceExt;
pub use server::J2vMcpServer;

pub async fn run_mcp_stdio() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    eprintln!("[j2v-mcp] Initializing J2V stdio MCP server (Rust native)...");
    let server = J2vMcpServer::new();
    let running = server.serve(rmcp::transport::stdio()).await?;
    eprintln!("[j2v-mcp] Listening for MCP requests on stdio. Tools registered:");
    eprintln!("  - validate_project");
    eprintln!("  - inspect_timeline");
    eprintln!("  - inspect_narrator_tokens");
    eprintln!("  - get_duration");
    eprintln!("  - capture_frame");
    eprintln!("  - capture_strip");
    eprintln!("  - patch_project");
    eprintln!("  - render_video");
    eprintln!("  - list_voices");
    eprintln!("  - list_languages");
    eprintln!("  - list_docs / get_doc / search_docs");
    eprintln!("  - list_nodes / get_node / list_styles / search_styles");

    running.waiting().await?;
    eprintln!("[j2v-mcp] MCP server shutting down.");
    Ok(())
}
