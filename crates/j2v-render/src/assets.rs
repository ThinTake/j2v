use j2v_types::data_uri;
use skia_safe::{Data, Image};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Clone, Default)]
pub struct ImageCache {
    cache: Arc<RwLock<HashMap<String, Image>>>,
    base_dir: Option<PathBuf>,
}

impl ImageCache {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
            base_dir: None,
        }
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            cache: Arc::new(RwLock::new(HashMap::new())),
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
        let src = src.trim();
        {
            let map = self.cache.read().map_err(|e| e.to_string())?;
            if let Some(img) = map.get(src) {
                return Ok(img.clone());
            }
        }

        let bytes = if data_uri::is_data_uri(src) {
            data_uri::decode(src).map_err(|e| format!("Failed to decode data URI: {}", e))?
        } else if src.starts_with("http://") || src.starts_with("https://") {
            let client = reqwest::blocking::Client::builder()
                .user_agent("J2V-Engine/1.0 (https://thintake.in)")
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
        let decoded = Image::from_encoded(data).ok_or_else(|| {
            if data_uri::is_data_uri(src) {
                "Failed to decode image data from data URI".to_string()
            } else {
                format!("Failed to decode image data from '{}'", src)
            }
        })?;

        let image = if decoded.width() > 0 && decoded.height() > 0 {
            decoded
                .make_raster_image(None, skia_safe::image::CachingHint::Allow)
                .unwrap_or(decoded)
        } else {
            decoded
        };

        let mut map = self.cache.write().map_err(|e| e.to_string())?;
        if let Some(existing) = map.get(src) {
            return Ok(existing.clone());
        }
        map.insert(src.to_string(), image.clone());
        Ok(image)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TINY_PNG_B64: &str =
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

    fn tiny_png_bytes() -> Vec<u8> {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD
            .decode(TINY_PNG_B64)
            .unwrap()
    }

    #[test]
    fn decodes_base64_png_data_uri() {
        let cache = ImageCache::new();
        let src = format!("data:image/png;base64,{}", TINY_PNG_B64);
        let image = cache.get_or_load(&src).expect("base64 PNG");
        assert_eq!((image.width(), image.height()), (1, 1));
    }

    #[test]
    fn decodes_percent_encoded_png_data_uri() {
        let mut encoded = String::from("data:image/png,");
        for byte in tiny_png_bytes() {
            encoded.push_str(&format!("%{:02X}", byte));
        }
        let cache = ImageCache::new();
        let image = cache.get_or_load(&encoded).expect("percent-encoded PNG");
        assert_eq!((image.width(), image.height()), (1, 1));
    }

    #[test]
    fn trims_and_caches_sources() {
        let cache = ImageCache::new();
        let src = format!("data:image/png;base64,{}", TINY_PNG_B64);
        let padded = format!("  {}  ", src);
        let first = cache.get_or_load(&padded).expect("first load");
        let second = cache.get_or_load(&src).expect("cache hit");
        assert_eq!(first.width(), second.width());
        assert_eq!(first.height(), second.height());
    }

    #[test]
    fn sanitizes_data_uri_errors() {
        let cache = ImageCache::new();
        let payload = "A".repeat(2048);
        let src = format!("data:image/png;base64,{}", payload);
        let err = cache.get_or_load(&src).unwrap_err();
        assert!(!err.contains(&payload), "error leaked the payload: {}", err);
        assert!(err.contains("data URI"));
    }
}
