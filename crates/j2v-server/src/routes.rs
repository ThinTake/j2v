use axum::{
    extract::{FromRef, Multipart, Path, Query, State},
    http::{header, HeaderMap, HeaderName, Method, Request, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{delete, get, post},
    Json, Router,
};
use axum::body::Body;
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tracing::warn;

use crate::assets::{delete_asset_file, list_assets_in_dir, sanitize_rel_path, save_asset};
use crate::auth::{AuthConfig, AuthError, Principal};
use crate::mcp_tools::J2vServerMcpServer;
use crate::models::{JobRecord, SubmitJobRequest, UploadAssetRequest, UploadAssetResponse};
use crate::queue::JobQueue;
use crate::session::{
    api_key_login_handler, callback_handler, login_handler, logout_handler, me_handler,
    SessionManager, SessionState,
};
use crate::ui::render_dashboard_html;

#[derive(Clone)]
pub struct AppState {
    pub queue: JobQueue,
    pub auth: AuthConfig,
    pub session: SessionState,
    pub public_assets: bool,
    pub public_artifacts: bool,
}

impl FromRef<AppState> for JobQueue {
    fn from_ref(state: &AppState) -> Self {
        state.queue.clone()
    }
}

impl FromRef<AppState> for AuthConfig {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}

impl FromRef<AppState> for SessionState {
    fn from_ref(state: &AppState) -> Self {
        state.session.clone()
    }
}

#[derive(Debug, Clone)]
pub struct ServerSecurityConfig {
    pub allowed_hosts: Vec<String>,
    pub allowed_origins: Vec<String>,
    pub public_assets: bool,
    pub public_artifacts: bool,
    pub enable_file_tools: bool,
}

pub fn create_router(
    queue: JobQueue,
    auth: AuthConfig,
    security: ServerSecurityConfig,
    cancel_token: CancellationToken,
) -> Router {
    // 1. Initialize Streamable HTTP MCP Service with host/origin validation.
    // Stateless plain-JSON transport only (no SSE sessions): every reply is
    // a bare `application/json` body so minimal HTTP clients can parse it
    // without an event-stream parser.
    let mcp_server = J2vServerMcpServer::new_with_options(queue.clone(), security.enable_file_tools);
    let mut mcp_config = StreamableHttpServerConfig::default();
    mcp_config.cancellation_token = cancel_token;
    mcp_config = mcp_config
        .with_legacy_session_mode(false)
        .with_json_response(true);
    if security.allowed_hosts.is_empty() {
        // Preserve previous LAN/Docker behavior when nothing is configured,
        // but warn: production should set J2V_ALLOWED_HOSTS.
        mcp_config = mcp_config.with_allowed_hosts(Vec::<String>::new());
    } else {
        mcp_config = mcp_config.with_allowed_hosts(security.allowed_hosts.clone());
    }
    if !security.allowed_origins.is_empty() {
        mcp_config = mcp_config.with_allowed_origins(security.allowed_origins.clone());
    }

    let mcp_service: StreamableHttpService<J2vServerMcpServer, LocalSessionManager> =
        StreamableHttpService::new(move || Ok(mcp_server.clone()), Default::default(), mcp_config);

    let session_state = SessionState {
        sessions: auth.sessions.clone().unwrap_or_else(|| {
            SessionManager::new(
                crate::session::DashboardAuthConfig::disabled(),
                b"unused-session-secret-for-disabled-mode-32",
                reqwest::Client::new(),
                String::new(),
                std::time::Duration::from_secs(60),
            )
        }),
        oidc: auth.oidc.clone(),
        api_key_login_enabled: auth.mode.allows_api_key() && auth.api_key.is_some(),
        api_key: auth.api_key.clone(),
    };

    let app_state = AppState {
        queue,
        auth: auth.clone(),
        session: session_state,
        public_assets: security.public_assets,
        public_artifacts: security.public_artifacts,
    };

    // 2. CORS: same-origin by default; only the configured origins are
    // allowed cross-origin. Non-browser MCP clients send no Origin header
    // and are unaffected.
    let cors = if security.allowed_origins.is_empty() {
        CorsLayer::new()
    } else {
        let origins: Vec<header::HeaderValue> = security
            .allowed_origins
            .iter()
            .filter_map(|o| match o.parse() {
                Ok(v) => Some(v),
                Err(_) => {
                    warn!(origin = %o, "ignoring invalid J2V_ALLOWED_ORIGINS entry");
                    None
                }
            })
            .collect();
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(origins))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                HeaderName::from_static("mcp-session-id"),
                HeaderName::from_static("x-api-key"),
                HeaderName::from_static("x-csrf-token"),
            ])
    };

    // 3. Build Axum Router with explicit public/protected split enforced by
    // the auth middleware below.
    Router::<AppState>::new()
        .route("/", get(ui_handler))
        .route("/ui", get(ui_handler))
        .route("/health", get(health_handler))
        .route("/api/schema", get(schema_handler))
        .route("/api/stats", get(stats_handler))
        .route("/api/services", get(services_handler))
        .route("/api/jobs", get(list_jobs_handler).post(submit_job_handler))
        .route("/api/jobs/{id}", get(get_job_handler).delete(cancel_job_handler))
        .route("/api/jobs/{id}/cancel", post(cancel_job_handler))
        // Projects Workspace Endpoints
        .route("/api/projects", get(list_projects_handler).post(create_project_handler))
        .route("/api/projects/{id}", get(get_project_handler).delete(delete_project_handler))
        .route("/api/projects/{id}/files", get(list_project_files_handler).post(write_project_file_handler))
        .route("/api/projects/{id}/files/batch", post(batch_write_project_files_handler))
        .route("/api/projects/{id}/files/{*path}", get(read_project_file_handler).patch(patch_project_file_handler).delete(delete_project_file_handler))
        .route("/api/projects/{id}/render", post(project_render_handler))
        .route("/api/projects/{id}/validate", post(project_validate_handler))
        .route("/api/projects/{id}/frame", post(project_frame_handler))
        .route("/api/projects/{id}/images", post(project_images_handler))
        .route("/api/projects/{id}/download", get(download_project_handler))
        .route("/api/validate", post(validate_handler))
        .route("/api/frame", post(frame_handler))
        .route("/api/images", post(images_handler))
        .route("/api/assets", get(list_assets_handler).post(upload_asset_json_handler))
        .route("/api/assets/upload", post(upload_asset_multipart_handler))
        .route("/api/assets/{*path}", delete(delete_asset_handler))
        .route("/assets/{*path}", get(serve_asset))
        .route("/artifacts/{job_id}/{filename}", get(serve_artifact))
        // RFC 9728 Protected Resource Metadata (resource server only)
        .route("/.well-known/oauth-protected-resource", get(protected_resource_handler))
        .route("/.well-known/oauth-protected-resource/mcp", get(protected_resource_handler))
        // Dashboard session login (BFF)
        .route("/auth/login", get(login_handler))
        .route("/auth/callback", get(callback_handler))
        .route("/auth/logout", get(logout_handler).post(logout_handler))
        .route("/auth/me", get(me_handler))
        .route("/auth/api-key", post(api_key_login_handler))
        .nest_service("/mcp", mcp_service)
        .layer(middleware::from_fn_with_state(app_state.clone(), auth_middleware))
        .layer(cors)
        .with_state(app_state)
}

// ---------------------------------------------------------------------------
// Central auth middleware
// ---------------------------------------------------------------------------

async fn auth_middleware(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    let method = request.method().clone();

    // -- Public endpoints ----------------------------------------------------
    if path == "/health"
        || path == "/api/services"
        || path == "/api/schema"
        || path == "/.well-known/oauth-protected-resource"
        || path == "/.well-known/oauth-protected-resource/mcp"
        || path == "/auth/login"
        || path == "/auth/callback"
        || path == "/auth/logout"
        || path == "/auth/api-key"
    {
        return next.run(request).await;
    }
    if path == "/assets" || path.starts_with("/assets/") {
        if state.public_assets {
            return next.run(request).await;
        }
        // else fall through to API auth
    } else if path == "/artifacts" || path.starts_with("/artifacts/") {
        if state.public_artifacts {
            return next.run(request).await;
        }
        // else fall through to API auth
    } else if path == "/" || path == "/ui" {
        return dashboard_gate(&state, request, next).await;
    } else if path == "/auth/me" {
        // Handled by the handler itself (returns loginUrl JSON).
        return next.run(request).await;
    }

    // -- MCP: bearer/API key + per-tool scopes --------------------------------
    if path == "/mcp" || path.starts_with("/mcp/") {
        return mcp_gate(&state, request, next).await;
    }

    // -- REST API + artifacts: session, bearer, or API key --------------------
    api_gate(&state, request, next, &method, &path).await
}

async fn dashboard_gate(state: &AppState, request: Request<Body>, next: Next) -> Response {
    if !state.auth.is_required() {
        return next.run(request).await;
    }
    // Valid dashboard session?
    if let Some(ref sessions) = state.auth.sessions {
        if sessions.session_from_headers(request.headers()).is_some() {
            return next.run(request).await;
        }
    }
    // API-key header grants dashboard access (local single-user setups and
    // the pre-login state where the browser cannot send a header — the
    // login page will POST the key to /auth/api-key).
    if state.auth.mode.allows_api_key() {
        if let Some(h) = request.headers().get("x-api-key").and_then(|v| v.to_str().ok()) {
            if state.auth.is_valid_key(h) {
                return next.run(request).await;
            }
        }
        if let Some(bearer) = raw_bearer(request.headers()) {
            if state.auth.is_valid_key(&bearer) {
                return next.run(request).await;
            }
        }
    }
    Redirect::to("/auth/login").into_response()
}

async fn mcp_gate(state: &AppState, request: Request<Body>, next: Next) -> Response {
    // Buffer the JSON-RPC body so tool scopes can be inspected, then
    // re-inject it for the rmcp service.
    let (mut parts, body) = request.into_parts();
    let bytes = match axum::body::to_bytes(body, 8 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return (
                StatusCode::PAYLOAD_TOO_LARGE,
                Json(json!({ "error": "request body too large" })),
            )
                .into_response()
        }
    };

    let principal = match state.auth.authenticate_mcp(&parts.headers).await {
        Ok(p) => p,
        Err(e) => {
            // Missing credentials are routine (new clients discovering);
            // anything else means a token was presented and rejected.
            if matches!(e, crate::auth::AuthError::Missing) {
                tracing::debug!(
                    method = %parts.method,
                    user_agent = ?parts.headers.get(header::USER_AGENT),
                    "MCP request without credentials"
                );
            } else {
                tracing::info!(path = "/mcp", error = %e, "MCP authentication failed");
            }
            return e.into_401(
                &state.auth.resource_metadata_url(&parts.headers),
                &state.auth.scope_hint(),
            );
        }
    };

    // Scope check for tools/call (single + batch). Other methods
    // (initialize, tools/list, ping) require only a valid token.
    // Legacy scopeless tokens (allow-listed clients that cannot request API
    // permissions) are exempt; scoped tokens are enforced normally.
    if parts.method == Method::POST {
        if let Some(names) = crate::scopes::tool_names_from_jsonrpc_body(&bytes) {
            let mut missing: Vec<String> = Vec::new();
            for name in &names {
                let required = crate::scopes::required_scope_for_tool(name);
                if !principal.satisfies(required)
                    && !missing.iter().any(|s| s == required)
                {
                    missing.push(required.to_string());
                }
            }
            if !missing.is_empty() {
                return insufficient_scope(&state.auth, &parts.headers, missing);
            }
        }
    }

    let _ = parts.extensions.insert(AuthenticatedPrincipal(principal.clone()));
    let method_str = parts.method.to_string();
    let user_agent = parts
        .headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("-")
        .to_string();
    let subject = principal.subject.clone();
    // JSON-RPC method names (initialize, tools/list, notifications/...) tell
    // us how far a client gets; only method names are logged, never params.
    let rpc_methods = jsonrpc_method_names(&bytes);
    let request = Request::from_parts(parts, Body::from(bytes));
    let response = next.run(request).await;
    tracing::info!(
        path = "/mcp",
        method = %method_str,
        status = %response.status(),
        subject = %subject,
        user_agent = %user_agent,
        rpc_methods = ?rpc_methods,
        "MCP request completed"
    );
    response
}

/// Extract JSON-RPC method names from a request body for logging.
/// Returns method names only — params are never inspected.
fn jsonrpc_method_names(body: &[u8]) -> Vec<String> {
    // Empty bodies (e.g. GET probes with no payload) carry no method names;
    // log them as empty rather than as invalid JSON.
    if body.iter().all(|b| b.is_ascii_whitespace()) {
        return Vec::new();
    }
    let value: serde_json::Value = match serde_json::from_slice(body) {
        Ok(v) => v,
        Err(_) => return vec!["<invalid-json>".to_string()],
    };
    let mut out = Vec::new();
    match &value {
        serde_json::Value::Array(items) => {
            for item in items {
                if let Some(m) = item.get("method").and_then(|m| m.as_str()) {
                    out.push(m.to_string());
                }
            }
        }
        serde_json::Value::Object(_) => {
            if let Some(m) = value.get("method").and_then(|m| m.as_str()) {
                out.push(m.to_string());
            }
        }
        _ => {}
    }
    if out.is_empty() {
        out.push("<no-method>".to_string());
    }
    out
}

async fn api_gate(
    state: &AppState,
    request: Request<Body>,
    next: Next,
    method: &Method,
    path: &str,
) -> Response {
    let (principal, session_claims) = match state.auth.authenticate_api(request.headers()).await {
        Ok(v) => v,
        Err(e) => {
            if matches!(e, crate::auth::AuthError::Missing) {
                tracing::debug!(
                    method = %method,
                    path = %path,
                    user_agent = ?request.headers().get(header::USER_AGENT),
                    "API request without credentials"
                );
            } else {
                tracing::info!(path = %path, error = %e, "API authentication failed");
            }
            return e.into_401(
                &state.auth.resource_metadata_url(request.headers()),
                &state.auth.scope_hint(),
            );
        }
    };

    // CSRF for cookie-authenticated mutations.
    if let Some(ref claims) = session_claims {
        if !(method == Method::GET || method == Method::HEAD || method == Method::OPTIONS) {
            let sessions = state.auth.sessions.as_ref();
            let ok = sessions.map(|s| s.check_csrf(request.headers(), claims)).unwrap_or(false);
            if !ok {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({
                        "error": "csrf",
                        "message": "Missing or invalid X-CSRF-Token header for session authentication.",
                    })),
                )
                    .into_response();
            }
        }
    }

    // Authorization.
    let authorized = match principal.kind {
        crate::auth::PrincipalKind::Session => {
            if method == Method::GET || method == Method::HEAD || method == Method::OPTIONS {
                principal.role.is_some()
            } else {
                principal.is_admin()
            }
        }
        _ => {
            let required = crate::scopes::required_scope_for_rest(method.as_str(), path);
            principal.satisfies(required)
        }
    };
    if !authorized {
        match principal.kind {
            crate::auth::PrincipalKind::Session => {
                return AuthError::Forbidden(
                    "Your account has viewer access; an admin group member is required for this action.".into(),
                )
                .into_401(
                    &state.auth.resource_metadata_url(request.headers()),
                    &state.auth.scope_hint(),
                );
            }
            _ => {
                let required =
                    crate::scopes::required_scope_for_rest(method.as_str(), path).to_string();
                return insufficient_scope(&state.auth, request.headers(), vec![required]);
            }
        }
    }

    let mut request = request;
    let subject = principal.subject.clone();
    let user_agent = request
        .headers()
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("-")
        .to_string();
    request.extensions_mut().insert(AuthenticatedPrincipal(principal));
    let response = next.run(request).await;
    // Access log: method/path/status/subject only, never tokens or bodies.
    tracing::info!(
        path = %path,
        method = %method,
        status = %response.status(),
        subject = %subject,
        user_agent = %user_agent,
        "API request completed"
    );
    response
}

fn insufficient_scope(auth: &AuthConfig, headers: &HeaderMap, required: Vec<String>) -> Response {
    AuthError::InsufficientScope { required }.into_401(
        &auth.resource_metadata_url(headers),
        &auth.scope_hint(),
    )
}

fn raw_bearer(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    if raw.len() < 8 || !raw.as_bytes()[..7].eq_ignore_ascii_case(b"bearer ") {
        return None;
    }
    let token = raw[7..].trim();
    if token.is_empty() {
        None
    } else {
        Some(token.to_string())
    }
}

/// Principal of the current request, available to handlers via
/// `request.extensions`.
#[derive(Debug, Clone)]
pub struct AuthenticatedPrincipal(#[allow(dead_code)] pub Principal);

impl std::ops::Deref for AuthenticatedPrincipal {
    type Target = Principal;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

// ---------------------------------------------------------------------------
// RFC 9728 Protected Resource Metadata
// ---------------------------------------------------------------------------

async fn protected_resource_handler(
    State(auth): State<AuthConfig>,
    headers: HeaderMap,
) -> Response {
    if !auth.mode.allows_oidc() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": "OAuth protected-resource metadata is only served in oidc/hybrid mode" })),
        )
            .into_response();
    }
    let base = match auth.base_url.clone() {
        Some(b) => b,
        None => {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(json!({ "error": "server base URL is not configured" })),
            )
                .into_response()
        }
    };
    let issuer = auth
        .oidc
        .as_ref()
        .map(|v| v.config().issuer.clone())
        .unwrap_or_default();
    // Discovery fetches are rare; logging the caller UA shows which clients
    // (ChatGPT, Gemini, n8n, inspector) actually perform OAuth discovery.
    tracing::info!(
        user_agent = ?headers.get(header::USER_AGENT),
        "served OAuth protected-resource metadata"
    );
    Json(json!({
        "resource": format!("{}/mcp", base.trim_end_matches('/')),
        "authorization_servers": [issuer],
        "scopes_supported": ["mcp", "mcp:read", "mcp:write", "mcp:admin"],
        "bearer_methods_supported": ["header"],
    }))
    .into_response()
}

// ---------------------------------------------------------------------------
// Handlers (unchanged business logic)
// ---------------------------------------------------------------------------

async fn ui_handler(State(state): State<AppState>) -> Response {
    // The middleware already gated /ui; re-check here for direct handler use.
    if state.auth.is_required() {
        // Serve the dashboard; the page itself checks /auth/me and redirects
        // to /auth/login when the session is missing.
    }
    Html(render_dashboard_html()).into_response()
}

async fn health_handler(State(queue): State<JobQueue>) -> impl IntoResponse {
    let stats = queue.get_stats().await;
    let checker = crate::services_health::ServicesHealthChecker::new();
    let services = checker.check_all_cached().await;

    let overall_status = if services.aligner.status == crate::services_health::ServiceStatusKind::Unreachable
        || services.supertonic.status == crate::services_health::ServiceStatusKind::Unreachable
    {
        "degraded"
    } else {
        "ok"
    };

    Json(json!({
        "status": overall_status,
        "service": "j2v-server",
        "version": stats.version,
        "uptimeSeconds": stats.uptime_seconds,
        "activeRenders": stats.active_jobs,
        "queuedTasks": stats.queued_jobs,
        "services": services
    }))
}

async fn services_handler() -> impl IntoResponse {
    let checker = crate::services_health::ServicesHealthChecker::new();
    let services = checker.check_all_cached().await;
    Json(services)
}

#[derive(Debug, serde::Deserialize)]
pub struct SchemaQuery {
    pub section: Option<String>,
}

async fn schema_handler(Query(query): Query<SchemaQuery>) -> impl IntoResponse {
    let spec = j2v_types::get_project_spec(query.section.as_deref());
    Json(spec)
}

async fn stats_handler(State(queue): State<JobQueue>) -> Json<crate::models::ServerStats> {
    let mut stats = queue.get_stats().await;
    let checker = crate::services_health::ServicesHealthChecker::new();
    stats.services = Some(checker.check_all_cached().await);
    Json(stats)
}

async fn list_jobs_handler(State(queue): State<JobQueue>) -> Json<Vec<JobRecord>> {
    let jobs = queue.list_jobs().await;
    Json(jobs)
}

async fn submit_job_handler(
    State(queue): State<JobQueue>,
    Json(payload): Json<SubmitJobRequest>,
) -> Response {
    match queue.submit_job(payload).await {
        Ok(res) => (StatusCode::ACCEPTED, Json(res)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn get_job_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
) -> Response {
    match queue.get_job(&id).await {
        Some(job) => Json(job).into_response(),
        None => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Job '{}' not found", id) })),
        )
            .into_response(),
    }
}

async fn cancel_job_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
) -> Response {
    match queue.cancel_job(&id).await {
        Ok(cancelled) => Json(json!({
            "jobId": id,
            "cancelled": cancelled,
            "message": if cancelled { "Job cancelled" } else { "Job was not pending or active" }
        }))
        .into_response(),
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e })),
        )
            .into_response(),
    }
}

async fn validate_handler(Json(payload): Json<serde_json::Value>) -> Response {
    let project_val = if let Some(project) = payload.get("project") {
        project.clone()
    } else {
        payload
    };
    let base_dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    match j2v_cli::project_load::validate_project_value_with_options(
        &project_val,
        &base_dir,
        None,
        None,
        None,
        None,
    ) {
        Ok((report, _)) => Json(report).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn frame_handler(Json(payload): Json<j2v_cli::mcp::types::CaptureFrameParams>) -> Response {
    let tool_res = j2v_cli::mcp::handlers::handle_capture_frame(payload);
    Json(tool_res).into_response()
}

#[derive(Debug, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProjectImagesRequest {
    #[serde(alias = "project_file")]
    project_file: Option<String>,
    output: Option<String>,
    only: Option<Vec<String>>,
    format: Option<String>,
    quality: Option<u8>,
    scale: Option<f32>,
    width: Option<u32>,
    #[serde(alias = "inspect_overlay")]
    inspect_overlay: Option<bool>,
    #[serde(rename = "includeImages", alias = "include_images")]
    _include_images: Option<bool>,
}

#[derive(Debug, Default, Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct InlineImagesOptions {
    only: Option<Vec<String>>,
    format: Option<String>,
    quality: Option<u8>,
    scale: Option<f32>,
    width: Option<u32>,
    #[serde(alias = "inspect_overlay")]
    inspect_overlay: Option<bool>,
    #[serde(alias = "include_images")]
    include_images: Option<bool>,
}

fn tool_result_is_error(result: &rmcp::model::CallToolResult) -> bool {
    result.is_error == Some(true)
}

fn tool_result_payload(result: &rmcp::model::CallToolResult) -> Option<serde_json::Value> {
    result.content.iter().find_map(|block| match block {
        rmcp::model::ContentBlock::Text(text) => {
            serde_json::from_str::<serde_json::Value>(&text.text).ok()
        }
        _ => None,
    })
}

fn workspace_relative_output(project_dir: &std::path::Path, raw: &str) -> Option<String> {
    let base = project_dir.canonicalize().ok()?;
    let target = std::path::Path::new(raw).canonicalize().ok()?;
    let rel = target.strip_prefix(&base).ok()?;
    Some(rel.to_string_lossy().replace('\\', "/"))
}

fn image_mime_type(format: &str) -> &'static str {
    match format.trim().to_ascii_lowercase().as_str() {
        "jpeg" | "jpg" => "image/jpeg",
        "webp" => "image/webp",
        _ => "image/png",
    }
}

fn parse_inline_options(payload: &serde_json::Value) -> InlineImagesOptions {
    let mut opts: InlineImagesOptions = serde_json::from_value(payload.clone()).unwrap_or_default();
    if let Some(nested) = payload.get("options") {
        if let Ok(nested_opts) = serde_json::from_value::<InlineImagesOptions>(nested.clone()) {
            if nested_opts.only.is_some() {
                opts.only = nested_opts.only;
            }
            if nested_opts.format.is_some() {
                opts.format = nested_opts.format;
            }
            if nested_opts.quality.is_some() {
                opts.quality = nested_opts.quality;
            }
            if nested_opts.scale.is_some() {
                opts.scale = nested_opts.scale;
            }
            if nested_opts.width.is_some() {
                opts.width = nested_opts.width;
            }
            if nested_opts.inspect_overlay.is_some() {
                opts.inspect_overlay = nested_opts.inspect_overlay;
            }
            if nested_opts.include_images.is_some() {
                opts.include_images = nested_opts.include_images;
            }
        }
    }
    opts
}

fn extract_inline_project(payload: serde_json::Value) -> serde_json::Value {
    if let Some(project) = payload.get("project") {
        return project.clone();
    }
    if let Some(obj) = payload.as_object() {
        if obj.contains_key("images") || obj.contains_key("scenes") {
            let mut cleaned = serde_json::Map::new();
            for (key, value) in obj {
                if matches!(
                    key.as_str(),
                    "only"
                        | "format"
                        | "quality"
                        | "scale"
                        | "width"
                        | "inspectOverlay"
                        | "inspect_overlay"
                        | "includeImages"
                        | "include_images"
                        | "options"
                ) {
                    continue;
                }
                cleaned.insert(key.clone(), value.clone());
            }
            return serde_json::Value::Object(cleaned);
        }
    }
    payload
}

struct TempDirCleanup(std::path::PathBuf);

impl Drop for TempDirCleanup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn project_images_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
    Json(req): Json<ProjectImagesRequest>,
) -> Response {
    let pid = match crate::projects::sanitize_project_id(&id) {
        Ok(p) => p,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    };
    let project_dir = queue.projects_dir.join(&pid);
    if !project_dir.is_dir() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Project workspace '{}' does not exist", pid) })),
        )
            .into_response();
    }
    let file_rel = req.project_file.as_deref().unwrap_or("project.json");
    let project_file = match j2v_types::join_contained(&project_dir, file_rel) {
        Some(p) => p,
        None => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": format!("Project file '{}' escapes the project workspace", file_rel)
                })),
            )
                .into_response()
        }
    };
    if !project_file.is_file() {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({
                "error": format!("Project file '{}' not found in workspace '{}'", file_rel, pid)
            })),
        )
            .into_response();
    }
    let output_path = match req.output.as_deref() {
        Some(o) => match j2v_types::join_contained(&project_dir, o) {
            Some(p) => p,
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": format!("Output path '{}' escapes the project workspace", o)
                    })),
                )
                    .into_response()
            }
        },
        None => project_dir.join(".j2v").join("images"),
    };
    let render_params = j2v_cli::mcp::types::RenderImagesParams {
        project_path: Some(project_file.to_string_lossy().to_string()),
        project_json: None,
        output: Some(output_path.to_string_lossy().to_string()),
        only: req.only,
        format: req.format,
        quality: req.quality,
        scale: req.scale,
        width: req.width,
        inspect_overlay: req.inspect_overlay,
        include_images: Some(false),
    };
    let result = match tokio::task::spawn_blocking(move || {
        j2v_cli::mcp::handlers::handle_render_images(render_params)
    })
    .await
    {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("render_images task failed: {}", e) })),
            )
                .into_response()
        }
    };
    let mut payload = match tool_result_payload(&result) {
        Some(p) => p,
        None => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "render_images returned no JSON payload" })),
            )
                .into_response()
        }
    };
    if tool_result_is_error(&result) {
        return (StatusCode::BAD_REQUEST, Json(payload)).into_response();
    }
    if let Some(images) = payload.get_mut("images").and_then(|v| v.as_array_mut()) {
        for image in images.iter_mut() {
            let abs = image
                .get("outputPath")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            if let Some(abs) = abs {
                if let Some(rel) = workspace_relative_output(&project_dir, &abs) {
                    image["outputPath"] = json!(rel);
                    image["url"] = json!(format!("/api/projects/{}/files/{}", pid, rel));
                }
            }
        }
    }
    if let Some(dir_str) = payload
        .get("outputDir")
        .and_then(|v| v.as_str())
        .map(str::to_string)
    {
        if let Some(rel) = workspace_relative_output(&project_dir, &dir_str) {
            payload["outputDir"] = json!(rel);
        }
    }
    Json(payload).into_response()
}

async fn images_handler(
    Query(query): Query<std::collections::HashMap<String, String>>,
    headers: HeaderMap,
    Json(payload): Json<serde_json::Value>,
) -> Response {
    use base64::Engine as _;
    let options = parse_inline_options(&payload);
    let include_images_opt = options.include_images;
    let want_raw = query
        .get("raw")
        .map(|v| v == "true" || v == "1")
        .unwrap_or(false)
        || headers
            .get(header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.to_ascii_lowercase().contains("image/"))
            .unwrap_or(false);
    let project = extract_inline_project(payload);
    let job_dir = format!(".j2v/images/{}", uuid::Uuid::new_v4().simple());
    let _cleanup = TempDirCleanup(std::path::PathBuf::from(&job_dir));
    let render_params = j2v_cli::mcp::types::RenderImagesParams {
        project_path: None,
        project_json: Some(project),
        output: Some(job_dir),
        only: options.only,
        format: options.format,
        quality: options.quality,
        scale: options.scale,
        width: options.width,
        inspect_overlay: options.inspect_overlay,
        include_images: Some(false),
    };
    let result = match tokio::task::spawn_blocking(move || {
        j2v_cli::mcp::handlers::handle_render_images(render_params)
    })
    .await
    {
        Ok(r) => r,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("render_images task failed: {}", e) })),
            )
                .into_response()
        }
    };
    let mut payload = match tool_result_payload(&result) {
        Some(p) => p,
        None => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": "render_images returned no JSON payload" })),
            )
                .into_response()
        }
    };
    if tool_result_is_error(&result) {
        return (StatusCode::BAD_REQUEST, Json(payload)).into_response();
    }
    if want_raw {
        let images = payload
            .get("images")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if images.len() != 1 {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "error": "raw image output requires exactly one selected image",
                    "count": images.len()
                })),
            )
                .into_response();
        }
        let image = &images[0];
        let path_str = match image.get("outputPath").and_then(|v| v.as_str()) {
            Some(p) => p,
            None => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": "render_images outputPath missing" })),
                )
                    .into_response()
            }
        };
        let bytes = match tokio::fs::read(path_str).await {
            Ok(b) => b,
            Err(e) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(json!({ "error": format!("Failed to read rendered image: {}", e) })),
                )
                    .into_response()
            }
        };
        let format_str = image
            .get("format")
            .and_then(|v| v.as_str())
            .unwrap_or("png");
        let mime = image_mime_type(format_str);
        return (
            [(header::CONTENT_TYPE, mime.to_string())],
            bytes,
        )
            .into_response();
    }

    let image_count = payload
        .get("images")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    let want_b64 = include_images_opt.unwrap_or(image_count <= 4);
    let mut extras: Vec<(usize, String, Option<String>)> = Vec::new();
    if let Some(images) = payload.get("images").and_then(|v| v.as_array()) {
        for (idx, image) in images.iter().enumerate() {
            let path_str = image
                .get("outputPath")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let format_str = image
                .get("format")
                .and_then(|v| v.as_str())
                .unwrap_or("png")
                .to_string();
            let mime = image_mime_type(&format_str).to_string();
            let bytes = tokio::fs::read(&path_str).await.ok();
            if let Some(bytes) = bytes {
                let b64 = if want_b64 {
                    Some(base64::engine::general_purpose::STANDARD.encode(&bytes))
                } else {
                    None
                };
                extras.push((idx, mime, b64));
            } else {
                extras.push((idx, mime, None));
            }
        }
    }
    if let Some(obj) = payload.as_object_mut() {
        obj.remove("outputDir");
    }
    if let Some(images) = payload.get_mut("images").and_then(|v| v.as_array_mut()) {
        for (idx, mime, b64) in extras {
            if let Some(item) = images.get_mut(idx) {
                if let Some(obj) = item.as_object_mut() {
                    obj.remove("outputPath");
                }
                item["mimeType"] = json!(mime);
                if let Some(b64) = b64 {
                    item["base64"] = json!(b64);
                }
            }
        }
    }
    Json(payload).into_response()
}

async fn serve_artifact(
    State(queue): State<JobQueue>,
    Path((job_id, filename)): Path<(String, String)>,
) -> Result<Response, StatusCode> {
    // Sanitize each segment, then canonicalize to guarantee containment.
    let clean_job = sanitize_rel_path(&job_id, None).map_err(|_| StatusCode::BAD_REQUEST)?;
    let clean_file = sanitize_rel_path(&filename, None).map_err(|_| StatusCode::BAD_REQUEST)?;
    if clean_job.is_absolute() || clean_file.is_absolute() {
        return Err(StatusCode::BAD_REQUEST);
    }

    let candidate = queue.artifacts_dir.join(&clean_job).join(&clean_file);
    let canonical_base = queue
        .artifacts_dir
        .canonicalize()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let canonical = candidate.canonicalize().map_err(|_| StatusCode::NOT_FOUND)?;
    if !canonical.starts_with(&canonical_base) || !canonical.is_file() {
        return Err(StatusCode::NOT_FOUND);
    }

    let mime_type = mime_guess::from_path(&canonical)
        .first_or_octet_stream()
        .to_string();

    let data = tokio::fs::read(&canonical)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        [(header::CONTENT_TYPE, mime_type)],
        data,
    )
        .into_response())
}

async fn list_assets_handler(State(queue): State<JobQueue>) -> Response {
    let assets = list_assets_in_dir(&queue.assets_dir).await;
    Json(assets).into_response()
}

async fn upload_asset_json_handler(
    State(queue): State<JobQueue>,
    Json(payload): Json<UploadAssetRequest>,
) -> Response {
    match save_asset(&queue.assets_dir, payload).await {
        Ok(res) => (StatusCode::CREATED, Json(res)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn upload_asset_multipart_handler(
    State(queue): State<JobQueue>,
    mut multipart: Multipart,
) -> Response {
    let mut uploaded: Vec<UploadAssetResponse> = Vec::new();

    while let Ok(Some(field)) = multipart.next_field().await {
        let field_name = field.name().unwrap_or_default().to_string();
        let file_name = field.file_name().unwrap_or("unnamed_asset").to_string();

        if file_name.is_empty() {
            continue;
        }

        let data = match field.bytes().await {
            Ok(b) => b,
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({
                        "error": format!("Failed reading field '{}': {}", field_name, e)
                    })),
                )
                    .into_response()
            }
        };

        let req = UploadAssetRequest {
            filename: file_name,
            content_base64: None,
            content_text: None,
            scope: None,
            overwrite: true,
        };

        let rel_path = match sanitize_rel_path(&req.filename, None) {
            Ok(p) => p,
            Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
        };

        let target_path = queue.assets_dir.join(&rel_path);
        if let Some(parent) = target_path.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }

        if let Err(e) = tokio::fs::write(&target_path, &data).await {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(json!({ "error": format!("Failed saving file: {}", e) })),
            )
                .into_response();
        }

        let path_str = rel_path.to_string_lossy().replace('\\', "/");
        let mime_type = mime_guess::from_path(&target_path)
            .first_or_octet_stream()
            .to_string();

        uploaded.push(UploadAssetResponse {
            success: true,
            filename: req.filename,
            path: format!("assets/{}", path_str),
            url: format!("/assets/{}", path_str),
            size_bytes: data.len() as u64,
            mime_type,
            message: format!("Asset successfully saved to assets/{}", path_str),
        });
    }

    if uploaded.is_empty() {
        (
            StatusCode::BAD_REQUEST,
            Json(json!({ "error": "No files found in multipart form" })),
        )
            .into_response()
    } else {
        (StatusCode::CREATED, Json(uploaded)).into_response()
    }
}

async fn delete_asset_handler(
    State(queue): State<JobQueue>,
    Path(path): Path<String>,
) -> Response {
    match delete_asset_file(&queue.assets_dir, &path).await {
        Ok(true) => Json(json!({ "success": true, "message": format!("Asset '{}' deleted", path) }))
            .into_response(),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": format!("Asset '{}' not found", path) })),
        )
            .into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn serve_asset(
    State(queue): State<JobQueue>,
    Path(path): Path<String>,
) -> Result<Response, StatusCode> {
    let sanitized = sanitize_rel_path(&path, None).map_err(|_| StatusCode::BAD_REQUEST)?;
    let target = queue.assets_dir.join(&sanitized);

    let canonical_base = queue
        .assets_dir
        .canonicalize()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let canonical = target.canonicalize().map_err(|_| StatusCode::NOT_FOUND)?;
    if !canonical.starts_with(&canonical_base) || !canonical.is_file() {
        return Err(StatusCode::NOT_FOUND);
    }

    let mime_type = mime_guess::from_path(&canonical)
        .first_or_octet_stream()
        .to_string();

    let data = tokio::fs::read(&canonical)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        [
            (header::CONTENT_TYPE, mime_type),
            (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
        ],
        data,
    )
        .into_response())
}

// --- Project Workspace Handlers ---

async fn list_projects_handler(State(queue): State<JobQueue>) -> Response {
    let projects = crate::projects::list_projects(&queue.projects_dir).await;
    Json(json!({ "projects": projects })).into_response()
}

async fn create_project_handler(
    State(queue): State<JobQueue>,
    Json(payload): Json<crate::models::CreateProjectRequest>,
) -> Response {
    match crate::projects::init_project(&queue.projects_dir, payload).await {
        Ok(info) => (StatusCode::CREATED, Json(info)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn get_project_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
) -> Response {
    match crate::projects::get_project_manifest(&queue.projects_dir, &id).await {
        Ok(manifest) => Json(manifest).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "error": e }))).into_response(),
    }
}

async fn delete_project_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
) -> Response {
    match crate::projects::delete_project(&queue.projects_dir, &id).await {
        Ok(_) => Json(json!({ "projectId": id, "deleted": true })).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "error": e }))).into_response(),
    }
}

async fn list_project_files_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let cat = params.get("category").map(|s| s.as_str());
    match crate::projects::list_project_files(&queue.projects_dir, &id, cat).await {
        Ok(files) => Json(json!({ "files": files })).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "error": e }))).into_response(),
    }
}

async fn read_project_file_handler(
    State(queue): State<JobQueue>,
    Path((id, path)): Path<(String, String)>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    if params.get("raw").map(|s| s == "true" || s == "1").unwrap_or(false) {
        let file_path = match crate::projects::sanitize_project_rel_path(&path) {
            Ok(p) => queue.projects_dir.join(&id).join(p),
            Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
        };
        if !file_path.is_file() {
            return (StatusCode::NOT_FOUND, Json(json!({ "error": "File not found" }))).into_response();
        }
        let mime = mime_guess::from_path(&file_path).first_or_octet_stream().to_string();
        if let Ok(bytes) = tokio::fs::read(&file_path).await {
            return ([(header::CONTENT_TYPE, mime)], bytes).into_response();
        }
    }

    match crate::projects::read_project_file(&queue.projects_dir, &id, &path).await {
        Ok(content) => Json(content).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "error": e }))).into_response(),
    }
}

async fn write_project_file_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
    Json(payload): Json<crate::models::WriteProjectFileRequest>,
) -> Response {
    match crate::projects::write_project_file(&queue.projects_dir, &id, payload).await {
        Ok(info) => (StatusCode::CREATED, Json(info)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn batch_write_project_files_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
    Json(payload): Json<crate::models::BatchWriteProjectFilesRequest>,
) -> Response {
    match crate::projects::batch_write_project_files(&queue.projects_dir, &id, payload.files).await {
        Ok(res) => (StatusCode::CREATED, Json(res)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn patch_project_file_handler(
    State(queue): State<JobQueue>,
    Path((id, path)): Path<(String, String)>,
    Json(mut payload): Json<crate::models::PatchProjectFileRequest>,
) -> Response {
    payload.path = path;
    match crate::projects::patch_project_file(&queue.projects_dir, &id, payload).await {
        Ok(info) => Json(info).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn delete_project_file_handler(
    State(queue): State<JobQueue>,
    Path((id, path)): Path<(String, String)>,
) -> Response {
    match crate::projects::delete_project_file(&queue.projects_dir, &id, &path).await {
        Ok(deleted) => Json(json!({ "projectId": id, "path": path, "deleted": deleted })).into_response(),
        Err(e) => (StatusCode::NOT_FOUND, Json(json!({ "error": e }))).into_response(),
    }
}

async fn project_render_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
    Json(params): Json<Option<crate::models::RenderJobParams>>,
) -> Response {
    let req = SubmitJobRequest {
        project_id: Some(id),
        project: None,
        project_path: None,
        params: params.unwrap_or_default(),
    };
    match queue.submit_job(req).await {
        Ok(res) => (StatusCode::ACCEPTED, Json(res)).into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    }
}

async fn project_validate_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
) -> Response {
    let pid = match crate::projects::sanitize_project_id(&id) {
        Ok(p) => p,
        Err(e) => return (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response(),
    };
    let project_dir = queue.projects_dir.join(&pid);
    let project_file = project_dir.join("project.json");
    if !project_file.is_file() {
        return (StatusCode::NOT_FOUND, Json(json!({ "error": format!("project.json not found in project '{}'", pid) }))).into_response();
    }
    match tokio::fs::read_to_string(&project_file).await {
        Ok(text) => match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(val) => match j2v_cli::project_load::validate_project_value_with_options(
                &val,
                &project_dir,
                Some("project.json"),
                None,
                None,
                None,
            ) {
                Ok((report, _)) => Json(report).into_response(),
                Err(e) => {
                    (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))).into_response()
                }
            },
            Err(e) => (StatusCode::BAD_REQUEST, Json(json!({ "error": format!("Invalid project JSON: {}", e) }))).into_response(),
        },
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": format!("Failed to read project.json: {}", e) }))).into_response(),
    }
}

async fn project_frame_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
    Json(mut payload): Json<j2v_cli::mcp::types::CaptureFrameParams>,
) -> Response {
    payload.project_id = Some(id.clone());
    let project_file = queue.projects_dir.join(&id).join("project.json");
    payload.project_path = Some(project_file.to_string_lossy().to_string());
    let tool_res = j2v_cli::mcp::handlers::handle_capture_frame(payload);
    Json(tool_res).into_response()
}

async fn download_project_handler(
    State(queue): State<JobQueue>,
    Path(id): Path<String>,
) -> Response {
    match crate::projects::build_project_zip(&queue.projects_dir, &id).await {
        Ok(bytes) => {
            // Safe attachment filename derived from the sanitized project id.
            let safe: String = id
                .chars()
                .map(|c| {
                    if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let name = if safe.trim().is_empty() { "project".to_string() } else { safe };
            (
                [
                    (header::CONTENT_TYPE, "application/zip".to_string()),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{}.zip\"", name),
                    ),
                ],
                bytes,
            )
                .into_response()
        }
        Err(e) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "error": e })),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tokio_util::sync::CancellationToken;
    use tower::ServiceExt;

    fn test_security() -> ServerSecurityConfig {
        ServerSecurityConfig {
            allowed_hosts: Vec::new(),
            allowed_origins: Vec::new(),
            public_assets: true,
            public_artifacts: false,
            enable_file_tools: false,
        }
    }

    fn build_router_with(auth: AuthConfig) -> axum::Router {
        let (notify_tx, _notify_rx) = tokio::sync::mpsc::channel::<()>(10);
        let cancel_token = CancellationToken::new();
        let queue = JobQueue::new(
            std::path::Path::new(".j2v/test_artifacts"),
            std::path::Path::new(".j2v/test_assets"),
            std::path::Path::new(".j2v/test_projects"),
            1,
            auth.clone(),
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        create_router(queue, auth, test_security(), cancel_token)
    }

    #[tokio::test]
    async fn test_health_endpoint_returns_services_status() {
        let router = build_router_with(AuthConfig::new(None));

        let response = router
            .oneshot(
                Request::builder()
                    .uri("/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert_eq!(json["service"].as_str(), Some("j2v-server"));
        assert!(json.get("status").is_some());
        assert!(json.get("services").is_some());
        assert!(json["services"].get("aligner").is_some());
        assert!(json["services"].get("supertonic").is_some());
        assert!(json["services"].get("sarvam").is_some());
    }

    #[tokio::test]
    async fn test_api_services_endpoint_returns_report() {
        let router = build_router_with(AuthConfig::new(None));

        let response = router
            .oneshot(
                Request::builder()
                    .uri("/api/services")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);

        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();

        assert!(json.get("aligner").is_some());
        assert!(json.get("supertonic").is_some());
        assert!(json.get("allCriticalHealthy").is_some());
    }

    #[tokio::test]
    async fn test_protected_api_requires_auth_and_emits_challenge() {
        let router = build_router_with(AuthConfig::new(Some("test-key".into())));

        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/jobs")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        let challenge = res
            .headers()
            .get(header::WWW_AUTHENTICATE)
            .expect("WWW-Authenticate required")
            .to_str()
            .unwrap()
            .to_string();
        assert!(challenge.contains("Bearer"));
        assert!(challenge.contains("resource_metadata"));

        // With the API key header, access is granted.
        let res = router
            .oneshot(
                Request::builder()
                    .uri("/api/jobs")
                    .header("x-api-key", "test-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn test_query_string_key_no_longer_accepted() {
        let router = build_router_with(AuthConfig::new(Some("test-key".into())));
        let res = router
            .oneshot(
                Request::builder()
                    .uri("/api/jobs?key=test-key")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[test]
    fn test_jsonrpc_method_names_extraction() {
        let single = br#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#;
        assert_eq!(jsonrpc_method_names(single), vec!["initialize"]);
        let batch = br#"[{"method":"initialize"},{"method":"notifications/initialized"},{"method":"tools/list"}]"#;
        assert_eq!(
            jsonrpc_method_names(batch),
            vec!["initialize", "notifications/initialized", "tools/list"]
        );
        assert_eq!(jsonrpc_method_names(b"not json"), vec!["<invalid-json>"]);
        assert_eq!(jsonrpc_method_names(br#"{"jsonrpc":"2.0","id":1}"#), vec!["<no-method>"]);
        assert!(jsonrpc_method_names(b"").is_empty());
        assert!(jsonrpc_method_names(b"   ").is_empty());
    }

    #[tokio::test]
    async fn test_mcp_rejects_unauthenticated_with_challenge() {
        let router = build_router_with(AuthConfig::new(Some("test-key".into())));
        let res = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/mcp")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        let challenge = res
            .headers()
            .get(header::WWW_AUTHENTICATE)
            .expect("WWW-Authenticate required")
            .to_str()
            .unwrap()
            .to_string();
        // RFC 6750: auth-params must be comma-separated; strict clients
        // (e.g. Gemini Web) reject malformed challenges.
        assert!(challenge.starts_with("Bearer "), "challenge: {}", challenge);
        assert!(challenge.contains("resource_metadata="), "challenge: {}", challenge);
        assert!(
            challenge.contains("\", scope=\"") || challenge.contains(", scope=\""),
            "scope param must be comma-separated: {}",
            challenge
        );
        assert!(!challenge.contains("\" scope=\""), "missing comma: {}", challenge);
    }

    #[tokio::test]
    async fn test_artifact_traversal_blocked() {
        let router = build_router_with(AuthConfig::new(None));
        for bad in [
            "/artifacts/../main.rs/x",
            "/artifacts/..%2F..%2Fsecret/x",
            "/artifacts/C:/Windows/win.ini",
        ] {
            let res = router
                .clone()
                .oneshot(Request::builder().uri(bad).body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert!(
                res.status() == StatusCode::BAD_REQUEST || res.status() == StatusCode::NOT_FOUND,
                "unexpected status for {}: {}",
                bad,
                res.status()
            );
        }
    }

    #[tokio::test]
    async fn test_projects_api_crud_routes() {
        let router = build_router_with(AuthConfig::new(None));

        // 1. List projects initially
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // 2. Create project
        let create_body = serde_json::json!({
            "projectId": "route-test-proj",
            "title": "Route Test Project",
            "preset": "standard-1080p"
        });
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/projects")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&create_body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);

        // 3. Get project manifest
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects/route-test-proj")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // 4. Write template file
        let file_req = serde_json::json!({
            "path": "templates/badge.json",
            "contentText": "{\"tag\": \"div\", \"attrs\": {\"text\": \"Badge\"}}"
        });
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/projects/route-test-proj/files")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&file_req).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::CREATED);

        // 5. Read project file
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects/route-test-proj/files/templates/badge.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // 6. Download project as zip
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects/route-test-proj/download")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("application/zip")
        );
        let disposition = res
            .headers()
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        assert!(
            disposition.contains("route-test-proj.zip"),
            "content-disposition: {}",
            disposition
        );
        let body = axum::body::to_bytes(res.into_body(), 8 * 1024 * 1024)
            .await
            .unwrap();
        assert!(body.len() > 100, "zip body too small: {}", body.len());
        // Zip magic bytes PK..
        assert_eq!(&body[0..2], b"PK");

        // 7. Missing project download is 404
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects/does-not-exist/download")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);

        // 8. Delete project
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/projects/route-test-proj")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        // Clean up test projects directory
        let _ = std::fs::remove_dir_all(".j2v/test_projects");
    }

    fn scratch_root() -> std::path::PathBuf {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join(".j2v");
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn build_router_with_projects(projects_dir: &std::path::Path) -> axum::Router {
        let (notify_tx, _notify_rx) = tokio::sync::mpsc::channel::<()>(10);
        let cancel_token = CancellationToken::new();
        let auth = AuthConfig::new(None);
        let queue = JobQueue::new(
            std::path::Path::new(".j2v/test_artifacts"),
            std::path::Path::new(".j2v/test_assets"),
            projects_dir,
            1,
            auth.clone(),
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        create_router(queue, auth, test_security(), cancel_token)
    }

    fn image_project_json() -> serde_json::Value {
        serde_json::json!({
            "version": "1.0",
            "meta": {
                "title": "route-images",
                "width": 96,
                "height": 64,
                "background": "#0f172a",
                "format": "png"
            },
            "images": [
                { "id": "hero", "nodes": [] }
            ]
        })
    }

    #[tokio::test]
    async fn test_images_schema_and_validate_routes() {
        let router = build_router_with(AuthConfig::new(None));

        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/schema?section=image")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert!(json["imageProject"]["images"].is_array());
        assert!(json.get("projectStructure").is_none());

        let project = image_project_json();
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/validate")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&project).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true, "{json}");
        assert_eq!(json["summary"]["scenes"], 1);

        let mut both = project;
        both["scenes"] = serde_json::json!([{ "id": "s1", "duration": "1s", "nodes": [] }]);
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/validate")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&both).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], false);
        assert!(json["errors"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["message"].as_str().unwrap_or("").contains("mutually exclusive")));
    }

    #[tokio::test]
    async fn test_project_images_route_renders_and_relativizes_urls() {
        let root = tempfile::Builder::new()
            .prefix("j2v-routes-images-")
            .tempdir_in(scratch_root())
            .unwrap();
        let projects = root.path().join("projects");
        let project_dir = projects.join("img-proj");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("project.json"),
            serde_json::to_string_pretty(&image_project_json()).unwrap(),
        )
        .unwrap();
        let router = build_router_with_projects(&projects);

        // /api/projects/{id}/validate auto-detects image projects.
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/projects/img-proj/validate")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true, "{json}");

        // Render image project inside workspace.
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/projects/img-proj/images")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["success"], true, "{json}");
        assert_eq!(json["count"], 1);
        let rel = json["images"][0]["outputPath"].as_str().unwrap();
        assert_eq!(rel, ".j2v/images/hero.png");
        let url = json["images"][0]["url"].as_str().unwrap();
        assert_eq!(url, "/api/projects/img-proj/files/.j2v/images/hero.png");
        assert!(project_dir.join(".j2v/images/hero.png").is_file());

        // Workspace-relative download URL serves the rendered bytes.
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/projects/img-proj/files/.j2v/images/hero.png?raw=true")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));

        // Containment: projectFile and output traversal are rejected.
        for body in [
            serde_json::json!({ "projectFile": "../escape.json" }),
            serde_json::json!({ "output": "../escape.png" }),
            serde_json::json!({ "projectFile": "C:\\evil.json" }),
        ] {
            let res = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/api/projects/img-proj/images")
                        .header("content-type", "application/json")
                        .body(Body::from(serde_json::to_vec(&body).unwrap()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(res.status(), StatusCode::BAD_REQUEST, "body: {body}");
        }
        assert!(!projects.join("escape.png").exists());
        assert!(!root.path().join("escape.png").exists());
    }

    #[tokio::test]
    async fn test_inline_images_route_raw_and_json() {
        let images_before: std::collections::HashSet<std::ffi::OsString> =
            std::fs::read_dir(".j2v/images")
                .map(|entries| {
                    entries
                        .filter_map(Result::ok)
                        .map(|e| e.file_name())
                        .collect()
                })
                .unwrap_or_default();
        let router = build_router_with(AuthConfig::new(None));
        let project = serde_json::json!({
            "version": "1.0",
            "meta": { "width": 64, "height": 48, "background": "#0f172a", "format": "png" },
            "images": [{ "id": "inline-hero", "nodes": [] }]
        });
        let body = serde_json::to_vec(&project).unwrap();

        // Accept: image/* returns raw image bytes.
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/images")
                    .header("content-type", "application/json")
                    .header("accept", "image/png")
                    .body(Body::from(body.clone()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("image/png")
        );
        let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));

        // Otherwise JSON metadata including base64, with temp files cleaned up.
        let project_with_snake_opts = serde_json::json!({
            "version": "1.0",
            "meta": { "width": 64, "height": 48, "background": "#0f172a", "format": "png" },
            "include_images": true,
            "inspect_overlay": false,
            "images": [{ "id": "inline-hero", "nodes": [] }]
        });
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/images")
                    .header("content-type", "application/json")
                    .header("accept", "application/json")
                    .body(Body::from(serde_json::to_vec(&project_with_snake_opts).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let resp_body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&resp_body).unwrap();
        assert_eq!(json["success"], true, "{json}");
        assert_eq!(json["count"], 1);
        assert_eq!(json["images"][0]["mimeType"], "image/png");
        assert!(json.get("outputDir").is_none(), "temp outputDir must be omitted");
        assert!(
            json["images"][0].get("outputPath").is_none(),
            "temp outputPath must be omitted"
        );
        assert!(
            json.get("warnings")
                .and_then(|v| v.as_array())
                .map_or(true, |w| w.is_empty()),
            "snake_case inline options must be stripped cleanly, got: {:?}",
            json.get("warnings")
        );
        let b64 = json["images"][0]["base64"].as_str().unwrap();
        assert!(!b64.is_empty());
        if let Ok(entries) = std::fs::read_dir(".j2v/images") {
            let leaked: Vec<_> = entries
                .filter_map(Result::ok)
                .map(|e| e.file_name())
                .filter(|name| !images_before.contains(name))
                .collect();
            assert!(
                leaked.is_empty(),
                "inline /api/images must not leak temp dirs, found: {:?}",
                leaked
            );
        }

        // ?raw=true also returns raw bytes; multi-image raw is rejected.
        let res = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/images?raw=true")
                    .header("content-type", "application/json")
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok()),
            Some("image/png")
        );
        let _ = axum::body::to_bytes(res.into_body(), usize::MAX).await;

        let multi = serde_json::json!({
            "version": "1.0",
            "meta": { "width": 64, "height": 48, "background": "#0f172a" },
            "images": [
                { "id": "a", "nodes": [] },
                { "id": "b", "nodes": [] }
            ]
        });
        let res = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/images?raw=true")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&multi).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::BAD_REQUEST);
    }
}
