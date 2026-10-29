use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Extension, Json, Router,
};
use rmcp::transport::streamable_http_server::{
    session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;
use tower_http::cors::CorsLayer;

use crate::auth::{require_auth_middleware, AuthConfig};
use crate::mcp_tools::J2vServerMcpServer;
use crate::models::{JobRecord, SubmitJobRequest};
use crate::queue::JobQueue;
use crate::ui::render_dashboard_html;

pub fn create_router(
    queue: JobQueue,
    auth: AuthConfig,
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

    // 2. Build Axum Router
    Router::new()
        .route("/", get(ui_handler))
        .route("/ui", get(ui_handler))
        .route("/health", get(health_handler))
        .route("/api/stats", get(stats_handler))
        .route("/api/jobs", get(list_jobs_handler).post(submit_job_handler))
        .route("/api/jobs/{id}", get(get_job_handler).delete(cancel_job_handler))
        .route("/api/jobs/{id}/cancel", post(cancel_job_handler))
        .route("/api/validate", post(validate_handler))
        .route("/api/frame", post(frame_handler))
        .route("/artifacts/{job_id}/{filename}", get(serve_artifact))
        .nest_service("/mcp", mcp_service)
        .layer(axum::middleware::from_fn(require_auth_middleware))
        .layer(Extension(auth))
        .layer(CorsLayer::permissive())
        .with_state(queue)
}

async fn ui_handler() -> Html<&'static str> {
    Html(render_dashboard_html())
}

async fn health_handler(State(queue): State<JobQueue>) -> impl IntoResponse {
    let stats = queue.get_stats().await;
    Json(json!({
        "status": "ok",
        "service": "j2v-server",
        "version": stats.version,
        "uptimeSeconds": stats.uptime_seconds,
        "activeRenders": stats.active_jobs,
        "queuedTasks": stats.queued_jobs
    }))
}

async fn stats_handler(State(queue): State<JobQueue>) -> impl IntoResponse {
    let stats = queue.get_stats().await;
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
