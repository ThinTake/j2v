use std::path::{Path, PathBuf};
use chrono::{DateTime, Utc};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use mime_guess::from_path;
use tracing::info;

use crate::models::{AssetInfo, UploadAssetRequest, UploadAssetResponse};

pub fn sanitize_rel_path(filename: &str, scope: Option<&str>) -> Result<PathBuf, String> {
    let raw_name = filename.trim().replace('\\', "/");
    if raw_name.is_empty() {
        return Err("Filename cannot be empty".to_string());
    }

    // Disallow path traversal
    for segment in raw_name.split('/') {
        if segment == ".." || segment == "." || segment.contains(':') {
            return Err(format!("Invalid path segment '{}' in filename", segment));
        }
    }

    let trimmed = raw_name.trim_start_matches('/');
    if let Some(s) = scope {
        let clean_scope = s.trim().replace('\\', "/").trim_matches('/').to_string();
        for segment in clean_scope.split('/') {
            if segment == ".." || segment == "." || segment.contains(':') {
                return Err(format!("Invalid scope segment '{}'", segment));
            }
        }
        if !clean_scope.is_empty() {
            return Ok(PathBuf::from(clean_scope).join(trimmed));
        }
    }

    Ok(PathBuf::from(trimmed))
}

pub async fn save_asset(
    assets_dir: &Path,
    req: UploadAssetRequest,
) -> Result<UploadAssetResponse, String> {
    let rel_path = sanitize_rel_path(&req.filename, req.scope.as_deref())?;
    let target_path = assets_dir.join(&rel_path);

    if target_path.exists() && !req.overwrite {
        return Err(format!("Asset '{}' already exists and overwrite is false", rel_path.display()));
    }

    if let Some(parent) = target_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create directory '{:?}': {}", parent, e))?;
    }

    let bytes = if let Some(ref b64) = req.content_base64 {
        // Strip data URI prefix if present (e.g. "data:image/png;base64,....")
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
        return Err("Either 'contentBase64' or 'contentText' must be provided".to_string());
    };

    let size_bytes = bytes.len() as u64;
    tokio::fs::write(&target_path, &bytes)
        .await
        .map_err(|e| format!("Failed to write asset file: {}", e))?;

    let path_str = rel_path.to_string_lossy().replace('\\', "/");
    let mime_type = from_path(&target_path)
        .first_or_octet_stream()
        .to_string();

    info!("Saved asset '{}' ({} bytes, {})", path_str, size_bytes, mime_type);

    Ok(UploadAssetResponse {
        success: true,
        filename: req.filename,
        path: format!("assets/{}", path_str),
        url: format!("/assets/{}", path_str),
        size_bytes,
        mime_type,
        message: format!("Asset successfully saved to assets/{}", path_str),
    })
}

pub async fn list_assets_in_dir(assets_dir: &Path) -> Vec<AssetInfo> {
    let mut list = Vec::new();
    if !assets_dir.exists() {
        return list;
    }

    let mut stack = vec![assets_dir.to_path_buf()];

    while let Some(dir) = stack.pop() {
        let mut entries = match tokio::fs::read_dir(&dir).await {
            Ok(e) => e,
            Err(_) => continue,
        };

        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file() {
                if let Ok(rel) = path.strip_prefix(assets_dir) {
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

                    list.push(AssetInfo {
                        filename: path.file_name().unwrap_or_default().to_string_lossy().to_string(),
                        path: format!("assets/{}", rel_str),
                        url: format!("/assets/{}", rel_str),
                        size_bytes,
                        mime_type,
                        modified_at,
                    });
                }
            }
        }
    }

    list.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));
    list
}

pub async fn delete_asset_file(assets_dir: &Path, rel_path: &str) -> Result<bool, String> {
    let sanitized = sanitize_rel_path(rel_path, None)?;
    let target = assets_dir.join(&sanitized);

    if !target.exists() {
        return Ok(false);
    }

    if let (Ok(canonical_base), Ok(canonical)) = (assets_dir.canonicalize(), target.canonicalize()) {
        if !canonical.starts_with(&canonical_base) || !canonical.is_file() {
            return Err("Target path resolves outside assets directory".to_string());
        }
        tokio::fs::remove_file(&canonical)
            .await
            .map_err(|e| format!("Failed to delete asset: {}", e))?;
    } else {
        tokio::fs::remove_file(&target)
            .await
            .map_err(|e| format!("Failed to delete asset: {}", e))?;
    }

    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_rel_path() {
        assert!(sanitize_rel_path("../bad.png", None).is_err());
        assert!(sanitize_rel_path("sub/../../bad.png", None).is_err());
        assert!(sanitize_rel_path("C:\\windows\\bad.png", None).is_err());

        let ok = sanitize_rel_path("images/logo.png", None).unwrap();
        assert_eq!(ok.to_string_lossy().replace('\\', "/"), "images/logo.png");

        let ok_scope = sanitize_rel_path("logo.png", Some("project1")).unwrap();
        assert_eq!(ok_scope.to_string_lossy().replace('\\', "/"), "project1/logo.png");
    }
}
