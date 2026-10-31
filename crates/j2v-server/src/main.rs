use std::net::SocketAddr;
use std::path::PathBuf;

use clap::Parser;
use tokio_util::sync::CancellationToken;
use tracing::info;

mod assets;
mod auth;
mod cleaner;
mod job_object;
mod mcp_tools;
mod models;
mod oauth;
pub mod projects;
mod queue;
mod routes;
mod services_health;
mod ui;
mod worker;

use auth::AuthConfig;
use cleaner::start_ttl_cleaner;
use oauth::OAuthManager;
use queue::JobQueue;
use routes::create_router;
use worker::start_worker_pool;

#[derive(Parser, Debug)]
#[command(name = "j2v-server")]
#[command(about = "High-performance J2V HTTP Service, Task Queue & Streamable MCP Server")]
#[command(version)]
pub struct ServerCli {
    /// Network interface to bind
    #[arg(long, default_value = "127.0.0.1", env = "J2V_HOST")]
    pub host: String,

    /// Port to listen on
    #[arg(short, long, default_value_t = 8080, env = "J2V_PORT")]
    pub port: u16,

    /// Maximum concurrent video renders
    #[arg(short, long, default_value_t = 1, env = "J2V_CONCURRENCY")]
    pub concurrency: usize,

    /// Optional API key for minimal authentication (enforced via ?key= or Authorization: Bearer header)
    #[arg(long, env = "J2V_API_KEY")]
    pub api_key: Option<String>,

    /// Artifact retention period in hours before automatic TTL purging
    #[arg(long, default_value_t = 2, env = "J2V_TTL_HOURS")]
    pub ttl_hours: u64,

    /// Directory for storing temporary and completed job artifacts
    #[arg(long, default_value = ".j2v/artifacts", env = "J2V_ARTIFACTS_DIR")]
    pub artifacts_dir: PathBuf,

    /// Directory for storing uploaded visual/audio project assets
    #[arg(long, default_value = "assets", env = "J2V_ASSETS_DIR")]
    pub assets_dir: PathBuf,

    /// Directory for storing project workspaces (templates, scenes, scripts, assets)
    #[arg(long, default_value = "projects", env = "J2V_PROJECTS_DIR")]
    pub projects_dir: PathBuf,

    /// Path to the j2v CLI binary used for process-isolated rendering
    #[arg(long, env = "J2V_BIN")]
    pub j2v_bin: Option<PathBuf>,

    /// Optional OAuth 2.0 Client ID for MCP integration (e.g. Gemini Web)
    #[arg(long, env = "J2V_OAUTH_CLIENT_ID")]
    pub oauth_client_id: Option<String>,

    /// Optional OAuth 2.0 Client Secret for MCP integration (e.g. Gemini Web)
    #[arg(long, env = "J2V_OAUTH_CLIENT_SECRET")]
    pub oauth_client_secret: Option<String>,

    /// OAuth 2.0 Access Token TTL in hours (default: 24)
    #[arg(long, default_value_t = 24, env = "J2V_OAUTH_TOKEN_TTL_HOURS")]
    pub oauth_token_ttl_hours: u64,

    /// Optional explicit Public Base URL (e.g. https://video.yourdomain.com) for OAuth metadata
    #[arg(long, env = "J2V_BASE_URL")]
    pub base_url: Option<String>,
}

fn resolve_j2v_binary(custom: Option<PathBuf>) -> PathBuf {
    if let Some(path) = custom {
        if path.exists() {
            return path;
        }
    }

    let exe_name = if cfg!(windows) { "j2v.exe" } else { "j2v" };

    // 1. Next to current running server executable
    if let Ok(current_exe) = std::env::current_exe() {
        if let Some(parent) = current_exe.parent() {
            let candidate = parent.join(exe_name);
            if candidate.exists() {
                return candidate;
            }
        }
    }

    // 2. Short target release path on Windows (C:\rust\target\release\j2v.exe)
    let rust_target_candidate = PathBuf::from("C:\\rust\\target\\release").join(exe_name);
    if rust_target_candidate.exists() {
        return rust_target_candidate;
    }

    // 3. Local workspace target folders
    let local_release = PathBuf::from("target/release").join(exe_name);
    if local_release.exists() {
        return crate::queue::to_absolute_path(local_release);
    }

    let local_debug = PathBuf::from("target/debug").join(exe_name);
    if local_debug.exists() {
        return crate::queue::to_absolute_path(local_debug);
    }

    // 4. Default to binary name on PATH
    PathBuf::from(exe_name)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "j2v_server=info,tower_http=info".into()),
        )
        .init();

    let args = ServerCli::parse();

    let j2v_binary = resolve_j2v_binary(args.j2v_bin);
    info!("Using J2V rendering binary: {:?}", j2v_binary);

    let oauth = OAuthManager::new(
        args.oauth_client_id.clone(),
        args.oauth_client_secret.clone(),
        args.oauth_token_ttl_hours,
        args.base_url.clone(),
    );
    let auth = AuthConfig::new(args.api_key, Some(oauth.clone()));
    let cancel_token = CancellationToken::new();

    let (notify_tx, notify_rx) = tokio::sync::mpsc::channel::<()>(100);

    let queue = JobQueue::new(
        &args.artifacts_dir,
        &args.assets_dir,
        &args.projects_dir,
        args.concurrency,
        auth.clone(),
        notify_tx,
        j2v_binary,
    );

    // Start background render worker pool
    start_worker_pool(queue.clone(), notify_rx);

    // Start background TTL cleaner
    start_ttl_cleaner(queue.clone(), args.ttl_hours);

    // Build routes
    let app = create_router(queue.clone(), auth.clone(), oauth.clone(), cancel_token.clone());

    let addr: SocketAddr = format!("{}:{}", args.host, args.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!("\n╔════════════════════════════════════════════════════════════════╗");
    println!("║                   J2V Server & Queue Manager                   ║");
    println!("╠════════════════════════════════════════════════════════════════╣");
    println!("║  • Dashboard UI  : http://{}:{}/ui                          ║", args.host, args.port);
    println!("║  • MCP HTTP SSE  : http://{}:{}/mcp                         ║", args.host, args.port);
    println!("║  • OAuth 2.1 AS  : http://{}:{}/oauth/authorize             ║", args.host, args.port);
    println!("║  • Health Probe  : http://{}:{}/health                      ║", args.host, args.port);
    println!("║  • Concurrency   : {} render worker(s)                       ║", args.concurrency);
    println!("║  • Auth Mode     : {}                    ║", if auth.is_required() { "API Key + OAuth 2.1" } else { "Open (OAuth active)" });
    println!("║  • TTL Cleaner   : Retention {}h                              ║", args.ttl_hours);
    println!("╚════════════════════════════════════════════════════════════════╝\n");

    // Graceful shutdown listener
    let shutdown_token = cancel_token.clone();
    let queue_for_shutdown = queue.clone();
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tokio::signal::ctrl_c().await.ok();
            info!("Shutdown signal received, terminating active render jobs and draining server...");
            shutdown_token.cancel();
            queue_for_shutdown.cancel_all_renders().await;
        })
        .await?;

    // Ensure all remaining render jobs are cancelled and given time to terminate
    queue.cancel_all_renders().await;
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;

    info!("J2V Server exited cleanly.");
    Ok(())
}
