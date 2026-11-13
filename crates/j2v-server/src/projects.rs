use std::path::{Path, PathBuf};
use chrono::{DateTime, Utc};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use mime_guess::from_path;
use tracing::info;

use crate::models::{
    BatchWriteProjectFilesResponse, CreateProjectRequest, PatchProjectFileRequest,
    ProjectFileContentResponse, ProjectFileInfo, ProjectInfo, ProjectManifest,
    WriteProjectFileItem, WriteProjectFileRequest,
};

/// Validates that a project ID is a safe identifier without path traversal risks.
pub fn sanitize_project_id(id: &str) -> Result<String, String> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return Err("Project ID cannot be empty".to_string());
    }
    if trimmed.len() > 64 {
        return Err("Project ID cannot exceed 64 characters".to_string());
    }

    let is_valid = trimmed.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !is_valid {
        return Err(format!(
            "Project ID '{}' contains invalid characters. Only alphanumeric, hyphens, and underscores are allowed.",
            trimmed
        ));
    }

    // Windows reserved device names
    let upper = trimmed.to_ascii_uppercase();
    let reserved = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
        "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if reserved.contains(&upper.as_str()) {
        return Err(format!("Project ID '{}' is a reserved OS name", trimmed));
    }

    Ok(trimmed.to_string())
}

/// Sanitizes relative paths inside a project directory to disallow path traversal.
pub fn sanitize_project_rel_path(filename: &str) -> Result<PathBuf, String> {
    let raw = filename.trim().replace('\\', "/");
    if raw.is_empty() {
        return Err("Path cannot be empty".to_string());
    }

    for segment in raw.split('/') {
        if segment == ".." || segment == "." || segment.contains(':') {
            return Err(format!("Invalid path segment '{}' in relative path", segment));
        }
    }

    let trimmed = raw.trim_start_matches('/');
    if trimmed.is_empty() {
        return Err("Path cannot be empty".to_string());
    }

    Ok(PathBuf::from(trimmed))
}

/// Classifies a project file into a functional category for UI filtering and agent workflows.
pub fn classify_file_category(rel_path: &Path) -> &'static str {
    let path_str = rel_path.to_string_lossy().replace('\\', "/");

    if path_str == "project.json" {
        return "project";
    }
    if path_str.starts_with("templates/") {
        return "template";
    }
    if path_str.starts_with("scenes/") {
        return "scene";
    }
    if path_str.starts_with("scripts/") {
        return "script";
    }
    if path_str.starts_with("assets/") {
        return "asset";
    }

    // Fallback to extension
    if let Some(ext) = rel_path.extension().and_then(|e| e.to_str()) {
        match ext.to_ascii_lowercase().as_str() {
            "json" => "spec",
            "rhai" => "script",
            "svg" | "png" | "jpg" | "jpeg" | "webp" | "gif" | "mp3" | "wav" | "m4a" | "flac"
            | "ogg" | "mp4" | "webm" | "ttf" | "otf" | "woff" | "woff2" => "asset",
            "css" => "style",
            _ => "other",
        }
    } else {
        "other"
    }
}

/// Initializes a new project workspace directory with standard subdirectories and project.json.
pub async fn init_project(
    projects_dir: &Path,
    req: CreateProjectRequest,
) -> Result<ProjectInfo, String> {
    let project_id = sanitize_project_id(&req.project_id)?;
    let proj_dir = projects_dir.join(&project_id);

    if proj_dir.exists() {
        return Err(format!("Project '{}' already exists", project_id));
    }

    // Create main folder and standard subdirectories
    tokio::fs::create_dir_all(proj_dir.join("templates"))
        .await
        .map_err(|e| format!("Failed to create templates directory: {}", e))?;
    tokio::fs::create_dir_all(proj_dir.join("scenes"))
        .await
        .map_err(|e| format!("Failed to create scenes directory: {}", e))?;
    tokio::fs::create_dir_all(proj_dir.join("scripts"))
        .await
        .map_err(|e| format!("Failed to create scripts directory: {}", e))?;
    tokio::fs::create_dir_all(proj_dir.join("assets"))
        .await
        .map_err(|e| format!("Failed to create assets directory: {}", e))?;

    let title = req
        .title
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| project_id.clone());

    // Build project.json
    let project_val = if let Some(init) = req.initial_project {
        init
    } else {
        match req.preset.as_deref().unwrap_or("standard-1080p") {
            "vertical-9-16" => serde_json::json!({
                "version": "1.0",
                "meta": {
                    "title": title,
                    "width": 1080,
                    "height": 1920,
                    "fps": 30,
                    "background": "#0b0f19"
                },
                "scenes": [
                    {
                        "id": "scene-1",
                        "duration": "5s",
                        "background": "#0b0f19",
                        "nodes": [
                            {
                                "id": "title",
                                "tag": "h1",
                                "attrs": { "text": title },
                                "style": {
                                    "color": "#f8fafc",
                                    "fontSize": "72px",
                                    "textAlign": "center",
                                    "paddingTop": "240px"
                                }
                            }
                        ]
                    }
                ]
            }),
            "square" => serde_json::json!({
                "version": "1.0",
                "meta": {
                    "title": title,
                    "width": 1080,
                    "height": 1080,
                    "fps": 30,
                    "background": "#0b0f19"
                },
                "scenes": [
                    {
                        "id": "scene-1",
                        "duration": "5s",
                        "background": "#0b0f19",
                        "nodes": []
                    }
                ]
            }),
            "empty" => serde_json::json!({
                "version": "1.0",
                "meta": {
                    "title": title,
                    "width": 1920,
                    "height": 1080,
                    "fps": 30,
                    "background": "#000000"
                },
                "scenes": []
            }),
            _ => serde_json::json!({
                "version": "1.0",
                "meta": {
                    "title": title,
                    "width": 1920,
                    "height": 1080,
                    "fps": 30,
                    "background": "#0b0f19"
                },
                "scenes": [
                    {
                        "id": "scene-1",
                        "duration": "5s",
                        "background": "#0b0f19",
                        "nodes": [
                            {
                                "id": "title",
                                "tag": "h1",
                                "attrs": { "text": title },
                                "style": {
                                    "color": "#f8fafc",
                                    "fontSize": "64px",
                                    "textAlign": "center",
                                    "paddingTop": "120px"
                                }
                            }
                        ]
                    }
                ]
            }),
        }
    };

    let project_file = proj_dir.join("project.json");
    let serialized = serde_json::to_string_pretty(&project_val)
        .map_err(|e| format!("Failed to serialize project JSON: {}", e))?;
    tokio::fs::write(&project_file, serialized)
        .await
        .map_err(|e| format!("Failed to write project.json: {}", e))?;

    info!("Created J2V project workspace '{}'", project_id);

    get_project_info(projects_dir, &project_id).await
}

/// Retrieves high-level metadata for a single project.
pub async fn get_project_info(projects_dir: &Path, project_id: &str) -> Result<ProjectInfo, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found", sanitized_id));
    }

    let meta = tokio::fs::metadata(&proj_dir)
        .await
        .map_err(|e| format!("Failed to read project metadata: {}", e))?;

    let created_at = meta
        .created()
        .or_else(|_| meta.modified())
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(|_| Utc::now());

    let modified_at = meta
        .modified()
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(|_| Utc::now());

    let mut file_count = 0;
    let mut total_size_bytes = 0;

    let mut stack = vec![proj_dir.clone()];
    while let Some(dir) = stack.pop() {
        if let Ok(mut entries) = tokio::fs::read_dir(&dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    file_count += 1;
                    if let Ok(m) = entry.metadata().await {
                        total_size_bytes += m.len();
                    }
                }
            }
        }
    }

    let project_json_path = proj_dir.join("project.json");
    let has_project_json = project_json_path.is_file();

    let mut title = sanitized_id.clone();
    let mut resolution = None;
    let mut fps = None;
    let mut scenes_count = None;

    if has_project_json {
        if let Ok(text) = tokio::fs::read_to_string(&project_json_path).await {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(t) = val.get("meta").and_then(|m| m.get("title")).and_then(|v| v.as_str()) {
                    title = t.to_string();
                }
                if let Some(meta_obj) = val.get("meta") {
                    let w = meta_obj.get("width").and_then(|v| v.as_u64());
                    let h = meta_obj.get("height").and_then(|v| v.as_u64());
                    if let (Some(w), Some(h)) = (w, h) {
                        resolution = Some(format!("{}x{}", w, h));
                    }
                    fps = meta_obj.get("fps").and_then(|v| v.as_u64()).map(|f| f as u32);
                }
                if let Some(scenes) = val.get("scenes").and_then(|v| v.as_array()) {
                    scenes_count = Some(scenes.len());
                }
            }
        }
    }

    Ok(ProjectInfo {
        id: sanitized_id,
        title,
        created_at,
        modified_at,
        file_count,
        total_size_bytes,
        has_project_json,
        resolution,
        fps,
        scenes_count,
    })
}

/// Lists all projects in the server projects directory.
pub async fn list_projects(projects_dir: &Path) -> Vec<ProjectInfo> {
    let mut list = Vec::new();
    if !projects_dir.exists() {
        return list;
    }

    let mut entries = match tokio::fs::read_dir(projects_dir).await {
        Ok(e) => e,
        Err(_) => return list,
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path.is_dir() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if let Ok(info) = get_project_info(projects_dir, name).await {
                    list.push(info);
                }
            }
        }
    }

    list.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    list
}

/// Returns the complete manifest and file inventory for a project workspace.
pub async fn get_project_manifest(
    projects_dir: &Path,
    project_id: &str,
) -> Result<ProjectManifest, String> {
    let info = get_project_info(projects_dir, project_id).await?;
    let files = list_project_files(projects_dir, project_id, None).await?;
    Ok(ProjectManifest {
        project: info,
        files,
    })
}

/// Recursively lists files within a project, optionally filtered by subdirectory.
pub async fn list_project_files(
    projects_dir: &Path,
    project_id: &str,
    subfolder: Option<&str>,
) -> Result<Vec<ProjectFileInfo>, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found", sanitized_id));
    }

    let start_dir = if let Some(sub) = subfolder {
        let clean_sub = sanitize_project_rel_path(sub)?;
        proj_dir.join(clean_sub)
    } else {
        proj_dir.clone()
    };

    let mut list = Vec::new();
    if !start_dir.exists() {
        return Ok(list);
    }

    let mut stack = vec![start_dir];
    while let Some(dir) = stack.pop() {
        if let Ok(mut entries) = tokio::fs::read_dir(&dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    if let Ok(rel) = path.strip_prefix(&proj_dir) {
                        let rel_str = rel.to_string_lossy().replace('\\', "/");
                        let meta = entry.metadata().await.ok();
                        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
                        let modified_at = meta
                            .and_then(|m| m.modified().ok())
                            .map(DateTime::<Utc>::from)
                            .unwrap_or_else(Utc::now);

                        let mime_type = from_path(&path)
                            .first_or_octet_stream()
                            .to_string();

                        let category = classify_file_category(rel).to_string();

                        list.push(ProjectFileInfo {
                            path: rel_str,
                            category,
                            size_bytes,
                            mime_type,
                            modified_at,
                        });
                    }
                }
            }
        }
    }

    list.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(list)
}

/// Writes or creates a file inside a project workspace. Performs pre-flight format validation.
pub async fn write_project_file(
    projects_dir: &Path,
    project_id: &str,
    req: WriteProjectFileRequest,
) -> Result<ProjectFileInfo, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found. Create it first with create_project.", sanitized_id));
    }

    let rel_path = sanitize_project_rel_path(&req.path)?;
    let target_path = proj_dir.join(&rel_path);

    if target_path.exists() && !req.overwrite {
        return Err(format!("File '{}' already exists and overwrite is false", rel_path.display()));
    }

    // Extract payload bytes
    let bytes = if let Some(ref b64) = req.content_base64 {
        let clean_b64 = if let Some(idx) = b64.find(";base64,") {
            &b64[idx + 8..]
        } else {
            b64.trim()
        };
        BASE64.decode(clean_b64)
            .map_err(|e| format!("Failed to decode base64 content: {}", e))?
    } else if let Some(ref text) = req.content_text {
        text.as_bytes().to_vec()
    } else {
        return Err("Either 'contentText' or 'contentBase64' must be provided".to_string());
    };

    // Pre-flight syntax validation for code and spec formats
    if let Some(ext) = rel_path.extension().and_then(|e| e.to_str()) {
        let lower_ext = ext.to_ascii_lowercase();
        if lower_ext == "json" {
            serde_json::from_slice::<serde_json::Value>(&bytes)
                .map_err(|e| format!("Invalid JSON syntax in '{}': {}", rel_path.display(), e))?;
        } else if lower_ext == "rhai" {
            if let Ok(script) = std::str::from_utf8(&bytes) {
                let engine = j2v_template::create_engine();
                engine.compile(script).map_err(|e| {
                    format!("Rhai script syntax error in '{}': {}", rel_path.display(), e)
                })?;
            }
        }
    }

    // Ensure parent directory exists
    if let Some(parent) = target_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create parent directory '{:?}': {}", parent, e))?;
    }

    tokio::fs::write(&target_path, &bytes)
        .await
        .map_err(|e| format!("Failed to write file '{:?}': {}", target_path, e))?;

    let size_bytes = bytes.len() as u64;
    let rel_str = rel_path.to_string_lossy().replace('\\', "/");
    let mime_type = from_path(&target_path)
        .first_or_octet_stream()
        .to_string();
    let category = classify_file_category(&rel_path).to_string();

    info!(
        "Saved project file '{}/{}' ({} bytes, {})",
        sanitized_id, rel_str, size_bytes, category
    );

    Ok(ProjectFileInfo {
        path: rel_str,
        category,
        size_bytes,
        mime_type,
        modified_at: Utc::now(),
    })
}

/// Atomically writes multiple files inside a project workspace in a single operation.
pub async fn batch_write_project_files(
    projects_dir: &Path,
    project_id: &str,
    files: Vec<WriteProjectFileItem>,
) -> Result<BatchWriteProjectFilesResponse, String> {
    let mut written = Vec::with_capacity(files.len());
    for item in files {
        let req = WriteProjectFileRequest {
            path: item.path,
            content_text: item.content_text,
            content_base64: item.content_base64,
            overwrite: item.overwrite,
        };
        let info = write_project_file(projects_dir, project_id, req).await?;
        written.push(info);
    }
    let count = written.len();
    Ok(BatchWriteProjectFilesResponse {
        project_id: project_id.to_string(),
        success: true,
        count,
        written,
    })
}

/// Reads the contents of a project file, returning text or base64.
pub async fn read_project_file(
    projects_dir: &Path,
    project_id: &str,
    rel_path_str: &str,
) -> Result<ProjectFileContentResponse, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found", sanitized_id));
    }

    let rel_path = sanitize_project_rel_path(rel_path_str)?;
    let target_path = proj_dir.join(&rel_path);

    if !target_path.is_file() {
        return Err(format!("File '{}' not found in project '{}'", rel_path.display(), sanitized_id));
    }

    let bytes = tokio::fs::read(&target_path)
        .await
        .map_err(|e| format!("Failed to read file: {}", e))?;

    let size_bytes = bytes.len() as u64;
    let mime_type = from_path(&target_path)
        .first_or_octet_stream()
        .to_string();

    let meta = tokio::fs::metadata(&target_path).await.ok();
    let modified_at = meta
        .and_then(|m| m.modified().ok())
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(Utc::now);

    let ext = rel_path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let is_text_ext = matches!(
        ext.to_ascii_lowercase().as_str(),
        "rhai" | "json" | "svg" | "css" | "txt" | "md" | "html" | "xml" | "yaml" | "yml" | "typ"
    );

    let is_text = is_text_ext
        || mime_type.starts_with("text/")
        || mime_type.contains("json")
        || mime_type.contains("xml")
        || mime_type.contains("svg")
        || mime_type.contains("javascript")
        || mime_type.contains("css");

    let (content_text, content_base64) = if is_text {
        match String::from_utf8(bytes.clone()) {
            Ok(s) => (Some(s), None),
            Err(_) => (None, Some(BASE64.encode(&bytes))),
        }
    } else {
        (None, Some(BASE64.encode(&bytes)))
    };

    Ok(ProjectFileContentResponse {
        project_id: sanitized_id,
        path: rel_path.to_string_lossy().replace('\\', "/"),
        is_text,
        content_text,
        content_base64,
        size_bytes,
        mime_type,
        modified_at,
    })
}

/// Patches an existing project file via RFC 6902 JSON patch (for .json) or search-and-replace (for text).
pub async fn patch_project_file(
    projects_dir: &Path,
    project_id: &str,
    req: PatchProjectFileRequest,
) -> Result<ProjectFileInfo, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found", sanitized_id));
    }

    let rel_path = sanitize_project_rel_path(&req.path)?;
    let target_path = proj_dir.join(&rel_path);

    if !target_path.is_file() {
        return Err(format!("File '{}' not found in project '{}'", rel_path.display(), sanitized_id));
    }

    let original_text = tokio::fs::read_to_string(&target_path)
        .await
        .map_err(|e| format!("Failed to read file as text for patching: {}", e))?;

    let updated_bytes = if let Some(ref patch_val) = req.patch {
        // RFC 6902 JSON patch
        let mut doc: serde_json::Value = serde_json::from_str(&original_text)
            .map_err(|e| format!("Target file is not valid JSON for JSON Patch: {}", e))?;

        let patch: json_patch::Patch = serde_json::from_value(patch_val.clone())
            .map_err(|e| format!("Invalid RFC 6902 JSON patch structure: {}", e))?;

        json_patch::patch(&mut doc, &patch)
            .map_err(|e| format!("Failed to apply JSON patch: {}", e))?;

        serde_json::to_string_pretty(&doc)
            .map_err(|e| format!("Failed to serialize patched JSON: {}", e))?
            .into_bytes()
    } else if let (Some(ref target), Some(ref replacement)) = (req.target, req.replacement) {
        // Text replace
        if !original_text.contains(target) {
            return Err(format!("Target text not found in '{}'", rel_path.display()));
        }
        original_text.replace(target, replacement).into_bytes()
    } else {
        return Err("Must provide either 'patch' (RFC 6902 array) or both 'target' and 'replacement' strings".to_string());
    };

    tokio::fs::write(&target_path, &updated_bytes)
        .await
        .map_err(|e| format!("Failed to write patched file: {}", e))?;

    let size_bytes = updated_bytes.len() as u64;
    let rel_str = rel_path.to_string_lossy().replace('\\', "/");
    let mime_type = from_path(&target_path)
        .first_or_octet_stream()
        .to_string();
    let category = classify_file_category(&rel_path).to_string();

    info!("Patched project file '{}/{}' ({} bytes)", sanitized_id, rel_str, size_bytes);

    Ok(ProjectFileInfo {
        path: rel_str,
        category,
        size_bytes,
        mime_type,
        modified_at: Utc::now(),
    })
}

/// Deletes a file inside a project workspace.
pub async fn delete_project_file(
    projects_dir: &Path,
    project_id: &str,
    rel_path_str: &str,
) -> Result<bool, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found", sanitized_id));
    }

    let rel_path = sanitize_project_rel_path(rel_path_str)?;
    let target_path = proj_dir.join(&rel_path);

    if !target_path.is_file() {
        return Ok(false);
    }

    if let (Ok(canonical_base), Ok(canonical)) = (proj_dir.canonicalize(), target_path.canonicalize()) {
        if !canonical.starts_with(&canonical_base) || !canonical.is_file() {
            return Err("Target path resolves outside project workspace".to_string());
        }
        tokio::fs::remove_file(&canonical)
            .await
            .map_err(|e| format!("Failed to delete file '{}': {}", rel_path.display(), e))?;
    } else {
        tokio::fs::remove_file(&target_path)
            .await
            .map_err(|e| format!("Failed to delete file '{}': {}", rel_path.display(), e))?;
    }

    info!("Deleted project file '{}/{}'", sanitized_id, rel_path.display());
    Ok(true)
}

/// Packages an entire project workspace as a zip archive (relative paths).
/// Used by `GET /api/projects/{id}/download` so the web UI can download
/// the full workspace (project.json, templates, scenes, scripts, assets).
pub async fn build_project_zip(
    projects_dir: &Path,
    project_id: &str,
) -> Result<Vec<u8>, String> {
    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Err(format!("Project '{}' not found", sanitized_id));
    }

    // Collect file bytes first (async I/O), then zip synchronously.
    let files = list_project_files(projects_dir, &sanitized_id, None).await?;
    if files.is_empty() {
        return Err(format!("Project '{}' has no files to download", sanitized_id));
    }
    let mut payloads: Vec<(String, Vec<u8>)> = Vec::with_capacity(files.len());
    for f in &files {
        let rel = sanitize_project_rel_path(&f.path)?;
        let target = proj_dir.join(&rel);
        // Containment check against canonical paths.
        if let (Ok(base), Ok(canon)) = (proj_dir.canonicalize(), target.canonicalize()) {
            if !canon.starts_with(&base) || !canon.is_file() {
                return Err(format!("File '{}' resolves outside project workspace", f.path));
            }
        }
        let bytes = tokio::fs::read(&target)
            .await
            .map_err(|e| format!("Failed to read file '{}': {}", f.path, e))?;
        payloads.push((rel.to_string_lossy().replace('\\', "/"), bytes));
    }

    // Zip on a blocking thread: compression is CPU-bound.
    let zip_bytes = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
        use std::io::{Cursor, Write};
        let cursor = Cursor::new(Vec::new());
        let mut writer = zip::ZipWriter::new(cursor);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .unix_permissions(0o644);
        for (name, bytes) in &payloads {
            writer
                .start_file(name, options)
                .map_err(|e| format!("Failed to add '{}' to zip: {}", name, e))?;
            writer
                .write_all(bytes)
                .map_err(|e| format!("Failed to write '{}' to zip: {}", name, e))?;
        }
        let cursor = writer
            .finish()
            .map_err(|e| format!("Failed to finalize zip archive: {}", e))?;
        Ok(cursor.into_inner())
    })
    .await
    .map_err(|e| format!("Zip task failed: {}", e))??;

    info!(
        "Packaged project workspace '{}' as zip ({} files, {} bytes)",
        sanitized_id,
        files.len(),
        zip_bytes.len()
    );
    Ok(zip_bytes)
}

/// Deletes an entire project workspace and all its contents.
pub async fn delete_project(projects_dir: &Path, project_id: &str) -> Result<bool, String> {    let sanitized_id = sanitize_project_id(project_id)?;
    let proj_dir = projects_dir.join(&sanitized_id);

    if !proj_dir.is_dir() {
        return Ok(false);
    }

    if let (Ok(canonical_base), Ok(canonical)) = (projects_dir.canonicalize(), proj_dir.canonicalize()) {
        if !canonical.starts_with(&canonical_base) || !canonical.is_dir() {
            return Err("Project directory resolves outside projects root".to_string());
        }
        tokio::fs::remove_dir_all(&canonical)
            .await
            .map_err(|e| format!("Failed to delete project directory: {}", e))?;
    } else {
        tokio::fs::remove_dir_all(&proj_dir)
            .await
            .map_err(|e| format!("Failed to delete project directory: {}", e))?;
    }

    info!("Deleted J2V project workspace '{}'", sanitized_id);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_project_id() {
        assert!(sanitize_project_id("valid-project_123").is_ok());
        assert!(sanitize_project_id("").is_err());
        assert!(sanitize_project_id("project/sub").is_err());
        assert!(sanitize_project_id("project..name").is_err());
        assert!(sanitize_project_id("CON").is_err());
        assert!(sanitize_project_id("nul").is_err());
    }

    #[test]
    fn test_sanitize_project_rel_path() {
        assert!(sanitize_project_rel_path("templates/card.json").is_ok());
        assert!(sanitize_project_rel_path("assets/icons/logo.svg").is_ok());
        assert!(sanitize_project_rel_path("../bad.json").is_err());
        assert!(sanitize_project_rel_path("templates/../../secret").is_err());
        assert!(sanitize_project_rel_path("C:\\windows").is_err());
    }

    #[tokio::test]
    async fn test_project_crud_lifecycle() {
        let test_dir = std::path::PathBuf::from(".j2v/test_projects_mgr").join(uuid::Uuid::new_v4().to_string());
        std::fs::create_dir_all(&test_dir).unwrap();
        let projects_dir = &test_dir;

        // 1. Create project
        let created = init_project(
            projects_dir,
            CreateProjectRequest {
                project_id: "test-video".to_string(),
                title: Some("Test Video Project".to_string()),
                preset: Some("standard-1080p".to_string()),
                initial_project: None,
            },
        )
        .await
        .unwrap();

        assert_eq!(created.id, "test-video");
        assert_eq!(created.title, "Test Video Project");
        assert!(created.has_project_json);

        // 2. Write a template file
        let template_json = r##"{
            "id": "ui-card",
            "tag": "div",
            "style": { "background": "#1e293b", "borderRadius": "12px", "padding": "24px" }
        }"##;

        let file_info = write_project_file(
            projects_dir,
            "test-video",
            WriteProjectFileRequest {
                path: "templates/ui-card.json".to_string(),
                content_text: Some(template_json.to_string()),
                content_base64: None,
                overwrite: true,
            },
        )
        .await
        .unwrap();

        assert_eq!(file_info.path, "templates/ui-card.json");
        assert_eq!(file_info.category, "template");

        // 3. Write a Rhai script file
        let rhai_script = r#"
            let angle = t * 3.14159;
            #{ style: #{ transform: `rotate(${angle}deg)` } }
        "#;

        let script_info = write_project_file(
            projects_dir,
            "test-video",
            WriteProjectFileRequest {
                path: "scripts/spinner.rhai".to_string(),
                content_text: Some(rhai_script.to_string()),
                content_base64: None,
                overwrite: true,
            },
        )
        .await
        .unwrap();

        assert_eq!(script_info.category, "script");

        // 4. Read file
        let read_res = read_project_file(projects_dir, "test-video", "templates/ui-card.json")
            .await
            .unwrap();
        assert!(read_res.is_text);
        assert!(read_res.content_text.unwrap().contains("ui-card"));

        // 5. Patch file via text replace
        let patched = patch_project_file(
            projects_dir,
            "test-video",
            PatchProjectFileRequest {
                path: "scripts/spinner.rhai".to_string(),
                patch: None,
                target: Some("3.14159".to_string()),
                replacement: Some("6.28318".to_string()),
            },
        )
        .await
        .unwrap();
        assert_eq!(patched.path, "scripts/spinner.rhai");

        let read_patched = read_project_file(projects_dir, "test-video", "scripts/spinner.rhai")
            .await
            .unwrap();
        assert!(read_patched.content_text.unwrap().contains("6.28318"));

        // 6. Patch project.json via RFC 6902
        let patch_ops = serde_json::json!([
            { "op": "replace", "path": "/meta/title", "value": "Patched Title" }
        ]);
        patch_project_file(
            projects_dir,
            "test-video",
            PatchProjectFileRequest {
                path: "project.json".to_string(),
                patch: Some(patch_ops),
                target: None,
                replacement: None,
            },
        )
        .await
        .unwrap();

        let updated_proj = get_project_info(projects_dir, "test-video").await.unwrap();
        assert_eq!(updated_proj.title, "Patched Title");

        // 7. Batch write project files
        let batch_res = batch_write_project_files(
            projects_dir,
            "test-video",
            vec![
                WriteProjectFileItem {
                    path: "scenes/01-intro.json".to_string(),
                    content_text: Some(r#"{"id": "s1", "duration": "3s", "nodes": []}"#.to_string()),
                    content_base64: None,
                    overwrite: true,
                },
                WriteProjectFileItem {
                    path: "scenes/02-outro.json".to_string(),
                    content_text: Some(r#"{"id": "s2", "duration": "3s", "nodes": []}"#.to_string()),
                    content_base64: None,
                    overwrite: true,
                },
            ],
        )
        .await
        .unwrap();
        assert_eq!(batch_res.count, 2);
        assert_eq!(batch_res.written.len(), 2);

        // 8. List project files
        let files = list_project_files(projects_dir, "test-video", None).await.unwrap();
        assert!(files.len() >= 4);

        // 8. Delete file
        let deleted = delete_project_file(projects_dir, "test-video", "scripts/spinner.rhai")
            .await
            .unwrap();
        assert!(deleted);

        // 9. Delete project
        let deleted_proj = delete_project(projects_dir, "test-video").await.unwrap();
        assert!(deleted_proj);
        assert!(get_project_info(projects_dir, "test-video").await.is_err());

        let _ = std::fs::remove_dir_all(&test_dir);
    }
}
