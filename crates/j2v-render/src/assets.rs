use skia_safe::{Data, Image};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
pub struct ImageCache {
    cache: Arc<Mutex<HashMap<String, Image>>>,
    base_dir: Option<PathBuf>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
            base_dir: None,
        }
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
            base_dir: Some(base_dir.as_ref().to_path_buf()),
        }
    }

    pub fn set_base_dir(&mut self, base_dir: impl AsRef<Path>) {
        self.base_dir = Some(base_dir.as_ref().to_path_buf());
    }

    pub fn base_dir(&self) -> Option<&Path> {
        self.base_dir.as_deref()
    }

    pub fn get_or_load(&self, src: &str) -> Result<Image, String> {
        let mut map = self.cache.lock().map_err(|e| e.to_string())?;
        if let Some(img) = map.get(src) {
            return Ok(img.clone());
        }

        let bytes = if let Some(rest) = src.strip_prefix("data:") {
            if let Some((_, b64)) = rest.split_once(";base64,") {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD
                    .decode(b64.trim())
                    .map_err(|e| format!("Failed to decode base64 data URI: {}", e))?
            } else if let Some((_, raw)) = rest.split_once(',') {
                raw.as_bytes().to_vec()
            } else {
                return Err("Invalid data URI format".to_string());
            }
        } else if src.starts_with("http://") || src.starts_with("https://") {
            let client = reqwest::blocking::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|e| format!("Failed to create HTTP client: {}", e))?;
            let resp = client
                .get(src)
                .send()
                .map_err(|e| format!("Failed to fetch '{}': {}", src, e))?
                .error_for_status()
                .map_err(|e| format!("HTTP error fetching '{}': {}", src, e))?;
            resp.bytes()
                .map_err(|e| format!("Failed to read response body for '{}': {}", src, e))?
                .to_vec()
        } else {
            let path = if let Some(ref base) = self.base_dir {
                let candidate = base.join(src);
                if candidate.exists() {
                    candidate
                } else {
                    PathBuf::from(src)
                }
            } else {
                PathBuf::from(src)
            };

            std::fs::read(&path)
                .map_err(|e| format!("Failed to read image file '{:?}': {}", path, e))?
        };

        let data = Data::new_copy(&bytes);
        let image = Image::from_encoded(data)
            .ok_or_else(|| format!("Failed to decode image data from '{}'", src))?;

        map.insert(src.to_string(), image.clone());
        Ok(image)
    }
}
