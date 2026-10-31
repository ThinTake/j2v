use rmcp::{
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    schemars, tool, tool_handler, tool_router, ServerHandler,
};
use serde::{Deserialize, Serialize};

use crate::models::{RenderJobParams, SubmitJobRequest};
use crate::queue::JobQueue;
use j2v_cli::mcp::handlers::*;
use j2v_cli::mcp::types::*;

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StartRenderParams {
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this or projectPath / project_path.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this or project.")]
    pub project_path: Option<String>,
    #[schemars(description = "Override rendering FPS (e.g. 30 or 60).")]
    pub fps: Option<u32>,
    #[schemars(description = "Video encoder: auto, software, nvenc, qsv, amf, videotoolbox, vaapi.")]
    pub encoder: Option<String>,
    #[schemars(description = "Constant Rate Factor (0-51). Lower means higher quality, default 18.")]
    pub crf: Option<u32>,
    #[schemars(description = "x264 speed preset (ultrafast, superfast, fast, medium, slow).")]
    pub preset: Option<String>,
    #[schemars(description = "Render transparent WebM (VP9 + alpha) instead of MP4.")]
    pub alpha: Option<bool>,
    #[schemars(description = "Hard timeout in seconds before watchdog terminates job (default: 600).")]
    pub timeout_seconds: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetRenderStatusParams {
    #[serde(alias = "job_id")]
    #[schemars(description = "Job ID returned by start_render (e.g. 'job_a1b2c3d4').")]
    pub job_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CancelRenderParams {
    #[serde(alias = "job_id")]
    #[schemars(description = "Job ID to cancel (e.g. 'job_a1b2c3d4').")]
    pub job_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadAssetParams {
    #[schemars(description = "Filename or relative path for the asset (e.g. 'logo.png', 'audio/bgm.mp3', 'icon.svg').")]
    pub filename: String,
    #[serde(alias = "content_base64")]
    #[schemars(description = "Base64-encoded binary content for images, audio tracks, fonts, videos, or 3D models.")]
    pub content_base64: Option<String>,
    #[serde(alias = "content_text")]
    #[schemars(description = "UTF-8 string content for SVG icons, JSON specifications, or CSS files.")]
    pub content_text: Option<String>,
    #[schemars(description = "Optional subdirectory/scope prefix (e.g. 'project1' or a job ID).")]
    pub scope: Option<String>,
    #[schemars(description = "Whether to overwrite existing asset with the same name (default: true).")]
    pub overwrite: Option<bool>,
}

#[derive(Clone)]
pub struct J2vServerMcpServer {
    pub queue: JobQueue,
}

impl J2vServerMcpServer {
    pub fn new(queue: JobQueue) -> Self {
        Self { queue }
    }
}

#[tool_router]
impl J2vServerMcpServer {
    // --- Asynchronous Render Queue Tools ---

    #[tool(
        name = "start_render",
        description = "Submit a long-running video render job to the J2V asynchronous queue. Returns immediately with a job ID and queue position to poll via get_render_status."
    )]
    pub async fn start_render(
        &self,
        Parameters(params): Parameters<StartRenderParams>,
    ) -> CallToolResult {
        let req = SubmitJobRequest {
            project: params.project,
            project_path: params.project_path,
            params: RenderJobParams {
                fps: params.fps,
                encoder: params.encoder,
                crf: params.crf,
                preset: params.preset,
                alpha: params.alpha,
                timeout_seconds: params.timeout_seconds,
            },
        };

        match self.queue.submit_job(req).await {
            Ok(res) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&res).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "submit_render_job",
        description = "Alias for start_render. Enqueue a video render task and return a job ID."
    )]
    pub async fn submit_render_job(
        &self,
        params: Parameters<StartRenderParams>,
    ) -> CallToolResult {
        self.start_render(params).await
    }

    #[tool(
        name = "get_render_status",
        description = "Check status, progress, elapsed time, and video URL of an asynchronous render job."
    )]
    pub async fn get_render_status(
        &self,
        Parameters(params): Parameters<GetRenderStatusParams>,
    ) -> CallToolResult {
        match self.queue.get_job(&params.job_id).await {
            Some(job) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&job).unwrap(),
            )]),
            None => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({
                    "error": format!("Job '{}' not found", params.job_id)
                }))
                .unwrap(),
            )]),
        }
    }

    #[tool(
        name = "check_render_job",
        description = "Alias for get_render_status."
    )]
    pub async fn check_render_job(
        &self,
        params: Parameters<GetRenderStatusParams>,
    ) -> CallToolResult {
        self.get_render_status(params).await
    }

    #[tool(
        name = "cancel_render",
        description = "Cancel an in-progress or queued render job to free up server resources."
    )]
    pub async fn cancel_render(
        &self,
        Parameters(params): Parameters<CancelRenderParams>,
    ) -> CallToolResult {
        match self.queue.cancel_job(&params.job_id).await {
            Ok(cancelled) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({
                    "jobId": params.job_id,
                    "cancelled": cancelled,
                    "message": if cancelled { "Job cancelled" } else { "Job was not pending or active" }
                }))
                .unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    // --- Asset Management Tools ---

    #[tool(
        name = "upload_asset",
        description = "Upload an image, audio file, font, SVG, or video asset to the J2V server assets directory. Returns the stored relative path (assets/<filename>) and URL (/assets/<filename>) to reference in project JSON."
    )]
    pub async fn upload_asset(
        &self,
        Parameters(params): Parameters<UploadAssetParams>,
    ) -> CallToolResult {
        let req = crate::models::UploadAssetRequest {
            filename: params.filename,
            content_base64: params.content_base64,
            content_text: params.content_text,
            scope: params.scope,
            overwrite: params.overwrite.unwrap_or(true),
        };

        match crate::assets::save_asset(&self.queue.assets_dir, req).await {
            Ok(res) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&res).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "list_assets",
        description = "List all uploaded assets in the J2V server asset catalog with filenames, paths, sizes, and MIME types."
    )]
    pub async fn list_assets(&self) -> CallToolResult {
        let assets = crate::assets::list_assets_in_dir(&self.queue.assets_dir).await;
        CallToolResult::success(vec![ContentBlock::text(
            serde_json::to_string_pretty(&assets).unwrap(),
        )])
    }

    // --- Synchronous Fast Tools (Delegated to Core Handlers) ---

    #[tool(
        name = "validate_project",
        description = "Validate a J2V video project JSON. Returns validation success status and any errors with exact RFC 6902 JSON Pointers (/scenes/0/nodes/1/attrs/src)."
    )]
    pub async fn validate_project(
        &self,
        Parameters(params): Parameters<ValidateProjectParams>,
    ) -> CallToolResult {
        handle_validate_project(params)
    }

    #[tool(
        name = "inspect_timeline",
        description = "Inspect the resolved project timeline, cumulative scene start/end boundaries, node schedules, and pre-flight timing anomaly warnings without running a full video render."
    )]
    pub async fn inspect_timeline(
        &self,
        Parameters(params): Parameters<InspectTimelineParams>,
    ) -> CallToolResult {
        handle_inspect_timeline(params)
    }

    #[tool(
        name = "get_duration",
        description = "Calculate instant total project duration and individual scene intervals in seconds and frames without rendering pixels."
    )]
    pub async fn get_duration(
        &self,
        Parameters(params): Parameters<GetDurationParams>,
    ) -> CallToolResult {
        handle_get_duration(params)
    }

    #[tool(
        name = "capture_frame",
        description = "Extract and render a single frame at a specific timeline timestamp to an image file (PNG, JPEG, WebP) or return metadata."
    )]
    pub async fn capture_frame(
        &self,
        Parameters(params): Parameters<CaptureFrameParams>,
    ) -> CallToolResult {
        handle_capture_frame(params)
    }

    #[tool(
        name = "capture_strip",
        description = "Generate an evenly sampled contact sheet / filmstrip image across the project timeline or a specific scene."
    )]
    pub async fn capture_strip(
        &self,
        Parameters(params): Parameters<CaptureStripParams>,
    ) -> CallToolResult {
        handle_capture_strip(params)
    }

    #[tool(
        name = "patch_project",
        description = "Apply RFC 6902 JSON Patch operations to a project. Supports dry-run validation, atomic application, and returns detailed diagnostic results."
    )]
    pub async fn patch_project(
        &self,
        Parameters(params): Parameters<PatchProjectParams>,
    ) -> CallToolResult {
        handle_patch_project(params)
    }

    #[tool(
        name = "list_docs",
        description = "List all embedded documentation guides with token count estimates."
    )]
    pub async fn list_docs(
        &self,
        Parameters(params): Parameters<ListDocsParams>,
    ) -> CallToolResult {
        handle_list_docs(params)
    }

    #[tool(
        name = "get_doc",
        description = "Retrieve the full text of an embedded documentation page by its id."
    )]
    pub async fn get_doc(
        &self,
        Parameters(params): Parameters<GetDocParams>,
    ) -> CallToolResult {
        handle_get_doc(params)
    }

    #[tool(
        name = "search_docs",
        description = "Ranked keyword search across the embedded J2V documentation catalog."
    )]
    pub async fn search_docs(
        &self,
        Parameters(params): Parameters<SearchDocsParams>,
    ) -> CallToolResult {
        handle_search_docs(params)
    }

    #[tool(
        name = "list_nodes",
        description = "List all 54 supported J2V node tags grouped into categories."
    )]
    pub async fn list_nodes(
        &self,
        Parameters(params): Parameters<ListNodesParams>,
    ) -> CallToolResult {
        handle_list_nodes(params)
    }

    #[tool(
        name = "list_styles",
        description = "List all 156 supported CSS style properties in J2V."
    )]
    pub async fn list_styles(&self) -> CallToolResult {
        handle_list_styles()
    }

    #[tool(
        name = "check_connected_services",
        description = "Check health and connectivity status of connected services (MMS Forced Aligner, Supertonic TTS, Sarvam AI). Reports latency, active endpoints, and whether the renderer can use the aligner."
    )]
    pub async fn check_connected_services(&self) -> CallToolResult {
        let checker = crate::services_health::ServicesHealthChecker::new();
        let report = checker.check_all().await;
        CallToolResult::success(vec![ContentBlock::text(
            serde_json::to_string_pretty(&report).unwrap(),
        )])
    }
}

#[tool_handler(
    name = "j2v-server",
    version = "0.1.0",
    instructions = "Native J2V HTTP Video Rendering Service, Asynchronous Queue & MCP Server"
)]
impl ServerHandler for J2vServerMcpServer {
    async fn list_tools(
        &self,
        _request: Option<rmcp::model::PaginatedRequestParams>,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::ErrorData> {
        let supports_cache_hints = context.protocol_version().is_some_and(|version| {
            version >= rmcp::model::ProtocolVersion::V_2026_07_28
        });
        let tools = j2v_cli::mcp::schema::sanitize_tools(Self::tool_router().list_all());
        Ok(rmcp::model::ListToolsResult {
            result_type: Some(rmcp::model::ResultType::COMPLETE),
            tools,
            meta: None,
            next_cursor: None,
            ttl_ms: supports_cache_hints.then_some(0),
            cache_scope: supports_cache_hints.then_some(rmcp::model::CacheScope::Public),
        })
    }

    fn get_tool(&self, name: &str) -> Option<rmcp::model::Tool> {
        let mut tool = Self::tool_router().get(name).cloned()?;
        j2v_cli::mcp::schema::sanitize_tool(&mut tool);
        Some(tool)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_mcp_schema_portability() {
        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let auth = crate::auth::AuthConfig::new(None, None);
        let queue = JobQueue::new(
            ".j2v/test_artifacts",
            ".j2v/test_assets",
            1,
            auth,
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue);

        let tool_names = [
            "start_render",
            "get_render_status",
            "cancel_render",
            "upload_asset",
            "list_assets",
            "submit_render_job",
            "check_render_job",
            "validate_project",
            "inspect_timeline",
            "get_duration",
            "capture_frame",
            "capture_strip",
            "patch_project",
            "list_docs",
            "get_doc",
            "search_docs",
            "list_nodes",
            "list_styles",
            "check_connected_services",
        ];

        for name in &tool_names {
            let tool = server
                .get_tool(name)
                .unwrap_or_else(|| panic!("Tool '{}' should exist on server", name));
            let schema_val = serde_json::Value::Object((*tool.input_schema).clone());

            if let Some(props) = schema_val.get("properties").and_then(|p| p.as_object()) {
                for (prop_name, prop_val) in props {
                    // 1. Ensure type is NEVER an array (OpenAPI / Gemini portability requirement)
                    if let Some(type_val) = prop_val.get("type") {
                        assert!(
                            !type_val.is_array(),
                            "Server tool '{}' property '{}' has array type: {:?}",
                            tool.name,
                            prop_name,
                            type_val
                        );
                    }

                    // 2. Ensure property has at least one validation keyword
                    let has_validation = prop_val.get("type").is_some()
                        || prop_val.get("anyOf").is_some()
                        || prop_val.get("oneOf").is_some()
                        || prop_val.get("allOf").is_some()
                        || prop_val.get("$ref").is_some()
                        || prop_val.get("enum").is_some()
                        || prop_val.get("const").is_some();
                    assert!(
                        has_validation,
                        "Server tool '{}' property '{}' carries no validation keywords: {:?}",
                        tool.name,
                        prop_name,
                        prop_val
                    );
                }
            }
        }
    }
}

