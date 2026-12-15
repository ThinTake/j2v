use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};
use uuid::Uuid;

mod assets;
mod auth;
mod cleaner;
mod job_object;
mod mcp_tools;
mod models;
mod oidc;
pub mod projects;
mod queue;
mod routes;
mod scopes;
mod services_health;
mod session;
mod ui;
mod worker;

use auth::{AuthConfig, AuthMode};
use cleaner::start_ttl_cleaner;
use oidc::{OidcConfig, OidcValidator};
use queue::JobQueue;
use routes::create_router;
use session::{DashboardAuthConfig, SessionManager};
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

    /// Default render watchdog timeout in seconds before terminating a job
    #[arg(long, default_value_t = 1800, env = "J2V_RENDER_TIMEOUT")]
    pub render_timeout: u64,

    /// Optional API key for minimal authentication (enforced via
    /// 'x-api-key' header or 'Authorization: Bearer <key>')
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

    // -- Authentication ----------------------------------------------------
    /// Auth mode: none | api_key | oidc | hybrid. Defaults to `oidc` when
    /// J2V_OIDC_ISSUER is set, `api_key` when only J2V_API_KEY is set.
    #[arg(long, env = "J2V_AUTH_MODE", default_value = "auto")]
    pub auth_mode: String,

    /// Canonical public base URL, e.g. https://video.example.com.
    /// Required in oidc/hybrid mode; used for metadata, redirects, cookies.
    #[arg(long, env = "J2V_BASE_URL")]
    pub base_url: Option<String>,

    /// OIDC issuer URL, e.g. https://id.example.com
    #[arg(long, env = "J2V_OIDC_ISSUER")]
    pub oidc_issuer: Option<String>,

    /// MCP resource URL that must appear in token `aud`,
    /// e.g. https://video.example.com/mcp
    #[arg(long, env = "J2V_OIDC_AUDIENCE")]
    pub oidc_audience: Option<String>,

    /// Explicit JWKS URI override (default: OIDC discovery)
    #[arg(long, env = "J2V_OIDC_JWKS_URI")]
    pub oidc_jwks_uri: Option<String>,

    /// Allowed JWT signing algorithms, comma-separated
    #[arg(long, default_value = "RS256", env = "J2V_OIDC_ALLOWED_ALGS")]
    pub oidc_allowed_algs: String,

    /// Clock skew tolerance in seconds for exp/nbf checks
    #[arg(long, default_value_t = 60, env = "J2V_OIDC_CLOCK_SKEW_SECONDS")]
    pub oidc_clock_skew_seconds: u64,

    /// Explicit opt-in audiences accepted IN ADDITION to J2V_OIDC_AUDIENCE,
    /// comma-separated (client IDs of legacy OAuth clients that cannot send
    /// the RFC 8707 `resource` parameter, e.g. Gemini Web). Empty = strict.
    #[arg(long, default_value = "", env = "J2V_OIDC_ADDITIONAL_AUDIENCES")]
    pub oidc_additional_audiences: String,

    /// Extra scopes every token must carry, comma-separated
    #[arg(long, default_value = "", env = "J2V_OIDC_REQUIRED_SCOPES")]
    pub oidc_required_scopes: String,

    /// Scope hint advertised in WWW-Authenticate challenges
    #[arg(long, default_value = "mcp", env = "J2V_OIDC_SCOPE_HINT")]
    pub oidc_scope_hint: String,

    /// Optional RFC 7662 introspection endpoint (opaque-token providers)
    #[arg(long, env = "J2V_OIDC_INTROSPECTION_URL")]
    pub oidc_introspection_url: Option<String>,

    #[arg(long, env = "J2V_OIDC_INTROSPECTION_CLIENT_ID")]
    pub oidc_introspection_client_id: Option<String>,

    #[arg(long, env = "J2V_OIDC_INTROSPECTION_CLIENT_SECRET")]
    pub oidc_introspection_client_secret: Option<String>,

    // -- Dashboard OIDC login (BFF session) --------------------------------
    /// OIDC client ID for dashboard browser login
    #[arg(long, env = "J2V_OIDC_DASHBOARD_CLIENT_ID")]
    pub oidc_dashboard_client_id: Option<String>,

    #[arg(long, env = "J2V_OIDC_DASHBOARD_CLIENT_SECRET")]
    pub oidc_dashboard_client_secret: Option<String>,

    /// Must be registered at the IdP, e.g.
    /// https://video.example.com/auth/callback
    #[arg(long, env = "J2V_OIDC_DASHBOARD_REDIRECT_URI")]
    pub oidc_dashboard_redirect_uri: Option<String>,

    #[arg(long, default_value = "client_secret_basic", env = "J2V_OIDC_DASHBOARD_TOKEN_AUTH_METHOD")]
    pub oidc_dashboard_token_auth_method: String,

    /// Comma-separated IdP group names allowed into the dashboard
    #[arg(long, default_value = "", env = "J2V_DASHBOARD_ALLOWED_GROUPS")]
    pub dashboard_allowed_groups: String,

    /// Comma-separated IdP group names granted admin (mutate) rights
    #[arg(long, default_value = "", env = "J2V_DASHBOARD_ADMIN_GROUPS")]
    pub dashboard_admin_groups: String,

    /// HMAC secret for dashboard session cookies (min 32 bytes).
    /// Generated ephemerally with a warning when unset.
    #[arg(long, env = "J2V_SESSION_SECRET")]
    pub session_secret: Option<String>,

    /// Dashboard session lifetime in hours
    #[arg(long, default_value_t = 8, env = "J2V_SESSION_TTL_HOURS")]
    pub session_ttl_hours: u64,

    // -- Transport hardening ------------------------------------------------
    /// Extra allowed Host values, comma-separated (base URL host always ok)
    #[arg(long, default_value = "", env = "J2V_ALLOWED_HOSTS")]
    pub allowed_hosts: String,

    /// Allowed browser Origin values, comma-separated
    #[arg(long, default_value = "", env = "J2V_ALLOWED_ORIGINS")]
    pub allowed_origins: String,

    /// Serve /assets/* without authentication
    #[arg(long, default_value_t = true, env = "J2V_PUBLIC_ASSETS")]
    pub public_assets: bool,

    /// Serve /artifacts/* without authentication (NOT recommended)
    #[arg(long, default_value_t = false, env = "J2V_PUBLIC_ARTIFACTS")]
    pub public_artifacts: bool,

    /// Enable workspace file editing/manipulation MCP tools (patch_project, write_project_file, batch_write_project_files, patch_project_file, delete_project_file, read_project_file).
    /// Disabled by default to avoid cluttering toolsets for agents that already possess filesystem tools.
    #[arg(long, alias = "file-tools", env = "J2V_ENABLE_FILE_TOOLS")]
    pub enable_file_tools: bool,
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

fn split_list(s: &str) -> Vec<String> {
    s.split(',')
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

fn host_of(url: &str) -> Option<String> {
    url.split("://")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .map(|s| s.to_string())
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

    // -- Resolve auth mode ---------------------------------------------------
    let has_api_key = args
        .api_key
        .as_deref()
        .map(|k| !k.trim().is_empty())
        .unwrap_or(false);
    let has_oidc = args
        .oidc_issuer
        .as_deref()
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let mut mode = if args.auth_mode.trim().eq_ignore_ascii_case("auto") {
        if has_oidc && has_api_key {
            AuthMode::Hybrid
        } else if has_oidc {
            AuthMode::Oidc
        } else if has_api_key {
            AuthMode::ApiKey
        } else {
            AuthMode::None
        }
    } else {
        AuthMode::parse(&args.auth_mode)
    };
    if matches!(mode, AuthMode::None) && (has_oidc || has_api_key) {
        mode = if has_oidc && has_api_key {
            AuthMode::Hybrid
        } else if has_oidc {
            AuthMode::Oidc
        } else {
            AuthMode::ApiKey
        };
    }
    if matches!(mode, AuthMode::None) {
        warn!(
            host = %args.host,
            "J2V_AUTH_MODE resolved to none: this server is UNAUTHENTICATED. \
             Set J2V_API_KEY or configure OIDC (J2V_OIDC_ISSUER) before exposing it beyond loopback."
        );
    }

    let needs_oidc = mode.allows_oidc();
    if needs_oidc && !has_oidc {
        return Err(
            "J2V_AUTH_MODE requires OIDC but J2V_OIDC_ISSUER is unset".into(),
        );
    }
    if needs_oidc && args.base_url.is_none() {
        return Err("OIDC mode requires J2V_BASE_URL (canonical public URL)".into());
    }

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()?;

    // -- OIDC resource-server validator --------------------------------------
    let oidc_validator = if needs_oidc {
        let issuer = args.oidc_issuer.clone().unwrap_or_default();
        let audience = args
            .oidc_audience
            .clone()
            .or_else(|| args.base_url.clone().map(|b| format!("{}/mcp", b.trim_end_matches('/'))))
            .ok_or("OIDC mode requires J2V_OIDC_AUDIENCE or J2V_BASE_URL")?;
        let mut cfg = OidcConfig::new(issuer, audience);
        cfg.jwks_uri = args
            .oidc_jwks_uri
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        cfg.allowed_algs = OidcConfig::parse_alg_list(&args.oidc_allowed_algs);
        cfg.clock_skew = Duration::from_secs(args.oidc_clock_skew_seconds.max(1));
        cfg.required_scopes = split_list(&args.oidc_required_scopes);
        cfg.additional_audiences = split_list(&args.oidc_additional_audiences);
        if !cfg.additional_audiences.is_empty() {
            warn!(
                "J2V_OIDC_ADDITIONAL_AUDIENCES is set ({} entries): tokens with these \
                 legacy audiences are accepted alongside the MCP resource, and scope \
                 checks are lifted for scopeless legacy tokens (signature, issuer, \
                 expiry and subject are still verified). This weakens RFC 8707 \
                 audience binding; prefer fixing clients to send `resource`.",
                cfg.additional_audiences.len()
            );
        }
        cfg.scope_hint = args.oidc_scope_hint.trim().to_string();
        if cfg.scope_hint.is_empty() {
            cfg.scope_hint = "mcp".to_string();
        }
        cfg.introspection_url = args
            .oidc_introspection_url
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        cfg.introspection_client_id = args
            .oidc_introspection_client_id
            .clone()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        cfg.introspection_client_secret = args
            .oidc_introspection_client_secret
            .clone()
            .filter(|s| !s.trim().is_empty());
        let v = OidcValidator::new(cfg, http.clone());
        v.discover().await;
        // Effective config at INFO so URL/issuer drift (e.g. after a domain
        // move) is visible in logs without needing debug level.
        info!(
            issuer = %v.config().issuer,
            audience = %v.config().audience,
            additional_audiences = v.config().additional_audiences.len(),
            required_scopes = ?v.config().required_scopes,
            "OIDC resource-server validation active"
        );
        Some(v)
    } else {
        None
    };

    // -- Dashboard session manager -------------------------------------------
    let dashboard_client_id = args
        .oidc_dashboard_client_id
        .clone()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let session_manager = if needs_oidc && dashboard_client_id.is_some() {
        let client_id = dashboard_client_id.unwrap();
        let redirect_uri = args
            .oidc_dashboard_redirect_uri
            .clone()
            .or_else(|| {
                args.base_url
                    .clone()
                    .map(|b| format!("{}/auth/callback", b.trim_end_matches('/')))
            })
            .ok_or("dashboard login requires J2V_OIDC_DASHBOARD_REDIRECT_URI or J2V_BASE_URL")?;
        let secret_bytes: Vec<u8> = match args.session_secret.clone() {
            Some(s) if s.len() >= 32 => s.into_bytes(),
            Some(_) => {
                return Err("J2V_SESSION_SECRET must be at least 32 characters".into());
            }
            None => {
                warn!(
                    "J2V_SESSION_SECRET is unset: using an ephemeral session secret. \
                     All dashboard sessions will be invalidated on restart. \
                     Set J2V_SESSION_SECRET to a stable random value in production."
                );
                format!("ephemeral-{}-{}", Uuid::new_v4(), Uuid::new_v4()).into_bytes()
            }
        };
        let secure = args
            .base_url
            .as_deref()
            .map(|b| b.starts_with("https://"))
            .unwrap_or(false);
        let dash_cfg = DashboardAuthConfig {
            enabled: true,
            client_id,
            client_secret: args
                .oidc_dashboard_client_secret
                .clone()
                .filter(|s| !s.trim().is_empty()),
            redirect_uri,
            token_auth_method: args.oidc_dashboard_token_auth_method.trim().to_string(),
            allowed_groups: DashboardAuthConfig::parse_groups(&args.dashboard_allowed_groups),
            admin_groups: DashboardAuthConfig::parse_groups(&args.dashboard_admin_groups),
            session_ttl: Duration::from_secs(args.session_ttl_hours.max(1) * 3600),
            secure_cookies: secure,
        };
        let issuer = args.oidc_issuer.clone().unwrap_or_default();
        let mgr = SessionManager::new(
            dash_cfg,
            &secret_bytes,
            http.clone(),
            issuer,
            Duration::from_secs(args.oidc_clock_skew_seconds.max(1)),
        );
        mgr.discover().await;
        Some(mgr)
    } else {
        if dashboard_client_id.is_none() && needs_oidc {
            info!(
                "dashboard OIDC login is not configured (J2V_OIDC_DASHBOARD_CLIENT_ID unset): \
                 /ui requires an API key session via POST /auth/api-key when an API key is set"
            );
        }
        // API-key-only deployments still need a session manager for the
        // break-glass /auth/api-key login. Use a minimal config.
        if !needs_oidc && has_api_key {
            let secret_bytes: Vec<u8> = match args.session_secret.clone() {
                Some(s) if s.len() >= 32 => s.into_bytes(),
                _ => format!("ephemeral-{}-{}", Uuid::new_v4(), Uuid::new_v4()).into_bytes(),
            };
            let secure = args
                .base_url
                .as_deref()
                .map(|b| b.starts_with("https://"))
                .unwrap_or(false);
            Some(SessionManager::new(
                DashboardAuthConfig {
                    enabled: false,
                    ..DashboardAuthConfig::disabled()
                },
                &secret_bytes,
                http.clone(),
                String::new(),
                Duration::from_secs(60),
            )
            .with_cookie_security(secure))
        } else {
            None
        }
    };

    let mut auth = AuthConfig::new(args.api_key.clone());
    auth.mode = mode;
    auth.oidc = oidc_validator.clone();
    auth.sessions = session_manager.clone();
    auth.base_url = args.base_url.clone().map(|b| b.trim_end_matches('/').to_string());

    // -- Transport allow-lists -------------------------------------------------
    let mut allowed_hosts: Vec<String> = split_list(&args.allowed_hosts);
    if let Some(ref base) = args.base_url {
        if let Some(h) = host_of(base) {
            if !allowed_hosts.iter().any(|x| x == &h) {
                allowed_hosts.push(h);
            }
        }
    }
    let allowed_origins: Vec<String> = split_list(&args.allowed_origins);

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
    )
    .with_render_timeout(args.render_timeout);

    // Start background render worker pool
    start_worker_pool(queue.clone(), notify_rx);

    // Start background TTL cleaner
    start_ttl_cleaner(queue.clone(), args.ttl_hours);

    // Build routes
    let app = create_router(
        queue.clone(),
        auth.clone(),
        routes::ServerSecurityConfig {
            allowed_hosts,
            allowed_origins,
            public_assets: args.public_assets,
            public_artifacts: args.public_artifacts,
            enable_file_tools: args.enable_file_tools,
        },
        cancel_token.clone(),
    );

    let addr: SocketAddr = format!("{}:{}", args.host, args.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;

    println!("\n╔════════════════════════════════════════════════════════════════╗");
    println!("║                   J2V Server & Queue Manager                   ║");
    println!("╠════════════════════════════════════════════════════════════════╣");
    println!("║  • Dashboard UI  : http://{}:{}/ui                          ║", args.host, args.port);
    println!("║  • MCP endpoint  : http://{}:{}/mcp                         ║", args.host, args.port);
    println!("║  • Health Probe  : http://{}:{}/health                      ║", args.host, args.port);
    println!("║  • Concurrency   : {} render worker(s)                       ║", args.concurrency);
    println!("║  • Render Timeout: {}s (watchdog)                           ║", args.render_timeout);
    println!("║  • Auth Mode     : {:?}                                      ║", mode);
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
