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
        Self::compute_key_for_service(provider, model, lang, voice, pace, pitch, text, None)
    }

    /// Computes a deterministic cache key incorporating non-default service
    /// format/request options (`responseFormat`, `pcmSampleRate`, `pcmChannels`,
    /// `sendSpeed`, `sendLanguage`) so changing them invalidates stale entries,
    /// while keeping identical hashes for default `"wav"` services.
    #[allow(clippy::too_many_arguments)]
    pub fn compute_key_for_service(
        provider: &str,
        model: &str,
        lang: &str,
        voice: Option<&str>,
        pace: f64,
        pitch: f64,
        text: &str,
        service: Option<&super::registry::ResolvedService>,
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
        if let Some(svc) = service {
            if svc.response_format != "wav" || !svc.send_speed || !svc.send_language {
                hasher.update(
                    format!(
                        ":fmt={}:sr={}:ch={}:spd={}:lang={}",
                        svc.response_format,
                        svc.pcm_sample_rate,
                        svc.pcm_channels,
                        svc.send_speed,
                        svc.send_language
                    )
                    .as_bytes(),
                );
            }
        }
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

    #[test]
    fn test_tts_cache_key_respects_pcm_and_flag_options() {
        let base = TtsCache::compute_key("svc", "m", "en", Some("v"), 1.0, 0.0, "hi");
        let mut svc = super::super::registry::ResolvedService {
            id: "svc".to_string(),
            kind: j2v_types::TtsServiceKind::OpenaiCompatible,
            display_name: "Svc".to_string(),
            base_url: "http://localhost".to_string(),
            api_key: None,
            api_key_env: None,
            timeout_ms: 1000,
            default_model: Some("m".to_string()),
            response_format: "wav".to_string(),
            pcm_sample_rate: 44_100,
            pcm_channels: 1,
            send_speed: true,
            send_language: true,
            models: std::collections::HashMap::new(),
            enabled: true,
        };
        // Default service options produce the exact same key for backward compatibility.
        assert_eq!(
            TtsCache::compute_key_for_service("svc", "m", "en", Some("v"), 1.0, 0.0, "hi", Some(&svc)),
            base
        );

        svc.response_format = "pcm".to_string();
        let pcm_44k = TtsCache::compute_key_for_service(
            "svc", "m", "en", Some("v"), 1.0, 0.0, "hi", Some(&svc),
        );
        assert_ne!(pcm_44k, base);

        svc.pcm_sample_rate = 24_000;
        let pcm_24k = TtsCache::compute_key_for_service(
            "svc", "m", "en", Some("v"), 1.0, 0.0, "hi", Some(&svc),
        );
        assert_ne!(pcm_24k, pcm_44k);

        svc.send_speed = false;
        let no_speed = TtsCache::compute_key_for_service(
            "svc", "m", "en", Some("v"), 1.0, 0.0, "hi", Some(&svc),
        );
        assert_ne!(no_speed, pcm_24k);
    }
}
