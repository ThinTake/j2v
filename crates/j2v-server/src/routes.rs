use axum::{
    extract::{FromRef, Multipart, Path, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Extension, Json, Router,
};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use tower_http::cors::CorsLayer;

use crate::assets::{delete_asset_file, list_assets_in_dir, sanitize_rel_path, save_asset};
use crate::auth::{require_auth_middleware, AuthConfig};
use crate::mcp_tools::J2vServerMcpServer;
use crate::models::{JobRecord, SubmitJobRequest, UploadAssetRequest, UploadAssetResponse};
use crate::oauth::{
    oauth_authorization_server_handler, oauth_authorize_get_handler, oauth_authorize_post_handler,
    oauth_protected_resource_handler, oauth_revoke_handler, oauth_token_handler, OAuthManager,
};
use crate::queue::JobQueue;
use crate::ui::render_dashboard_html;

#[derive(Clone)]
pub struct AppState {
    pub queue: JobQueue,
    pub oauth: OAuthManager,
    pub auth: AuthConfig,
}

impl FromRef<AppState> for JobQueue {
    fn from_ref(state: &AppState) -> Self {
        state.queue.clone()
    }
}

impl FromRef<AppState> for OAuthManager {
    fn from_ref(state: &AppState) -> Self {
        state.oauth.clone()
    }
}

impl FromRef<AppState> for AuthConfig {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}

pub fn create_router(
    queue: JobQueue,
    auth: AuthConfig,
    oauth: OAuthManager,
    cancel_token: CancellationToken,
) -> Router {
    // 1. Initialize Streamable HTTP MCP Service
    let mcp_server = J2vServerMcpServer::new(queue.clone());
    let mut mcp_config = StreamableHttpServerConfig::default();
    mcp_config.cancellation_token = cancel_token;
    // Allow all inbound hosts for flexibility in LAN/Docker/Cloud
    mcp_config = mcp_config.with_allowed_hosts(Vec::<String>::new());

    let mcp_service: StreamableHttpService<J2vServerMcpServer, LocalSessionManager> =
        StreamableHttpService::new(move || Ok(mcp_server.clone()), Default::default(), mcp_config);

    let app_state = AppState {
        queue,
        oauth,
        auth: auth.clone(),
    };

    // 2. Build Axum Router
    Router::<AppState>::new()
        .route("/", get(ui_handler))
        .route("/ui", get(ui_handler))
        .route("/health", get(health_handler))
        .route("/api/stats", get(stats_handler))
        .route("/api/services", get(services_handler))
        .route("/api/jobs", get(list_jobs_handler).post(submit_job_handler))
        .route("/api/jobs/{id}", get(get_job_handler).delete(cancel_job_handler))
        .route("/api/jobs/{id}/cancel", post(cancel_job_handler))
        .route("/api/validate", post(validate_handler))
        .route("/api/frame", post(frame_handler))
        .route("/api/assets", get(list_assets_handler).post(upload_asset_json_handler))
        .route("/api/assets/upload", post(upload_asset_multipart_handler))
        .route("/api/assets/{*path}", delete(delete_asset_handler))
        .route("/assets/{*path}", get(serve_asset))
        .route("/artifacts/{job_id}/{filename}", get(serve_artifact))
        // RFC 9728 & RFC 8414 OAuth 2.0 / 2.1 endpoints
        .route("/.well-known/oauth-protected-resource", get(oauth_protected_resource_handler))
        .route("/.well-known/oauth-authorization-server", get(oauth_authorization_server_handler))
        .route("/.well-known/openid-configuration", get(oauth_authorization_server_handler))
        .route("/oauth/authorize", get(oauth_authorize_get_handler).post(oauth_authorize_post_handler))
        .route("/oauth/token", post(oauth_token_handler))
        .route("/oauth/revoke", post(oauth_revoke_handler))
        .nest_service("/mcp", mcp_service)
        .layer(axum::middleware::from_fn(require_auth_middleware))
        .layer(Extension(auth))
        .layer(CorsLayer::permissive())
        .with_state(app_state)
}

async fn ui_handler() -> Html<&'static str> {
    Html(render_dashboard_html())
}

async fn health_handler(State(queue): State<JobQueue>) -> impl IntoResponse {
    let stats = queue.get_stats().await;
    let checker = crate::services_health::ServicesHealthChecker::new();
    let services = checker.check_all().await;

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
    let services = checker.check_all().await;
    Json(services)
}

async fn stats_handler(State(queue): State<JobQueue>) -> impl IntoResponse {
    let mut stats = queue.get_stats().await;
    let checker = crate::services_health::ServicesHealthChecker::new();
    stats.services = Some(checker.check_all().await);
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
    let project_val = if payload.get("project").is_some() {
        payload.get("project").unwrap().clone()
    } else {
        payload
    };

    let validation = j2v_types::validate_project_value(&project_val);
    Json(validation).into_response()
}

async fn frame_handler(Json(payload): Json<j2v_cli::mcp::types::CaptureFrameParams>) -> Response {
    let tool_res = j2v_cli::mcp::handlers::handle_capture_frame(payload);
    Json(tool_res).into_response()
}

async fn serve_artifact(
    State(queue): State<JobQueue>,
    Path((job_id, filename)): Path<(String, String)>,
) -> Result<impl IntoResponse, StatusCode> {
    if job_id.contains("..") || filename.contains("..") {
        return Err(StatusCode::BAD_REQUEST);
    }

    let file_path = queue.artifacts_dir.join(&job_id).join(&filename);
    if !file_path.exists() {
        return Err(StatusCode::NOT_FOUND);
    }

    let mime_type = mime_guess::from_path(&filename)
        .first_or_octet_stream()
        .to_string();

    let data = tokio::fs::read(&file_path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        [(header::CONTENT_TYPE, mime_type)],
        data,
    ))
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
) -> Result<impl IntoResponse, StatusCode> {
    let sanitized = sanitize_rel_path(&path, None).map_err(|_| StatusCode::BAD_REQUEST)?;
    let target = queue.assets_dir.join(&sanitized);

    if !target.exists() || !target.is_file() {
        return Err(StatusCode::NOT_FOUND);
    }

    let mime_type = mime_guess::from_path(&target)
        .first_or_octet_stream()
        .to_string();

    let data = tokio::fs::read(&target)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

    Ok((
        [
            (header::CONTENT_TYPE, mime_type),
            (header::CACHE_CONTROL, "public, max-age=3600".to_string()),
        ],
        data,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tokio_util::sync::CancellationToken;
    use tower::ServiceExt;

    fn build_test_router() -> axum::Router {
        let (notify_tx, _notify_rx) = tokio::sync::mpsc::channel::<()>(10);
        let oauth = OAuthManager::new(None, None, 1, None);
        let auth = AuthConfig::new(None, Some(oauth.clone()));
        let cancel_token = CancellationToken::new();

        let queue = JobQueue::new(
            std::path::Path::new(".j2v/test_artifacts"),
            std::path::Path::new(".j2v/test_assets"),
            1,
            auth.clone(),
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );

        create_router(queue, auth, oauth, cancel_token)
    }

    #[tokio::test]
    async fn test_health_endpoint_returns_services_status() {
        let router = build_test_router();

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
        let router = build_test_router();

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
}
