use std::fs;
use std::path::{Path, PathBuf};
use sha2::{Digest, Sha256};

/// Default disk-cache directory for synthesized TTS WAVs when neither
/// `J2V_TTS_CACHE_DIR` nor `tts.cacheDir` is set: the OS cache dir
/// (`dirs::cache_dir()`) + `j2v/tts` — `%LOCALAPPDATA%\j2v\tts` on Windows,
/// `~/Library/Caches/j2v/tts` on macOS, `$XDG_CACHE_HOME/j2v/tts` on Linux.
/// Falls back to `<temp>/j2v/tts` when no OS cache dir can be determined.
/// Deliberately independent of the project directory / cwd so the cache is
/// shared (and hit) across projects and working directories.
pub fn default_tts_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .map(|d| d.join("j2v").join("tts"))
        .unwrap_or_else(|| std::env::temp_dir().join("j2v").join("tts"))
}

/// Anchors a configured cache path to the project `base_dir`: absolute paths
/// pass through, relative paths join onto `base_dir` (an empty `base_dir` —
/// bare project filename — means the project lives in the cwd, i.e. `"."`).
fn anchor_to_base(path: &Path, base_dir: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else if base_dir.as_os_str().is_empty() {
        Path::new(".").join(path)
    } else {
        base_dir.join(path)
    }
}

fn resolve_tts_cache_dir_from(
    env_value: Option<&str>,
    config_value: Option<&str>,
    base_dir: &Path,
    os_default: &Path,
) -> PathBuf {
    for candidate in [env_value, config_value] {
        if let Some(v) = candidate.map(str::trim).filter(|s| !s.is_empty()) {
            return anchor_to_base(Path::new(v), base_dir);
        }
    }
    os_default.to_path_buf()
}

/// Resolves the active TTS cache directory. Precedence:
/// 1. `J2V_TTS_CACHE_DIR` environment variable
/// 2. `tts.cacheDir` from the merged config (global/local/explicit/project)
/// 3. [`default_tts_cache_dir`] (OS cache dir)
///
/// Relative values are anchored to `base_dir`, not the process cwd.
pub fn resolve_tts_cache_dir(config_cache_dir: Option<&str>, base_dir: &Path) -> PathBuf {
    let env_value = std::env::var("J2V_TTS_CACHE_DIR").ok();
    resolve_tts_cache_dir_from(
        env_value.as_deref(),
        config_cache_dir,
        base_dir,
        &default_tts_cache_dir(),
    )
}

/// [`resolve_tts_cache_dir`] for a project: merges global + local + explicit
/// config with the project's own `tts` block, then resolves. This is the
/// single entry point shared by TTS synthesis, aligner sidecars, and the
/// voice-preview command so all three always agree on the cache location.
pub fn resolve_tts_cache_dir_for_project(
    project: &j2v_types::Project,
    base_dir: &Path,
    explicit_config: Option<&Path>,
) -> PathBuf {
    let mut app_config = j2v_types::J2vConfig::load_resolved(Some(base_dir), explicit_config);
    if let Some(proj_tts) = project.get_tts_config() {
        app_config.merge_tts(proj_tts);
    }
    resolve_tts_cache_dir(
        app_config
            .get_tts_config()
            .and_then(|c| c.cache_dir.as_deref()),
        base_dir,
    )
}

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
    fn test_resolve_cache_dir_precedence_env_over_config_over_os() {
        let base = Path::new("proj");
        let os_default = Path::new("/os/j2v/tts");
        // Env wins over config (absolute values pass through untouched).
        assert_eq!(
            resolve_tts_cache_dir_from(Some("/env/tts"), Some("/cfg/tts"), base, os_default),
            PathBuf::from("/env/tts")
        );
        // Config wins over the OS default.
        assert_eq!(
            resolve_tts_cache_dir_from(None, Some("/cfg/tts"), base, os_default),
            PathBuf::from("/cfg/tts")
        );
        // Neither set -> OS cache default (cwd/project independent).
        assert_eq!(
            resolve_tts_cache_dir_from(None, None, base, os_default),
            PathBuf::from("/os/j2v/tts")
        );
    }

    #[test]
    fn test_resolve_cache_dir_relative_anchored_to_base_and_blanks_ignored() {
        let base = Path::new("proj");
        let os_default = Path::new("/os/j2v/tts");
        // Relative config path anchors to the project dir, not the cwd.
        assert_eq!(
            resolve_tts_cache_dir_from(None, Some(".j2v/cache/tts"), base, os_default),
            PathBuf::from("proj/.j2v/cache/tts")
        );
        // Relative env path anchors the same way.
        assert_eq!(
            resolve_tts_cache_dir_from(Some("rel/tts"), None, base, os_default),
            PathBuf::from("proj/rel/tts")
        );
        // Blank/whitespace values count as unset and fall through.
        assert_eq!(
            resolve_tts_cache_dir_from(Some("  "), Some(""), base, os_default),
            PathBuf::from("/os/j2v/tts")
        );
        // Empty base_dir (bare project filename) anchors to ".".
        assert_eq!(
            resolve_tts_cache_dir_from(None, Some("cache/tts"), Path::new(""), os_default),
            PathBuf::from("./cache/tts")
        );
    }

    #[test]
    fn test_default_tts_cache_dir_is_os_cache_subdir() {
        let dir = default_tts_cache_dir();
        assert!(dir.ends_with("j2v/tts"), "expected .../j2v/tts, got {}", dir.display());
        assert!(dir.is_absolute(), "OS cache dir must be absolute: {}", dir.display());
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
