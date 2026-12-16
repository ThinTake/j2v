use rmcp::{
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    schemars, tool, tool_handler, tool_router, ServerHandler,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::models::{RenderJobParams, SubmitJobRequest};
use crate::queue::JobQueue;
use j2v_cli::mcp::handlers::*;
use j2v_cli::mcp::types::*;

/// Anchors a tool output path inside a project workspace.
///
/// Absolute paths pass through untouched. Relative paths (and the
/// `default_name` fallback when the caller passes none) resolve under
/// `projects/<id>/` so follow-up `read_project_file` / `list_project_files`
/// calls can find them — the core handlers otherwise resolve relative
/// paths against the server process working directory.
fn resolve_workspace_output(
    projects_dir: &Path,
    project_id: &str,
    output: Option<String>,
    default_name: &str,
) -> PathBuf {
    let proj_dir = projects_dir.join(project_id);
    match output {
        Some(o) => {
            let p = PathBuf::from(&o);
            if p.is_absolute() {
                p
            } else {
                proj_dir.join(p)
            }
        }
        None => proj_dir.join(".j2v").join(default_name),
    }
}

/// Rewrites absolute workspace paths in a tool JSON payload back to
/// project-relative form (`outputPath`, `savedTo`), keeping the absolute
/// location under `<key>AbsolutePath`. Best-effort: returns the result
/// unchanged when the payload shape is unexpected.
fn relativize_workspace_paths(result: CallToolResult, workspace_dir: &Path) -> CallToolResult {
    relativize_workspace_paths_keys(result, workspace_dir, &["outputPath", "savedTo"])
}

/// Same as [`relativize_workspace_paths`], for tools whose payload uses other
/// keys (e.g. `preview_voice` returns `path`).
fn relativize_workspace_paths_keys(
    result: CallToolResult,
    workspace_dir: &Path,
    keys: &[&str],
) -> CallToolResult {
    let mut val = match serde_json::to_value(&result) {
        Ok(v) => v,
        Err(_) => return result,
    };
    let prefix = format!(
        "{}/",
        workspace_dir.to_string_lossy().replace('\\', "/").trim_end_matches('/')
    );
    let mut changed = false;
    if let Some(items) = val.get_mut("content").and_then(|c| c.as_array_mut()) {
        for item in items.iter_mut() {
            let is_text = item.get("type").and_then(|t| t.as_str()) == Some("text");
            if !is_text {
                continue;
            }
            let text = match item.get("text").and_then(|t| t.as_str()) {
                Some(t) => t.to_string(),
                None => continue,
            };
            let mut payload: serde_json::Value = match serde_json::from_str(&text) {
                Ok(p) => p,
                Err(_) => continue,
            };
            for key in keys {
                let abs = match payload.get(*key).and_then(|v| v.as_str()) {
                    Some(s) => s.to_string(),
                    None => continue,
                };
                let norm = abs.replace('\\', "/");
                if let Some(rel) = norm.strip_prefix(&prefix) {
                    payload[*key] = serde_json::Value::String(rel.to_string());
                    payload[format!("{}AbsolutePath", *key)] =
                        serde_json::Value::String(abs.clone());
                    if *key == "outputPath" {
                        // Preserve the legacy key while honoring the documented
                        // outputAbsolutePath response contract.
                        payload["outputAbsolutePath"] = serde_json::Value::String(abs.clone());
                    }
                    changed = true;
                }
            }
            if let Some(sheets) = payload.get_mut("sheets").and_then(|s| s.as_array_mut()) {
                for sheet in sheets.iter_mut() {
                    for key in keys {
                        let abs = match sheet.get(*key).and_then(|v| v.as_str()) {
                            Some(s) => s.to_string(),
                            None => continue,
                        };
                        let norm = abs.replace('\\', "/");
                        if let Some(rel) = norm.strip_prefix(&prefix) {
                            sheet[*key] = serde_json::Value::String(rel.to_string());
                            sheet[format!("{}AbsolutePath", *key)] =
                                serde_json::Value::String(abs);
                            changed = true;
                        }
                    }
                }
            }
            if let Some(images) = payload.get_mut("images").and_then(|s| s.as_array_mut()) {
                for image in images.iter_mut() {
                    for key in keys {
                        let abs = match image.get(*key).and_then(|v| v.as_str()) {
                            Some(s) => s.to_string(),
                            None => continue,
                        };
                        let norm = abs.replace('\\', "/");
                        if let Some(rel) = norm.strip_prefix(&prefix) {
                            image[*key] = serde_json::Value::String(rel.to_string());
                            image[format!("{}AbsolutePath", *key)] =
                                serde_json::Value::String(abs.clone());
                            if *key == "outputPath" {
                                image["outputAbsolutePath"] =
                                    serde_json::Value::String(abs);
                            }
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                if let Ok(s) = serde_json::to_string_pretty(&payload) {
                    item["text"] = serde_json::Value::String(s);
                }
            }
        }
    }
    if changed {
        serde_json::from_value(val).unwrap_or(result)
    } else {
        result
    }
}

/// Resolves a workspace-contained image project file and output path inside
/// `projects/<project_id>/`.
pub(crate) fn resolve_image_workspace_paths(
    projects_dir: &Path,
    project_id: &str,
    project_file: Option<&str>,
    output: Option<&str>,
) -> Result<(String, PathBuf, PathBuf, PathBuf), String> {
    let pid = crate::projects::sanitize_project_id(project_id)?;
    let project_dir = projects_dir.join(&pid);
    if !project_dir.is_dir() {
        return Err(format!("Project workspace '{}' does not exist", pid));
    }
    let file_rel = project_file.unwrap_or("project.json");
    let project_file_path = j2v_types::join_contained(&project_dir, file_rel)
        .ok_or_else(|| format!("Project file '{}' escapes the project workspace", file_rel))?;
    if !project_file_path.is_file() {
        return Err(format!(
            "Project file '{}' not found in workspace '{}'",
            file_rel, pid
        ));
    }
    let output_path = match output {
        Some(o) => j2v_types::join_contained(&project_dir, o)
            .ok_or_else(|| format!("Output path '{}' escapes the project workspace", o))?,
        None => resolve_workspace_output(projects_dir, &pid, None, "images"),
    };
    Ok((pid, project_dir, project_file_path, output_path))
}

/// Resolves SVG source and PNG output paths inside one project workspace.
fn resolve_svg_workspace_paths(
    projects_dir: &Path,
    project_id: &str,
    svg_path: Option<&str>,
    output_path: Option<&str>,
) -> Result<(PathBuf, Option<PathBuf>, PathBuf), String> {
    let pid = crate::projects::sanitize_project_id(project_id)?;
    let project_dir = projects_dir.join(&pid);
    if !project_dir.is_dir() {
        return Err(format!("Project workspace '{}' does not exist", pid));
    }

    let source = match svg_path {
        Some(path) => Some(
            j2v_types::join_contained(&project_dir, path)
                .ok_or_else(|| format!("SVG path '{}' escapes the project workspace", path))?,
        ),
        None => None,
    };
    let output_rel = output_path.unwrap_or(".j2v/svg-preview.png");
    let output = j2v_types::join_contained(&project_dir, output_rel)
        .ok_or_else(|| format!("Output path '{}' escapes the project workspace", output_rel))?;
    Ok((project_dir, source, output))
}

/// Resolves a remote voice tool's `projectId` to the workspace `project.json`.
/// An explicit `projectPath` wins.
fn resolve_voice_project_path(
    projects_dir: &Path,
    project_id: &Option<String>,
    project_path: &Option<String>,
) -> Option<String> {
    if let Some(path) = project_path {
        return Some(path.clone());
    }
    project_id.as_ref().map(|pid| {
        projects_dir
            .join(pid)
            .join("project.json")
            .to_string_lossy()
            .to_string()
    })
}

/// Resolves the preview WAV directory: inside the project workspace when
/// `projectId` is given, otherwise relative to the server working directory.
fn resolve_voice_output_dir(
    projects_dir: &Path,
    project_id: &Option<String>,
    output_dir: &Option<String>,
) -> PathBuf {
    match project_id {
        Some(pid) => {
            resolve_workspace_output(projects_dir, pid, output_dir.clone(), "voice-previews")
        }
        None => output_dir
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(".j2v").join("voice-previews")),
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct StartRenderParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "ID of project workspace stored on server (e.g. 'my-video').")]
    pub project_id: Option<String>,
    #[schemars(description = "Inline J2V video project JSON object or string. Provide either this, projectId, or projectPath / project_path.")]
    pub project: Option<serde_json::Value>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Path to a project JSON file on disk. Provide either this, projectId, or project.")]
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
    #[schemars(description = "Hard timeout in seconds before watchdog terminates job (default: 1800 or J2V_RENDER_TIMEOUT).")]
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
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project ID to save asset in projects/<projectId>/assets/<filename>. If omitted, saves in server global assets/ directory.")]
    pub project_id: Option<String>,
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

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateProjectParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional custom unique slug for the project (e.g. 'quarterly-report-2026'). Defaults to auto-generated UUID slug.")]
    pub id: Option<String>,
    #[schemars(description = "Human-readable project title.")]
    pub title: Option<String>,
    #[schemars(description = "Template preset: 'standard-1080p', 'vertical-9-16', 'square', 'empty'. Defaults to 'standard-1080p'.")]
    pub preset: Option<String>,
    #[schemars(description = "Video width in pixels (e.g. 1920, 1080).")]
    pub width: Option<u32>,
    #[schemars(description = "Video height in pixels (e.g. 1080, 1920).")]
    pub height: Option<u32>,
    #[schemars(description = "Frames per second (default: 30.0).")]
    pub fps: Option<f32>,
    #[schemars(description = "Project duration (e.g. '15s', '60s'). Defaults to '10s'.")]
    pub duration: Option<String>,
    #[schemars(description = "Canvas background color or gradient (default: '#0b0f19').")]
    pub background: Option<String>,
    #[serde(alias = "project")]
    #[schemars(description = "Optional custom initial project.json value or template.")]
    pub initial_project: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectsParams {}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetProjectParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteProjectParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID to delete.")]
    pub project_id: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct WriteProjectFileParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
    #[serde(alias = "filePath", alias = "file_path")]
    #[schemars(description = "Relative path within the project workspace (e.g. 'project.json', 'templates/ui-card.json', 'scenes/s1.json', 'scripts/anim.rhai', 'assets/icon.svg').")]
    pub path: String,
    #[serde(alias = "content_text")]
    #[schemars(description = "UTF-8 text content for JSON, Rhai, SVG, CSS, or text files.")]
    pub content_text: Option<String>,
    #[serde(alias = "content_base64")]
    #[schemars(description = "Base64 encoded binary content for images, audio tracks, fonts, or video files.")]
    pub content_base64: Option<String>,
    #[schemars(description = "Whether to overwrite if file already exists (default: true).")]
    pub overwrite: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchWriteProjectFileItem {
    #[serde(alias = "filePath", alias = "file_path")]
    #[schemars(description = "Relative path within the project workspace (e.g. 'project.json', 'templates/ui-card.json', 'scenes/s1.json', 'scripts/anim.rhai', 'assets/icon.svg').")]
    pub path: String,
    #[serde(alias = "content_text")]
    #[schemars(description = "UTF-8 text content for JSON, Rhai, SVG, CSS, or text files.")]
    pub content_text: Option<String>,
    #[serde(alias = "content_base64")]
    #[schemars(description = "Base64 encoded binary content for images, audio tracks, fonts, or video files.")]
    pub content_base64: Option<String>,
    #[schemars(description = "Whether to overwrite if file already exists (default: true).")]
    pub overwrite: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchWriteProjectFilesParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
    #[schemars(description = "List of files to write into the project workspace.")]
    pub files: Vec<BatchWriteProjectFileItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ReadProjectFileParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
    #[serde(alias = "filePath", alias = "file_path")]
    #[schemars(description = "Relative path within the project workspace to read (e.g. 'project.json', 'templates/ui-card.json', 'scripts/anim.rhai').")]
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PatchProjectFileParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
    #[serde(alias = "filePath", alias = "file_path")]
    #[schemars(description = "Relative path within the project workspace (e.g. 'project.json', 'templates/ui-card.json', 'scripts/anim.rhai').")]
    pub path: String,
    #[schemars(description = "RFC 6902 JSON patch operations array for JSON files (e.g. [{ op: 'replace', path: '/meta/title', value: 'New Title' }]).")]
    pub patch: Option<serde_json::Value>,
    #[schemars(description = "Exact target string to replace (for Rhai scripts, SVGs, or any text files).")]
    pub target: Option<String>,
    #[schemars(description = "Replacement string for target.")]
    pub replacement: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeleteProjectFileParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
    #[serde(alias = "filePath", alias = "file_path")]
    #[schemars(description = "Relative path within the project workspace to delete.")]
    pub path: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectFilesParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Project ID (e.g. 'my-video').")]
    pub project_id: String,
    #[schemars(description = "Optional category filter: 'template', 'scene', 'script', 'asset', 'spec'.")]
    pub category: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerListLanguagesParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project workspace ID. Its project.json TTS config is applied.")]
    pub project_id: Option<String>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file on the server for TTS config.")]
    pub project_path: Option<String>,
    #[schemars(description = "Optional search query to match in language code, name, or native name.")]
    pub query: Option<String>,
    #[schemars(description = "Include disabled services (default: false).")]
    pub include_disabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerListVoicesParams {
    #[schemars(description = "Optional language filter (e.g. 'en', 'hi-IN').")]
    pub language: Option<String>,
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project workspace ID. Its project.json TTS config is applied.")]
    pub project_id: Option<String>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file on the server for TTS config.")]
    pub project_path: Option<String>,
    #[schemars(description = "Optional service id filter (e.g. 'sarvam', 'supertonic-local').")]
    pub service: Option<String>,
    #[schemars(description = "Optional filter by gender: 'male' or 'female'.")]
    pub gender: Option<String>,
    #[schemars(description = "Optional filter by model name (e.g. 'bulbul:v4-flash', 'supertonic-3').")]
    pub model: Option<String>,
    #[schemars(description = "Optional search keyword to match in voice ID, name, description, or use cases.")]
    pub query: Option<String>,
    #[schemars(description = "Include disabled services (default: false).")]
    pub include_disabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerListAudioTagsParams {
    #[schemars(description = "Optional service id filter (e.g. 'eleven', 'supertonic-local').")]
    pub service: Option<String>,
    #[schemars(description = "Optional model name or 'service:model' filter.")]
    pub model: Option<String>,
    #[schemars(description = "Optional tag category filter (e.g. 'sound', 'delivery', 'emotion', 'pacing').")]
    pub category: Option<String>,
    #[schemars(description = "Optional search keyword to match in tag name, description, aliases, or category.")]
    pub query: Option<String>,
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project workspace ID. Its project.json TTS config is applied.")]
    pub project_id: Option<String>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file on the server for TTS config.")]
    pub project_path: Option<String>,
    #[schemars(description = "Include disabled services (default: false).")]
    pub include_disabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerPreviewVoiceParams {
    #[schemars(description = "Sample text, max 200 chars. Uses the exact render TTS routing and warms the shared cache.")]
    pub text: String,
    #[schemars(description = "Language code (default: 'en').")]
    pub lang: Option<String>,
    #[schemars(description = "Strict 'service:model' (default: tts.defaultModel). Required unless configured.")]
    pub model: Option<String>,
    #[schemars(description = "Voice id (default: model/global default voice). Discover via list_voices.")]
    pub voice: Option<String>,
    #[schemars(description = "Speech pace multiplier (default: 1.0).")]
    pub pace: Option<f64>,
    #[schemars(description = "Speech pitch offset (default: 0.0; sarvam only).")]
    pub pitch: Option<f64>,
    #[serde(alias = "project_id")]
    #[schemars(description = "Optional project workspace ID. Its project.json TTS config is applied.")]
    pub project_id: Option<String>,
    #[serde(alias = "project_path")]
    #[schemars(description = "Optional path to a project JSON file on the server for TTS config.")]
    pub project_path: Option<String>,
    #[serde(alias = "output_dir")]
    #[schemars(description = "Destination directory. When projectId is given, a relative path resolves inside projects/<id>/ (default: .j2v/voice-previews).")]
    pub output_dir: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ServerRenderImagesParams {
    #[serde(alias = "project_id")]
    #[schemars(description = "ID of the project workspace stored on server (e.g. 'social-kit').")]
    pub project_id: String,
    #[serde(alias = "project_file")]
    #[schemars(description = "Workspace-relative path to the image project JSON file (default: 'project.json').")]
    pub project_file: Option<String>,
    #[schemars(description = "Workspace-relative output file (single selected image) or output directory (batch) inside the project workspace (default: .j2v/images).")]
    pub output: Option<String>,
    #[schemars(description = "Filter images by IDs, 0-based indices, or inclusive ranges like '0..2' (e.g. ['hero', '1..2']).")]
    pub only: Option<Vec<String>>,
    #[schemars(description = "Override output format: png, jpeg (jpg), or webp.")]
    pub format: Option<String>,
    #[schemars(description = "Override compression quality 1-100 for jpeg/webp.")]
    pub quality: Option<u8>,
    #[schemars(description = "Override HiDPI output scale 0.1-4.0.")]
    pub scale: Option<f32>,
    #[schemars(description = "Resize rendered output to this pixel width (preserves aspect ratio).")]
    pub width: Option<u32>,
    #[serde(alias = "inspect_overlay")]
    #[schemars(description = "Draw the layout inspect overlay and include inspect metadata (default: false).")]
    pub inspect_overlay: Option<bool>,
    #[serde(alias = "include_images")]
    #[schemars(description = "Include inline MCP image preview blocks alongside JSON metadata (default: true when <= 4 images are selected, else false).")]
    pub include_images: Option<bool>,
}

#[derive(Clone)]
pub struct J2vServerMcpServer {
    pub queue: JobQueue,
    pub enable_file_tools: bool,
}

impl J2vServerMcpServer {
    #[allow(dead_code)]
    pub fn new(queue: JobQueue) -> Self {
        Self {
            queue,
            enable_file_tools: false,
        }
    }

    pub fn new_with_options(queue: JobQueue, enable_file_tools: bool) -> Self {
        Self {
            queue,
            enable_file_tools,
        }
    }

    #[allow(dead_code)]
    pub fn with_file_tools(mut self, enable: bool) -> Self {
        self.enable_file_tools = enable;
        self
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
            project_id: params.project_id,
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
        description = "Upload an image, audio file, font, SVG, or video asset to the J2V server assets directory or a specific project workspace. Returns the stored relative path (assets/<filename>) and URL to reference in project JSON."
    )]
    pub async fn upload_asset(
        &self,
        Parameters(params): Parameters<UploadAssetParams>,
    ) -> CallToolResult {
        if let Some(ref pid) = params.project_id {
            let filename = params.filename.trim_start_matches("assets/").trim_start_matches('/').to_string();
            let rel_path = format!("assets/{}", filename);
            let write_req = crate::models::WriteProjectFileRequest {
                path: rel_path.clone(),
                content_text: params.content_text,
                content_base64: params.content_base64,
                overwrite: params.overwrite.unwrap_or(true),
            };
            match crate::projects::write_project_file(&self.queue.projects_dir, pid, write_req).await {
                Ok(file_info) => {
                    let res = crate::models::UploadAssetResponse {
                        success: true,
                        filename,
                        path: file_info.path.clone(),
                        url: format!("/api/projects/{}/files/{}", pid, file_info.path),
                        size_bytes: file_info.size_bytes,
                        mime_type: file_info.mime_type,
                        message: format!("Asset successfully saved to project '{}'", pid),
                    };
                    CallToolResult::success(vec![ContentBlock::text(
                        serde_json::to_string_pretty(&res).unwrap(),
                    )])
                }
                Err(e) => CallToolResult::error(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
                )]),
            }
        } else {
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

    // --- Server-Side Project Workspace Management Tools ---

    #[tool(
        name = "create_project",
        description = "Create a new project workspace directory on the server with standard scaffolding (templates/, scenes/, scripts/, assets/) and project.json."
    )]
    pub async fn create_project(
        &self,
        Parameters(params): Parameters<CreateProjectParams>,
    ) -> CallToolResult {
        let project_id = params
            .id
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("proj_{}", &uuid::Uuid::new_v4().to_string()[..8]));

        let initial_project = params.initial_project.or_else(|| {
            if params.width.is_some() || params.height.is_some() || params.duration.is_some() || params.background.is_some() {
                let w = params.width.unwrap_or(1920);
                let h = params.height.unwrap_or(1080);
                let f = params.fps.unwrap_or(30.0);
                let bg = params.background.unwrap_or_else(|| "#0b0f19".to_string());
                let dur = params.duration.unwrap_or_else(|| "10s".to_string());
                let title = params.title.as_deref().unwrap_or(&project_id);
                Some(serde_json::json!({
                    "version": "1.0",
                    "meta": {
                        "title": title,
                        "width": w,
                        "height": h,
                        "fps": f,
                        "background": bg
                    },
                    "scenes": [
                        {
                            "id": "scene-1",
                            "duration": dur,
                            "background": bg,
                            "nodes": []
                        }
                    ]
                }))
            } else {
                None
            }
        });

        let req = crate::models::CreateProjectRequest {
            project_id,
            title: params.title,
            preset: params.preset,
            initial_project,
        };
        match crate::projects::init_project(&self.queue.projects_dir, req).await {
            Ok(info) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&info).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "list_projects",
        description = "List all video project workspaces available on the server with metadata and file summary."
    )]
    pub async fn list_projects(
        &self,
        _params: Parameters<ListProjectsParams>,
    ) -> CallToolResult {
        let list = crate::projects::list_projects(&self.queue.projects_dir).await;
        CallToolResult::success(vec![ContentBlock::text(
            serde_json::to_string_pretty(&serde_json::json!({ "projects": list })).unwrap(),
        )])
    }

    #[tool(
        name = "get_project",
        description = "Get detailed manifest, metadata, and full file catalog of a project workspace."
    )]
    pub async fn get_project(
        &self,
        Parameters(params): Parameters<GetProjectParams>,
    ) -> CallToolResult {
        match crate::projects::get_project_manifest(&self.queue.projects_dir, &params.project_id).await {
            Ok(manifest) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&manifest).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "delete_project",
        description = "Permanently delete a project workspace and all its associated templates, scenes, scripts, and assets from the server."
    )]
    pub async fn delete_project(
        &self,
        Parameters(params): Parameters<DeleteProjectParams>,
    ) -> CallToolResult {
        match crate::projects::delete_project(&self.queue.projects_dir, &params.project_id).await {
            Ok(_) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({
                    "projectId": params.project_id,
                    "deleted": true,
                    "message": "Project deleted successfully"
                }))
                .unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "write_project_file",
        description = "Create or overwrite a file in the project workspace (project.json, templates/*.json, scenes/*.json, scripts/*.rhai, assets/*.svg, etc.) with automatic syntax validation."
    )]
    pub async fn write_project_file(
        &self,
        Parameters(params): Parameters<WriteProjectFileParams>,
    ) -> CallToolResult {
        let req = crate::models::WriteProjectFileRequest {
            path: params.path,
            content_text: params.content_text,
            content_base64: params.content_base64,
            overwrite: params.overwrite.unwrap_or(true),
        };
        match crate::projects::write_project_file(&self.queue.projects_dir, &params.project_id, req).await {
            Ok(file_info) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&file_info).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "batch_write_project_files",
        description = "Atomically write multiple files in a project workspace in a single round-trip (e.g. project.json and modular scenes/*.json) with automatic syntax validation."
    )]
    pub async fn batch_write_project_files(
        &self,
        Parameters(params): Parameters<BatchWriteProjectFilesParams>,
    ) -> CallToolResult {
        let files = params
            .files
            .into_iter()
            .map(|f| crate::models::WriteProjectFileItem {
                path: f.path,
                content_text: f.content_text,
                content_base64: f.content_base64,
                overwrite: f.overwrite.unwrap_or(true),
            })
            .collect();
        match crate::projects::batch_write_project_files(&self.queue.projects_dir, &params.project_id, files).await {
            Ok(res) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&res).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "read_project_file",
        description = "Read the contents of a file from a project workspace. Text files (JSON, Rhai, SVG) return UTF-8 text; binary files return base64."
    )]
    pub async fn read_project_file(
        &self,
        Parameters(params): Parameters<ReadProjectFileParams>,
    ) -> CallToolResult {
        match crate::projects::read_project_file(&self.queue.projects_dir, &params.project_id, &params.path).await {
            Ok(content) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&content).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "patch_project_file",
        description = "Patch an existing file in the project workspace. For JSON files, applies RFC 6902 JSON patch operations or text replacement; for Rhai/SVG/text files, applies exact target-replacement string substitution."
    )]
    pub async fn patch_project_file(
        &self,
        Parameters(params): Parameters<PatchProjectFileParams>,
    ) -> CallToolResult {
        let req = crate::models::PatchProjectFileRequest {
            path: params.path,
            patch: params.patch,
            target: params.target,
            replacement: params.replacement,
        };
        match crate::projects::patch_project_file(&self.queue.projects_dir, &params.project_id, req).await {
            Ok(file_info) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&file_info).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "delete_project_file",
        description = "Delete a specific file from a project workspace (e.g. an obsolete template, scene, or asset)."
    )]
    pub async fn delete_project_file(
        &self,
        Parameters(params): Parameters<DeleteProjectFileParams>,
    ) -> CallToolResult {
        match crate::projects::delete_project_file(&self.queue.projects_dir, &params.project_id, &params.path).await {
            Ok(deleted) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({
                    "projectId": params.project_id,
                    "path": params.path,
                    "deleted": deleted,
                }))
                .unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    #[tool(
        name = "list_project_files",
        description = "List all files in a project workspace, optionally filtered by category ('template', 'scene', 'script', 'asset', 'spec')."
    )]
    pub async fn list_project_files(
        &self,
        Parameters(params): Parameters<ListProjectFilesParams>,
    ) -> CallToolResult {
        match crate::projects::list_project_files(&self.queue.projects_dir, &params.project_id, params.category.as_deref()).await {
            Ok(files) => CallToolResult::success(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "files": files })).unwrap(),
            )]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
            )]),
        }
    }

    // --- Synchronous Fast Tools (Delegated to Core Handlers) ---

    #[tool(
        name = "validate_project",
        description = "Validate a J2V video or image project JSON. Returns validation success status and any errors with exact RFC 6902 JSON Pointers (/scenes/0/nodes/1/attrs/src)."
    )]
    pub async fn validate_project(
        &self,
        Parameters(mut params): Parameters<ValidateProjectParams>,
    ) -> CallToolResult {
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
            }
        }
        tokio::task::spawn_blocking(move || handle_validate_project(params))
            .await
            .unwrap_or_else(|e| {
                CallToolResult::error(vec![ContentBlock::text(
                    format!("validate_project task failed: {}", e),
                )])
            })
    }

    #[tool(
        name = "inspect_timeline",
        description = "Inspect the resolved project timeline, cumulative scene start/end boundaries, node schedules, and pre-flight timing anomaly warnings without running a full video render."
    )]
    pub async fn inspect_timeline(
        &self,
        Parameters(mut params): Parameters<InspectTimelineParams>,
    ) -> CallToolResult {
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
            }
        }
        handle_inspect_timeline(params)
    }

    #[tool(
        name = "inspect_narrator_tokens",
        description = "Inspect the aligned word tokens and timing bounds for narrators in a project or specific scene/node, useful for accurate @word:<token> timeline references."
    )]
    pub async fn inspect_narrator_tokens(
        &self,
        Parameters(mut params): Parameters<InspectNarratorTokensParams>,
    ) -> CallToolResult {
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
            }
        }
        handle_inspect_narrator_tokens(params)
    }

    #[tool(
        name = "inspect_layout",
        description = "Audit a scene layout for visual defects without rendering PNGs: sibling overlaps, wrapped pills/headlines, canvas occupancy/dead zones, and WCAG text contrast. Defaults to scene@75% when time is omitted."
    )]
    pub async fn inspect_layout(
        &self,
        Parameters(mut params): Parameters<InspectLayoutParams>,
    ) -> CallToolResult {
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
            }
        }
        handle_inspect_layout(params)
    }

    #[tool(
        name = "get_duration",
        description = "Calculate instant total project duration and individual scene intervals in seconds and frames without rendering pixels."
    )]
    pub async fn get_duration(
        &self,
        Parameters(mut params): Parameters<GetDurationParams>,
    ) -> CallToolResult {
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
            }
        }
        handle_get_duration(params)
    }

    #[tool(
        name = "list_languages",
        description = "List TTS languages across the configured service catalog, including the owning service:model for each language. Use before list_voices to pick a language code."
    )]
    pub async fn list_languages(
        &self,
        Parameters(params): Parameters<ServerListLanguagesParams>,
    ) -> CallToolResult {
        let project_path = resolve_voice_project_path(
            &self.queue.projects_dir,
            &params.project_id,
            &params.project_path,
        );
        handle_list_languages(ListLanguagesParams {
            project_path,
            query: params.query,
            include_disabled: params.include_disabled,
        })
    }

    #[tool(
        name = "list_voices",
        description = "List voices from the configured TTS service catalog with optional service/model/language/gender/query filters, plus per-model speech audio-tag support summaries. Discover voice IDs here, then audition with preview_voice; never hardcode them."
    )]
    pub async fn list_voices(
        &self,
        Parameters(params): Parameters<ServerListVoicesParams>,
    ) -> CallToolResult {
        let project_path = resolve_voice_project_path(
            &self.queue.projects_dir,
            &params.project_id,
            &params.project_path,
        );
        handle_list_voices(ListVoicesParams {
            language: params.language,
            service: params.service,
            project_path,
            gender: params.gender,
            model: params.model,
            query: params.query,
            include_disabled: params.include_disabled,
        })
    }

    #[tool(
        name = "list_audio_tags",
        description = "List configured TTS models and their supported inline [tag] speech audio tags (e.g. [laugh], [sigh], [whisper]). Models without audioTags report supportsAudioTags=false and strip [tag] markers before synthesis."
    )]
    pub async fn list_audio_tags(
        &self,
        Parameters(params): Parameters<ServerListAudioTagsParams>,
    ) -> CallToolResult {
        let project_path = resolve_voice_project_path(
            &self.queue.projects_dir,
            &params.project_id,
            &params.project_path,
        );
        handle_list_audio_tags(ListAudioTagsParams {
            service: params.service,
            model: params.model,
            category: params.category,
            query: params.query,
            project_path,
            include_disabled: params.include_disabled,
        })
    }

    #[tool(
        name = "preview_voice",
        description = "Synthesize a short voice sample (max 200 chars) through the exact render TTS routing and warm the shared cache. Returns the WAV path, duration, provider, and narratorAttrs to reuse verbatim. When projectId is given, a relative outputDir (default: .j2v/voice-previews) resolves inside the project workspace."
    )]
    pub async fn preview_voice(
        &self,
        Parameters(params): Parameters<ServerPreviewVoiceParams>,
    ) -> CallToolResult {
        let project_path = resolve_voice_project_path(
            &self.queue.projects_dir,
            &params.project_id,
            &params.project_path,
        );
        let out_dir = resolve_voice_output_dir(
            &self.queue.projects_dir,
            &params.project_id,
            &params.output_dir,
        );
        let result = handle_preview_voice(PreviewVoiceParams {
            text: params.text,
            lang: params.lang,
            model: params.model,
            voice: params.voice,
            pace: params.pace,
            pitch: params.pitch,
            project_path,
            output_dir: Some(out_dir.to_string_lossy().to_string()),
        });
        match params.project_id.as_ref() {
            Some(pid) => relativize_workspace_paths_keys(
                result,
                &self.queue.projects_dir.join(pid),
                &["path"],
            ),
            None => result,
        }
    }

    #[tool(
        name = "render_images",
        description = "Render a J2V image project (top-level 'images' array) from a server project workspace to PNG/JPEG/WebP files without FFmpeg. projectFile defaults to 'project.json'; output defaults to .j2v/images; both are workspace-relative and contained inside projects/<projectId>/. Returns workspace-relative outputPaths plus outputAbsolutePath and inline MCP image preview blocks by default for <= 4 images."
    )]
    pub async fn render_images(
        &self,
        Parameters(params): Parameters<ServerRenderImagesParams>,
    ) -> CallToolResult {
        let (pid, project_dir, project_file_path, output_path) = match resolve_image_workspace_paths(
            &self.queue.projects_dir,
            &params.project_id,
            params.project_file.as_deref(),
            params.output.as_deref(),
        ) {
            Ok(paths) => paths,
            Err(e) => {
                return CallToolResult::error(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&serde_json::json!({ "error": e }))
                        .unwrap_or_else(|_| e),
                )]);
            }
        };
        let _ = pid;
        let render_params = RenderImagesParams {
            project_path: Some(project_file_path.to_string_lossy().to_string()),
            project_json: None,
            output: Some(output_path.to_string_lossy().to_string()),
            only: params.only,
            format: params.format,
            quality: params.quality,
            scale: params.scale,
            width: params.width,
            inspect_overlay: params.inspect_overlay,
            include_images: params.include_images,
        };
        let result = tokio::task::spawn_blocking(move || handle_render_images(render_params))
            .await
            .unwrap_or_else(|e| {
                CallToolResult::error(vec![ContentBlock::text(format!(
                    "render_images task failed: {}",
                    e
                ))])
            });
        relativize_workspace_paths(result, &project_dir)
    }

    #[tool(
        name = "capture_frame",
        description = "Extract and render a single frame at a specific timeline timestamp to an image file (PNG, JPEG, WebP) or return metadata. When projectId is given, a relative outputPath (or the default) resolves inside the project workspace (e.g. '.j2v/frame.png') so read_project_file can fetch it; the response reports the workspace-relative outputPath plus outputAbsolutePath."
    )]
    pub async fn capture_frame(
        &self,
        Parameters(mut params): Parameters<CaptureFrameParams>,
    ) -> CallToolResult {
        let mut workspace_dir: Option<PathBuf> = None;
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
                let out = resolve_workspace_output(
                    &self.queue.projects_dir,
                    pid,
                    params.output_path.clone(),
                    ".j2v/frame.png",
                );
                workspace_dir = Some(self.queue.projects_dir.join(pid));
                params.output_path = Some(out.to_string_lossy().to_string());
            }
        }
        let result = handle_capture_frame(params);
        match workspace_dir {
            Some(dir) => relativize_workspace_paths(result, &dir),
            None => result,
        }
    }

    #[tool(
        name = "preview_svg",
        description = "Rasterize static or SMIL-animated SVG markup or a project SVG file directly to PNG without project JSON or FFmpeg. Optionally set time (seconds) to sample SMIL animations. When projectId is given, svgPath and outputPath must be workspace-relative and are contained inside that workspace; the response reports workspace-relative outputPath plus outputAbsolutePath and includes an MCP Image block by default."
    )]
    pub async fn preview_svg(
        &self,
        Parameters(mut params): Parameters<PreviewSvgParams>,
    ) -> CallToolResult {
        let mut workspace_dir: Option<PathBuf> = None;
        if let Some(ref project_id) = params.project_id {
            let (project_dir, source, output) = match resolve_svg_workspace_paths(
                &self.queue.projects_dir,
                project_id,
                params.svg_path.as_deref(),
                params.output_path.as_deref(),
            ) {
                Ok(paths) => paths,
                Err(e) => {
                    return CallToolResult::error(vec![ContentBlock::text(
                        serde_json::to_string_pretty(&serde_json::json!({ "error": e }))
                            .unwrap_or_else(|_| e.to_string()),
                    )]);
                }
            };
            params.svg_path = source.map(|path| path.to_string_lossy().to_string());
            params.output_path = Some(output.to_string_lossy().to_string());
            workspace_dir = Some(project_dir);
        }

        let result = tokio::task::spawn_blocking(move || handle_preview_svg(params))
            .await
            .unwrap_or_else(|e| {
                CallToolResult::error(vec![ContentBlock::text(format!(
                    "preview_svg task failed: {}",
                    e
                ))])
            });
        match workspace_dir {
            Some(dir) => relativize_workspace_paths(result, &dir),
            None => result,
        }
    }

    #[tool(
        name = "capture_strip",
        description = "Generate an evenly sampled contact sheet / filmstrip image across the project timeline or a specific scene. When projectId is given, a relative outputPath (or the default) resolves inside the project workspace (e.g. '.j2v/strip.png') so read_project_file can fetch it; the response reports the workspace-relative outputPath plus outputAbsolutePath."
    )]
    pub async fn capture_strip(
        &self,
        Parameters(mut params): Parameters<CaptureStripParams>,
    ) -> CallToolResult {
        let mut workspace_dir: Option<PathBuf> = None;
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
                let out = resolve_workspace_output(
                    &self.queue.projects_dir,
                    pid,
                    params.output_path.clone(),
                    ".j2v/strip.png",
                );
                workspace_dir = Some(self.queue.projects_dir.join(pid));
                params.output_path = Some(out.to_string_lossy().to_string());
            }
        }
        let result = tokio::task::spawn_blocking(move || handle_capture_strip(params))
            .await
            .unwrap_or_else(|e| {
                CallToolResult::error(vec![ContentBlock::text(
                    format!("capture_strip task failed: {}", e),
                )])
            });
        match workspace_dir {
            Some(dir) => relativize_workspace_paths(result, &dir),
            None => result,
        }
    }

    #[tool(
        name = "patch_project",
        description = "Apply RFC 6902 JSON Patch operations to a project. Supports dry-run validation, atomic application, and returns detailed diagnostic results. When projectId is given, a relative outputPath resolves inside the project workspace."
    )]
    pub async fn patch_project(
        &self,
        Parameters(mut params): Parameters<PatchProjectParams>,
    ) -> CallToolResult {
        let mut workspace_dir: Option<PathBuf> = None;
        if params.project.is_none() && params.project_path.is_none() {
            if let Some(ref pid) = params.project_id {
                let p_file = self.queue.projects_dir.join(pid).join("project.json");
                params.project_path = Some(p_file.to_string_lossy().to_string());
                if let Some(ref out) = params.output_path.clone() {
                    let p = PathBuf::from(out);
                    if !p.is_absolute() {
                        let anchored = self.queue.projects_dir.join(pid).join(p);
                        workspace_dir = Some(self.queue.projects_dir.join(pid));
                        params.output_path = Some(anchored.to_string_lossy().to_string());
                    }
                }
            }
        }
        let result = handle_patch_project(params);
        match workspace_dir {
            Some(dir) => relativize_workspace_paths(result, &dir),
            None => result,
        }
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
        description = "List all 55 supported J2V node tags grouped into categories."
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

    #[tool(
        name = "get_project_schema",
        description = "Get the complete J2V project specification, supported node types with attributes, animation presets, transition presets, easings, and timeline syntax. Allows agents to discover everything in a single call. Optional 'section' filter: 'all' (default), 'project', 'image', 'nodes', 'animations', 'timeline', 'styles'."
    )]
    pub async fn get_project_schema(
        &self,
        Parameters(params): Parameters<GetProjectSchemaParams>,
    ) -> CallToolResult {
        handle_get_project_schema(params)
    }

    #[tool(
        name = "list_icon_sets",
        description = "List vendored icon packs (lucide, tabler, simple, material) with counts, variants, and licenses."
    )]
    pub async fn list_icon_sets(&self) -> CallToolResult {
        handle_list_icon_sets()
    }

    #[tool(
        name = "search_icons",
        description = "Search vendored icons by keyword. Returns set/name/variant plus a paste-ready icon node snippet."
    )]
    pub async fn search_icons(
        &self,
        Parameters(params): Parameters<SearchIconsParams>,
    ) -> CallToolResult {
        handle_search_icons(params)
    }

    #[tool(
        name = "get_icon",
        description = "Get one vendored icon as SVG and/or a paste-ready icon node."
    )]
    pub async fn get_icon(
        &self,
        Parameters(params): Parameters<GetIconParams>,
    ) -> CallToolResult {
        handle_get_icon(params)
    }

    #[tool(
        name = "preview_icons",
        description = "Render a labeled PNG contact sheet for a query or explicit set:name list."
    )]
    pub async fn preview_icons(
        &self,
        Parameters(params): Parameters<PreviewIconsParams>,
    ) -> CallToolResult {
        // Route output into the project workspace when a projectId is supplied.
        handle_preview_icons(params)
    }

    #[tool(
        name = "run_rhai",
        description = "Execute a sandboxed Rhai automation script strictly jailed inside a project workspace ('projects/<projectId>/'). Supports workspace-jailed fs_* I/O, JSON, regex, XML escape, gcd, J2V stdlib math/easing, and j2v_word_tokens/j2v_word_anchors."
    )]
    pub async fn run_rhai(
        &self,
        Parameters(params): Parameters<RunRhaiParams>,
    ) -> CallToolResult {
        let Some(ref raw_pid) = params.project_id else {
            return CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({
                    "error": "run_rhai on j2v-server requires 'projectId' so script I/O remains isolated to its project workspace"
                }))
                .unwrap(),
            )]);
        };
        let pid = match crate::projects::sanitize_project_id(raw_pid) {
            Ok(id) => id,
            Err(e) => {
                return CallToolResult::error(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&serde_json::json!({ "error": e })).unwrap(),
                )]);
            }
        };
        let proj_dir = self.queue.projects_dir.join(&pid);
        if !proj_dir.is_dir() {
            return CallToolResult::error(vec![ContentBlock::text(
                serde_json::to_string_pretty(&serde_json::json!({
                    "error": format!("Project workspace '{}' does not exist", pid)
                }))
                .unwrap(),
            )]);
        }
        tokio::task::spawn_blocking(move || handle_run_rhai_in_workspace(&proj_dir, params))
            .await
            .unwrap_or_else(|e| {
                CallToolResult::error(vec![ContentBlock::text(
                    serde_json::to_string_pretty(&serde_json::json!({
                        "error": format!("run_rhai task failed: {}", e)
                    }))
                    .unwrap(),
                )])
            })
    }
}

#[tool_handler(
    name = "j2v-server",
    version = "0.1.0",
    instructions = "J2V HTTP Video Rendering Service, Asynchronous Queue & MCP Server"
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
        let mut tools = Self::tool_router().list_all();
        if !self.enable_file_tools {
            tools.retain(|t| !j2v_cli::mcp::is_file_editing_tool(&t.name));
        }
        let tools = j2v_cli::mcp::schema::sanitize_tools(tools);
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
        if !self.enable_file_tools && j2v_cli::mcp::is_file_editing_tool(name) {
            return None;
        }
        let mut tool = Self::tool_router().get(name).cloned()?;
        j2v_cli::mcp::schema::sanitize_tool(&mut tool);
        Some(tool)
    }

    async fn call_tool(
        &self,
        request: rmcp::model::CallToolRequestParams,
        context: rmcp::service::RequestContext<rmcp::RoleServer>,
    ) -> Result<rmcp::model::CallToolResponse, rmcp::ErrorData> {
        if !self.enable_file_tools && j2v_cli::mcp::is_file_editing_tool(&request.name) {
            return Err(rmcp::ErrorData::new(
                rmcp::model::ErrorCode::METHOD_NOT_FOUND,
                format!(
                    "Tool '{}' is disabled. Start j2v-server with '--enable-file-tools' or set J2V_ENABLE_FILE_TOOLS=true to enable file editing tools.",
                    request.name
                ),
                None,
            ));
        }
        let tcc = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        Self::tool_router().call(tcc).await
    }

    fn get_info(&self) -> rmcp::model::ServerConfig {
        rmcp::model::ServerConfig::new(
            rmcp::model::ServerCapabilities::builder()
                .enable_tools()
                .build(),
        )
        .with_server_info(
            rmcp::model::Implementation::new("j2v-server", env!("CARGO_PKG_VERSION"))
                .with_title("J2V Server")
                .with_description("J2V HTTP Video Rendering Service")
                .with_website_url("https://thintake.in/j2v")
                .with_icons(j2v_cli::mcp::mcp_server_icons()),
        )
        .with_instructions(
            "J2V HTTP Video Rendering Service, Asynchronous Queue & MCP Server".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg_test_root() -> PathBuf {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join(".j2v");
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn test_server_mcp_schema_portability() {
        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let auth = crate::auth::AuthConfig::new(None);
        let queue = JobQueue::new(
            ".j2v/test_artifacts",
            ".j2v/test_assets",
            ".j2v/test_projects",
            1,
            auth,
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue).with_file_tools(true);

        let tool_names = [
            "start_render",
            "get_render_status",
            "cancel_render",
            "upload_asset",
            "list_assets",
            "create_project",
            "list_projects",
            "get_project",
            "delete_project",
            "write_project_file",
            "batch_write_project_files",
            "read_project_file",
            "patch_project_file",
            "delete_project_file",
            "list_project_files",
            "submit_render_job",
            "check_render_job",
            "validate_project",
            "inspect_timeline",
            "inspect_narrator_tokens",
            "get_duration",
            "list_languages",
            "list_voices",
            "list_audio_tags",
            "preview_voice",
            "capture_frame",
            "render_images",
            "preview_svg",
            "capture_strip",
            "patch_project",
            "list_docs",
            "get_doc",
            "search_docs",
            "list_nodes",
            "list_styles",
            "check_connected_services",
            "get_project_schema",
            "run_rhai",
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

    #[test]
    fn test_voice_project_and_output_resolution() {
        let projects = Path::new("projects");

        let resolved =
            resolve_voice_project_path(projects, &Some("demo".to_string()), &None)
                .expect("project id resolves");
        assert_eq!(
            PathBuf::from(resolved),
            projects.join("demo").join("project.json")
        );

        let explicit = resolve_voice_project_path(
            projects,
            &Some("demo".to_string()),
            &Some("custom/project.json".to_string()),
        );
        assert_eq!(explicit.as_deref(), Some("custom/project.json"));

        let default_out =
            resolve_voice_output_dir(projects, &Some("demo".to_string()), &None);
        assert_eq!(
            default_out,
            projects.join("demo").join(".j2v").join("voice-previews")
        );

        let custom_out =
            resolve_voice_output_dir(projects, &None, &Some("tmp/voices".to_string()));
        assert_eq!(custom_out, PathBuf::from("tmp/voices"));
    }

    #[tokio::test]
    async fn test_server_list_voices_uses_project_routing() {
        let root = std::env::temp_dir().join(format!(
            "j2v-voice-test-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let projects = root.join("projects");
        let project_dir = projects.join("demo");
        std::fs::create_dir_all(&project_dir).unwrap();
        std::fs::write(
            project_dir.join("project.json"),
            r#"{
                "version": "1.0",
                "meta": {"title": "t", "width": 100, "height": 100, "fps": 30},
                "tts": {"defaultModel": "supertonic-local:supertonic-3"},
                "scenes": [{"id": "s", "duration": "1s", "nodes": []}]
            }"#,
        )
        .unwrap();

        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let queue = JobQueue::new(
            root.join("artifacts"),
            root.join("assets"),
            &projects,
            1,
            crate::auth::AuthConfig::new(None),
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue);

        let result = server
            .list_voices(Parameters(ServerListVoicesParams {
                language: Some("en".to_string()),
                project_id: Some("demo".to_string()),
                project_path: None,
                service: None,
                gender: None,
                model: None,
                query: None,
                include_disabled: None,
            }))
            .await;

        let val = serde_json::to_value(&result).unwrap();
        let text = val["content"][0]["text"].as_str().expect("text payload");
        let payload: serde_json::Value = serde_json::from_str(text).unwrap();
        assert!(payload["voices"].as_array().map(|a| a.iter().any(|v| v["service"] == "supertonic-local")).unwrap_or(false));
        assert!(payload["voiceCount"].as_u64().unwrap_or(0) > 0);
        assert!(payload["voices"].as_array().is_some());

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn test_file_path_parameter_aliasing() {
        // Test ReadProjectFileParams with path, filePath, file_path
        let json1 = serde_json::json!({ "projectId": "demo", "path": "project.json" });
        let p1: ReadProjectFileParams = serde_json::from_value(json1).unwrap();
        assert_eq!(p1.path, "project.json");

        let json2 = serde_json::json!({ "projectId": "demo", "filePath": "scenes/s1.json" });
        let p2: ReadProjectFileParams = serde_json::from_value(json2).unwrap();
        assert_eq!(p2.path, "scenes/s1.json");

        let json3 = serde_json::json!({ "project_id": "demo", "file_path": "scripts/anim.rhai" });
        let p3: ReadProjectFileParams = serde_json::from_value(json3).unwrap();
        assert_eq!(p3.path, "scripts/anim.rhai");

        // Test WriteProjectFileParams
        let json_write = serde_json::json!({
            "projectId": "demo",
            "filePath": "scenes/s2.json",
            "contentText": "{}"
        });
        let pw: WriteProjectFileParams = serde_json::from_value(json_write).unwrap();
        assert_eq!(pw.path, "scenes/s2.json");

        // Test PatchProjectFileParams
        let json_patch = serde_json::json!({
            "projectId": "demo",
            "file_path": "project.json",
            "target": "old",
            "replacement": "new"
        });
        let pp: PatchProjectFileParams = serde_json::from_value(json_patch).unwrap();
        assert_eq!(pp.path, "project.json");

        // Test DeleteProjectFileParams
        let json_del = serde_json::json!({
            "projectId": "demo",
            "filePath": "templates/card.json"
        });
        let pd: DeleteProjectFileParams = serde_json::from_value(json_del).unwrap();
        assert_eq!(pd.path, "templates/card.json");
    }

    #[tokio::test]
    async fn test_server_file_tools_disabled_by_default() {
        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let auth = crate::auth::AuthConfig::new(None);
        let queue = JobQueue::new(
            ".j2v/test_artifacts",
            ".j2v/test_assets",
            ".j2v/test_projects",
            1,
            auth,
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue);
        assert!(!server.enable_file_tools);

        // Individual getters should return None for gated file tools
        assert!(server.get_tool("patch_project").is_none());
        assert!(server.get_tool("write_project_file").is_none());
        assert!(server.get_tool("batch_write_project_files").is_none());
        assert!(server.get_tool("read_project_file").is_none());
        assert!(server.get_tool("patch_project_file").is_none());
        assert!(server.get_tool("delete_project_file").is_none());

        // Non-file tools should still be available
        assert!(server.get_tool("validate_project").is_some());
        assert!(server.get_tool("inspect_timeline").is_some());
        assert!(server.get_tool("create_project").is_some());
        assert!(server.get_tool("list_projects").is_some());
        assert!(server.get_tool("list_project_files").is_some());
        assert!(server.get_tool("start_render").is_some());
        assert!(server.get_tool("preview_svg").is_some());
    }

    #[tokio::test]
    async fn test_server_file_tools_enabled() {
        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let auth = crate::auth::AuthConfig::new(None);
        let queue = JobQueue::new(
            ".j2v/test_artifacts",
            ".j2v/test_assets",
            ".j2v/test_projects",
            1,
            auth,
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new_with_options(queue, true);
        assert!(server.enable_file_tools);

        assert!(server.get_tool("patch_project").is_some());
        assert!(server.get_tool("write_project_file").is_some());
        assert!(server.get_tool("batch_write_project_files").is_some());
        assert!(server.get_tool("read_project_file").is_some());
        assert!(server.get_tool("patch_project_file").is_some());
        assert!(server.get_tool("delete_project_file").is_some());
    }

    #[test]
    fn test_image_workspace_paths_are_contained() {
        let root = tempfile::Builder::new()
            .prefix("j2v-image-paths-")
            .tempdir_in(svg_test_root())
            .unwrap();
        let projects = root.path().join("projects");
        let project = projects.join("demo");
        std::fs::create_dir_all(project.join("images")).unwrap();
        std::fs::write(project.join("project.json"), "{}").unwrap();
        std::fs::write(project.join("images/pack.json"), "{}").unwrap();

        let (pid, dir, file, out) =
            resolve_image_workspace_paths(&projects, "demo", None, None).unwrap();
        assert_eq!(pid, "demo");
        assert_eq!(dir, project);
        assert_eq!(file, project.join("project.json"));
        assert_eq!(out, project.join(".j2v").join("images"));

        let (_, _, custom_file, custom_out) = resolve_image_workspace_paths(
            &projects,
            "demo",
            Some("images/pack.json"),
            Some("out/hero.png"),
        )
        .unwrap();
        assert_eq!(custom_file, project.join("images/pack.json"));
        assert_eq!(custom_out, project.join("out/hero.png"));

        assert!(resolve_image_workspace_paths(
            &projects,
            "demo",
            Some("../other/secret.json"),
            None
        )
        .is_err());
        assert!(resolve_image_workspace_paths(
            &projects,
            "demo",
            None,
            Some("../escape.png")
        )
        .is_err());
        assert!(resolve_image_workspace_paths(
            &projects,
            "demo",
            None,
            Some("C:\\evil.png")
        )
        .is_err());
        assert!(resolve_image_workspace_paths(&projects, "missing", None, None).is_err());
        assert!(resolve_image_workspace_paths(&projects, "../demo", None, None).is_err());
    }

    #[tokio::test]
    async fn test_server_render_images_relativizes_outputs_and_contains_paths() {
        let root = tempfile::Builder::new()
            .prefix("j2v-images-server-")
            .tempdir_in(svg_test_root())
            .unwrap();
        let projects = root.path().join("projects");
        let project = projects.join("demo");
        std::fs::create_dir_all(&project).unwrap();
        let project_json = serde_json::json!({
            "version": "1.0",
            "meta": { "title": "demo", "width": 96, "height": 64, "background": "#0f172a" },
            "images": [{ "id": "hero", "nodes": [] }]
        });
        std::fs::write(
            project.join("project.json"),
            serde_json::to_string(&project_json).unwrap(),
        )
        .unwrap();

        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let queue = JobQueue::new(
            root.path().join("artifacts"),
            root.path().join("assets"),
            &projects,
            1,
            crate::auth::AuthConfig::new(None),
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue);

        let result = server
            .render_images(Parameters(ServerRenderImagesParams {
                project_id: "demo".to_string(),
                project_file: None,
                output: None,
                only: None,
                format: None,
                quality: None,
                scale: None,
                width: None,
                inspect_overlay: None,
                include_images: Some(false),
            }))
            .await;
        assert_eq!(result.is_error, Some(false), "{:?}", result.content);
        let text = match &result.content[0] {
            ContentBlock::Text(text) => &text.text,
            _ => panic!("expected metadata text"),
        };
        let payload: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(payload["success"], true);
        assert_eq!(payload["count"], 1);
        assert_eq!(payload["images"][0]["outputPath"], ".j2v/images/hero.png");
        let abs = payload["images"][0]["outputAbsolutePath"]
            .as_str()
            .expect("outputAbsolutePath must be preserved");
        assert!(std::path::Path::new(abs).is_file());
        assert!(abs.replace('\\', "/").ends_with("/demo/.j2v/images/hero.png"));
        assert!(payload["images"][0]["outputPathAbsolutePath"].is_string());

        // project_file containment
        let bad_file = server
            .render_images(Parameters(ServerRenderImagesParams {
                project_id: "demo".to_string(),
                project_file: Some("../escape.json".to_string()),
                output: None,
                only: None,
                format: None,
                quality: None,
                scale: None,
                width: None,
                inspect_overlay: None,
                include_images: Some(false),
            }))
            .await;
        assert_eq!(bad_file.is_error, Some(true));

        // output containment
        let bad_out = server
            .render_images(Parameters(ServerRenderImagesParams {
                project_id: "demo".to_string(),
                project_file: None,
                output: Some("../escape.png".to_string()),
                only: None,
                format: None,
                quality: None,
                scale: None,
                width: None,
                inspect_overlay: None,
                include_images: Some(false),
            }))
            .await;
        assert_eq!(bad_out.is_error, Some(true));
        assert!(!projects.join("escape.png").exists());

        // project id traversal
        let bad_pid = server
            .render_images(Parameters(ServerRenderImagesParams {
                project_id: "../demo".to_string(),
                project_file: None,
                output: None,
                only: None,
                format: None,
                quality: None,
                scale: None,
                width: None,
                inspect_overlay: None,
                include_images: Some(false),
            }))
            .await;
        assert_eq!(bad_pid.is_error, Some(true));
    }

    #[test]
    fn test_svg_workspace_paths_are_contained() {
        let root = tempfile::Builder::new()
            .prefix("j2v-svg-paths-")
            .tempdir_in(svg_test_root())
            .unwrap();
        let projects = root.path().join("projects");
        let project = projects.join("demo");
        std::fs::create_dir_all(&project).unwrap();

        let (workspace, source, output) = resolve_svg_workspace_paths(
            &projects,
            "demo",
            Some("assets/diagram.svg"),
            Some(".j2v/diagram.png"),
        )
        .unwrap();
        assert_eq!(workspace, project);
        assert_eq!(source, Some(project.join("assets/diagram.svg")));
        assert_eq!(output, project.join(".j2v/diagram.png"));

        assert!(resolve_svg_workspace_paths(
            &projects,
            "demo",
            Some("../other/secret.svg"),
            None
        )
        .is_err());
        assert!(resolve_svg_workspace_paths(
            &projects,
            "demo",
            None,
            Some("../escape.png")
        )
        .is_err());
        assert!(resolve_svg_workspace_paths(&projects, "missing", None, None).is_err());
        assert!(resolve_svg_workspace_paths(
            &projects,
            "demo",
            Some(&project.join("diagram.svg").to_string_lossy()),
            None
        )
        .is_err());
    }

    #[tokio::test]
    async fn test_server_preview_svg_uses_project_workspace() {
        let root = tempfile::Builder::new()
            .prefix("j2v-svg-server-")
            .tempdir_in(svg_test_root())
            .unwrap();
        let projects = root.path().join("projects");
        let project = projects.join("demo");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            project.join("diagram.svg"),
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20"><rect width="40" height="20" fill="#38bdf8"/></svg>"##,
        )
        .unwrap();

        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let queue = JobQueue::new(
            root.path().join("artifacts"),
            root.path().join("assets"),
            &projects,
            1,
            crate::auth::AuthConfig::new(None),
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue);
        let result = server
            .preview_svg(Parameters(PreviewSvgParams {
                project_id: Some("demo".to_string()),
                svg: None,
                svg_path: Some("diagram.svg".to_string()),
                output_path: Some(".j2v/diagram.png".to_string()),
                width: Some(80),
                height: None,
                background: None,
                time: None,
                return_image: Some(true),
            }))
            .await;

        assert_eq!(result.is_error, Some(false));
        assert_eq!(result.content.len(), 2);
        let text = match &result.content[0] {
            ContentBlock::Text(text) => &text.text,
            _ => panic!("expected metadata text"),
        };
        let payload: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(payload["outputPath"], ".j2v/diagram.png");
        assert!(payload["outputAbsolutePath"].is_string());
        assert!(payload["outputPathAbsolutePath"].is_string());
        assert!(project.join(".j2v/diagram.png").is_file());
        match &result.content[1] {
            ContentBlock::Image(image) => assert_eq!(image.mime_type, "image/png"),
            _ => panic!("expected PNG image content"),
        }
    }

    #[tokio::test]
    async fn test_server_run_rhai_tenant_isolation() {
        use rmcp::ServerHandler;
        let tmp = tempfile::tempdir().unwrap();
        let projects_dir = tmp.path().join("projects");
        let p_a = projects_dir.join("proj-a");
        let p_b = projects_dir.join("proj-b");
        std::fs::create_dir_all(&p_a).unwrap();
        std::fs::create_dir_all(&p_b).unwrap();
        std::fs::write(p_b.join("secret.txt"), "tenant-b-secret").unwrap();

        let (notify_tx, _) = tokio::sync::mpsc::channel(1);
        let auth = crate::auth::AuthConfig::new(None);
        let queue = JobQueue::new(
            tmp.path().join("artifacts").to_string_lossy().as_ref(),
            tmp.path().join("assets").to_string_lossy().as_ref(),
            projects_dir.to_string_lossy().as_ref(),
            1,
            auth,
            notify_tx,
            std::path::PathBuf::from("j2v"),
        );
        let server = J2vServerMcpServer::new(queue);
        // run_rhai is workspace-jailed and available by default without file tools.
        assert!(server.get_tool("run_rhai").is_some());

        // Missing projectId must be rejected on server.
        let missing_res = server
            .run_rhai(Parameters(RunRhaiParams {
                project_id: None,
                workspace: None,
                script: r#"1 + 1"#.to_string(),
                args: None,
                timeout_ms: None,
            }))
            .await;
        assert_eq!(missing_res.is_error, Some(true));

        // Cross-tenant traversal via projectId or script path must fail.
        let bad_pid = server
            .run_rhai(Parameters(RunRhaiParams {
                project_id: Some("../proj-b".to_string()),
                workspace: None,
                script: r#"fs_read("secret.txt")"#.to_string(),
                args: None,
                timeout_ms: None,
            }))
            .await;
        assert_eq!(bad_pid.is_error, Some(true));

        let cross_read = server
            .run_rhai(Parameters(RunRhaiParams {
                project_id: Some("proj-a".to_string()),
                workspace: None,
                script: r#"fs_read("../proj-b/secret.txt")"#.to_string(),
                args: None,
                timeout_ms: None,
            }))
            .await;
        assert_eq!(cross_read.is_error, Some(true));

        // Valid write inside proj-a succeeds and remains isolated to proj-a.
        let ok_res = server
            .run_rhai(Parameters(RunRhaiParams {
                project_id: Some("proj-a".to_string()),
                workspace: None,
                script: r#"fs_write("out.json", to_json(#{ ok: true })); fs_exists("out.json")"#.to_string(),
                args: None,
                timeout_ms: None,
            }))
            .await;
        assert_eq!(ok_res.is_error, Some(false));
        assert!(p_a.join("out.json").exists());
    }
}

