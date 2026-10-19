use std::fs;
use std::path::{Path, PathBuf};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub struct TtsCache {
    base_dir: PathBuf,
}

impl TtsCache {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    pub fn compute_key(
        provider: &str,
        model: &str,
        lang: &str,
        voice: Option<&str>,
        pace: f64,
        pitch: f64,
        text: &str,
    ) -> String {
        let mut hasher = Sha256::new();
        hasher.update(provider.as_bytes());
        hasher.update(b":");
        hasher.update(model.as_bytes());
        hasher.update(b":");
        hasher.update(lang.as_bytes());
        hasher.update(b":");
        hasher.update(voice.unwrap_or("").as_bytes());
        hasher.update(b":");
        hasher.update(format!("{:.3}", pace).as_bytes());
        hasher.update(b":");
        hasher.update(format!("{:.3}", pitch).as_bytes());
        hasher.update(b":");
        hasher.update(text.trim().as_bytes());
        let result = hasher.finalize();
        format!("{:x}", result)
    }

    pub fn get_path(&self, key: &str) -> PathBuf {
        self.base_dir.join(format!("{}.wav", key))
    }

    pub fn exists(&self, key: &str) -> bool {
        let path = self.get_path(key);
        if let Ok(meta) = fs::metadata(&path) {
            meta.is_file() && meta.len() > 0
        } else {
            false
        }
    }

    pub fn read(&self, key: &str) -> Option<Vec<u8>> {
        if !self.exists(key) {
            return None;
        }
        fs::read(self.get_path(key)).ok()
    }

    pub fn write(&self, key: &str, data: &[u8]) -> std::io::Result<PathBuf> {
        fs::create_dir_all(&self.base_dir)?;
        let path = self.get_path(key);
        fs::write(&path, data)?;
        Ok(path)
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tts_cache_key_deterministic() {
        let k1 = TtsCache::compute_key("sarvam", "bulbul:v4-flash", "hi-IN", Some("aparna_hi_customer"), 1.0, 0.0, "नमस्ते");
        let k2 = TtsCache::compute_key("sarvam", "bulbul:v4-flash", "hi-IN", Some("aparna_hi_customer"), 1.0, 0.0, "नमस्ते");
        let k3 = TtsCache::compute_key("sarvam", "bulbul:v4-flash", "hi-IN", Some("shubh_hi_customer"), 1.0, 0.0, "नमस्ते");
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
    }

    #[test]
    fn test_tts_cache_write_and_read() {
        let tmp = std::env::temp_dir().join(format!("j2v_test_tts_cache_{}", std::process::id()));
        let cache = TtsCache::new(&tmp);
        let key = "sample_test_key";
        let data = b"RIFFmockwavdata";

        assert!(!cache.exists(key));
        let path = cache.write(key, data).expect("write failed");
        assert!(path.exists());
        assert!(cache.exists(key));
        assert_eq!(cache.read(key), Some(data.to_vec()));

        let _ = fs::remove_dir_all(&tmp);
    }
}
