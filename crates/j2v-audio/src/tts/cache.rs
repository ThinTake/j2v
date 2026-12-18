use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use sha2::{Digest, Sha256};

/// Number of leading hex characters of the TTS cache key used in `<nodeId>-hash_<h>.wav`.
pub const TTS_SHORT_HASH_LEN: usize = 16;

/// Summary of files deleted when pruning unreferenced files from a project's `assets/tts/`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PruneStats {
    pub removed_wavs: usize,
    pub removed_sidecars: usize,
}

/// Default OS-global disk-cache directory for standalone TTS operations when
/// no project context exists (`preview-voice` without `--project`):
/// `%LOCALAPPDATA%\j2v\tts` on Windows, `~/Library/Caches/j2v/tts` on macOS,
/// `$XDG_CACHE_HOME/j2v/tts` on Linux.
pub fn default_tts_cache_dir() -> PathBuf {
    dirs::cache_dir()
        .map(|d| d.join("j2v").join("tts"))
        .unwrap_or_else(|| std::env::temp_dir().join("j2v").join("tts"))
}

/// Default project-local TTS storage directory (`<base_dir>/assets/tts`).
pub fn default_project_tts_dir(base_dir: &Path) -> PathBuf {
    anchor_to_base(Path::new("assets").join("tts").as_path(), base_dir)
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
    default_dir: &Path,
) -> PathBuf {
    for candidate in [env_value, config_value] {
        if let Some(v) = candidate.map(str::trim).filter(|s| !s.is_empty()) {
            return anchor_to_base(Path::new(v), base_dir);
        }
    }
    default_dir.to_path_buf()
}

/// Resolves the active project TTS directory. Precedence:
/// 1. `J2V_TTS_CACHE_DIR` environment variable
/// 2. `tts.cacheDir` from the merged config (global/local/explicit/project)
/// 3. [`default_project_tts_dir`] (`<base_dir>/assets/tts`)
///
/// Relative values are anchored to `base_dir`, not the process cwd.
pub fn resolve_tts_cache_dir(config_cache_dir: Option<&str>, base_dir: &Path) -> PathBuf {
    let env_value = std::env::var("J2V_TTS_CACHE_DIR").ok();
    resolve_tts_cache_dir_from(
        env_value.as_deref(),
        config_cache_dir,
        base_dir,
        &default_project_tts_dir(base_dir),
    )
}

/// Variant of [`resolve_tts_cache_dir`] for unscoped / project-less commands
/// (e.g. `preview-voice` without `--project`), defaulting to OS cache dir so
/// running outside a project does not create `./assets/tts`.
pub fn resolve_tts_cache_dir_unscoped(config_cache_dir: Option<&str>, base_dir: &Path) -> PathBuf {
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

/// Sanitizes a narrator `node.id` into a filesystem-safe prefix.
/// Falls back to `"narrator"` when omitted or empty after sanitization.
pub fn sanitize_node_id(node_id: Option<&str>) -> String {
    let raw = node_id.unwrap_or("").trim();
    if raw.is_empty() {
        return "narrator".to_string();
    }
    let mut out = String::with_capacity(raw.len().min(48));
    let mut last_dash = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 48 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "narrator".to_string()
    } else {
        trimmed
    }
}

/// Truncates a full TTS cache key to its short filename digest.
pub fn short_cache_hash(key: &str) -> &str {
    let trimmed = key.trim();
    match trimmed.char_indices().nth(TTS_SHORT_HASH_LEN) {
        Some((idx, _)) => &trimmed[..idx],
        None => trimmed,
    }
}

/// Canonical filename for a narrator TTS artifact: `<nodeId>-hash_<short>.wav`.
pub fn tts_entry_filename(node_id: Option<&str>, key: &str) -> String {
    format!("{}-hash_{}.wav", sanitize_node_id(node_id), short_cache_hash(key))
}

/// Extracts the hash token from a J2V-managed TTS WAV filename:
/// - `<nodeId>-hash_<hex>.wav`
/// - legacy `<64hex>.wav`
pub fn parse_managed_wav_hash(file_name: &str) -> Option<&str> {
    let stem = file_name
        .strip_suffix(".wav")
        .or_else(|| file_name.strip_suffix(".WAV"))?;
    if let Some((_prefix, hash)) = stem.rsplit_once("-hash_") {
        if !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()) && hash.len() >= 8 {
            return Some(hash);
        }
    }
    if stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(stem);
    }
    None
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
        self.get_path_for_node(None, key)
    }

    /// Path for a specific narrator node: `<base_dir>/<sanitized_node_id>-hash_<short>.wav`.
    pub fn get_path_for_node(&self, node_id: Option<&str>, key: &str) -> PathBuf {
        self.base_dir.join(tts_entry_filename(node_id, key))
    }

    fn is_valid_audio_file(path: &Path) -> bool {
        fs::metadata(path)
            .map(|meta| meta.is_file() && meta.len() > 0)
            .unwrap_or(false)
    }

    /// Resolves an existing cached WAV matching `key`:
    /// 1. Exact `<nodeId>-hash_<short>.wav`
    /// 2. Legacy `<key>.wav`
    /// 3. Any `*-hash_<short>.wav` in `base_dir` (allows `node.id` renames
    ///    without re-calling the TTS API when text and voice params are unchanged;
    ///    prefers non-`preview-` filenames when both exist).
    pub fn resolve_existing_path(&self, node_id: Option<&str>, key: &str) -> Option<PathBuf> {
        let exact = self.get_path_for_node(node_id, key);
        if Self::is_valid_audio_file(&exact) {
            return Some(exact);
        }
        let legacy = self.base_dir.join(format!("{}.wav", key));
        if Self::is_valid_audio_file(&legacy) {
            return Some(legacy);
        }

        let target_short = short_cache_hash(key);
        if target_short.is_empty() {
            return None;
        }

        let entries = fs::read_dir(&self.base_dir).ok()?;
        let mut matches: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !Self::is_valid_audio_file(&path) {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let Some(stem) = name.strip_suffix(".wav").or_else(|| name.strip_suffix(".WAV")) else {
                continue;
            };
            if let Some((_, suffix)) = stem.rsplit_once("-hash_") {
                if suffix == target_short {
                    matches.push(path);
                }
            }
        }
        matches.sort();
        matches
            .iter()
            .find(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| !n.starts_with("preview-hash_"))
                    .unwrap_or(true)
            })
            .cloned()
            .or_else(|| matches.into_iter().next())
    }

    fn atomic_replace_with<F>(dest: &Path, populate: F) -> std::io::Result<()>
    where
        F: FnOnce(&Path) -> std::io::Result<()>,
    {
        static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = dest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("tts");
        let tmp = dest.with_file_name(format!(".{}.{}.{}.tmp", file_name, std::process::id(), seq));
        if let Err(e) = populate(&tmp) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        if let Err(e) = fs::rename(&tmp, dest) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(())
    }

    /// Ensures an existing hash-matched WAV exists under `node_id`'s filename
    /// (copying atomically if `existing` has a different filename so old `node.id`
    /// or `preview-` entries are superseded safely until render-time pruning).
    pub fn ensure_node_path(
        &self,
        existing: &Path,
        node_id: Option<&str>,
        key: &str,
    ) -> std::io::Result<PathBuf> {
        let desired = self.get_path_for_node(node_id, key);
        if existing == desired && Self::is_valid_audio_file(&desired) {
            return Ok(desired);
        }
        fs::create_dir_all(&self.base_dir)?;
        Self::atomic_replace_with(&desired, |tmp| fs::copy(existing, tmp).map(|_| ()))?;
        Ok(desired)
    }

    pub fn exists(&self, key: &str) -> bool {
        self.resolve_existing_path(None, key).is_some()
    }

    pub fn read(&self, key: &str) -> Option<Vec<u8>> {
        let path = self.resolve_existing_path(None, key)?;
        fs::read(path).ok()
    }

    pub fn write(&self, key: &str, data: &[u8]) -> std::io::Result<PathBuf> {
        self.write_for_node(None, key, data)
    }

    pub fn write_for_node(
        &self,
        node_id: Option<&str>,
        key: &str,
        data: &[u8],
    ) -> std::io::Result<PathBuf> {
        fs::create_dir_all(&self.base_dir)?;
        let path = self.get_path_for_node(node_id, key);
        Self::atomic_replace_with(&path, |tmp| fs::write(tmp, data))?;
        Ok(path)
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    /// Deletes unreferenced J2V-managed TTS files inside `self.base_dir`, ONLY
    /// when `self.base_dir` is strictly inside `project_base_dir` (refuses to
    /// touch external/shared caches such as OS cache or `J2V_TTS_CACHE_DIR`).
    pub fn prune_unused(
        &self,
        project_base_dir: &Path,
        keep_files: &HashSet<PathBuf>,
        keep_sidecars: Option<&HashSet<PathBuf>>,
    ) -> std::io::Result<PruneStats> {
        if !self.base_dir.is_dir() {
            return Ok(PruneStats::default());
        }
        let base_anchor = if project_base_dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            project_base_dir
        };
        let Ok(canon_base) = fs::canonicalize(base_anchor) else {
            return Ok(PruneStats::default());
        };
        let Ok(canon_cache) = fs::canonicalize(&self.base_dir) else {
            return Ok(PruneStats::default());
        };
        // Safety guard: never prune outside the project directory or at project root.
        if !canon_cache.starts_with(&canon_base) || canon_cache == canon_base {
            return Ok(PruneStats::default());
        }

        let canon_keep: HashSet<PathBuf> = keep_files
            .iter()
            .filter_map(|p| fs::canonicalize(p).ok())
            .collect();

        let mut stats = PruneStats::default();
        for entry in fs::read_dir(&canon_cache)?.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if parse_managed_wav_hash(name).is_none() {
                continue;
            }
            let canon_path = fs::canonicalize(&path).unwrap_or(path.clone());
            if !canon_keep.contains(&canon_path) && fs::remove_file(&path).is_ok() {
                stats.removed_wavs += 1;
            }
        }

        if let Some(sidecars) = keep_sidecars {
            let align_dir = canon_cache.join("align");
            if align_dir.is_dir() {
                let canon_sidecars: HashSet<PathBuf> = sidecars
                    .iter()
                    .filter_map(|p| fs::canonicalize(p).ok())
                    .collect();
                for entry in fs::read_dir(&align_dir)?.flatten() {
                    let path = entry.path();
                    if !path.is_file() {
                        continue;
                    }
                    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                        continue;
                    };
                    if !name.ends_with(".words.json") {
                        continue;
                    }
                    let canon_path = fs::canonicalize(&path).unwrap_or(path.clone());
                    if !canon_sidecars.contains(&canon_path) && fs::remove_file(&path).is_ok() {
                        stats.removed_sidecars += 1;
                    }
                }
            }
        }

        Ok(stats)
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
    fn test_default_project_tts_dir_and_os_fallback() {
        let dir = default_tts_cache_dir();
        assert!(dir.ends_with("j2v/tts"), "expected .../j2v/tts, got {}", dir.display());
        assert!(dir.is_absolute(), "OS cache dir must be absolute: {}", dir.display());

        let proj_dir = default_project_tts_dir(Path::new("my-video"));
        assert_eq!(proj_dir, PathBuf::from("my-video/assets/tts"));
        let dot_dir = default_project_tts_dir(Path::new(""));
        assert_eq!(dot_dir, PathBuf::from("./assets/tts"));
    }

    #[test]
    fn test_node_id_filename_and_rename_hash_reuse() {
        let tmp = std::env::temp_dir().join(format!("j2v_test_tts_rename_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let cache_dir = tmp.join("assets").join("tts");
        let cache = TtsCache::new(&cache_dir);
        let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        let data = b"RIFFmockwavdata";

        let written = cache
            .write_for_node(Some("vo-old"), key, data)
            .expect("write_for_node");
        assert_eq!(
            written.file_name().and_then(|n| n.to_str()),
            Some("vo-old-hash_0123456789abcdef.wav")
        );

        // Node renamed to `vo-new` with unchanged text/params still hits via hash suffix.
        let hit = cache
            .resolve_existing_path(Some("vo-new"), key)
            .expect("hash hit after node.id rename");
        assert_eq!(hit, written);

        let materialized = cache
            .ensure_node_path(&hit, Some("vo-new"), key)
            .expect("materialize new name");
        assert_eq!(
            materialized.file_name().and_then(|n| n.to_str()),
            Some("vo-new-hash_0123456789abcdef.wav")
        );
        assert_eq!(fs::read(&materialized).unwrap(), data);

        // Pruning removes old `vo-old-hash_...` and `preview-hash_...`, keeps active `vo-new`
        // and user-placed unmanaged `.wav`.
        cache
            .write_for_node(Some("preview"), key, data)
            .expect("preview wav");
        let user_wav = cache_dir.join("manual-recording.wav");
        fs::write(&user_wav, b"manual").expect("manual wav");

        let mut keep = HashSet::new();
        keep.insert(materialized.clone());
        let stats = cache
            .prune_unused(&tmp, &keep, None)
            .expect("prune succeeds");
        assert_eq!(stats.removed_wavs, 2);
        assert!(materialized.exists());
        assert!(user_wav.exists(), "unmanaged user file must never be deleted");
        assert!(!written.exists());

        // Refuses to prune caches outside `project_base_dir`.
        let other_root = tmp.join("unrelated-project");
        fs::create_dir_all(&other_root).expect("other root");
        let external_stats = cache
            .prune_unused(&other_root, &HashSet::new(), None)
            .expect("prune outside root is no-op");
        assert_eq!(external_stats.removed_wavs, 0);
        assert!(materialized.exists());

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

    #[test]
    fn short_cache_hash_handles_non_ascii_without_panic() {
        let devanagari = "नमस्ते_विश्व_हिंदी_परीक्षण";
        let short_dev = short_cache_hash(devanagari);
        assert_eq!(short_dev.chars().count(), TTS_SHORT_HASH_LEN);

        // Multi-byte boundary across byte index 16 (each emoji is 4 bytes).
        let emojis = "🦀".repeat(20);
        let short_emoji = short_cache_hash(&emojis);
        assert_eq!(short_emoji.chars().count(), TTS_SHORT_HASH_LEN);

        let short_padded = short_cache_hash("  ééééé  ");
        assert_eq!(short_padded, "ééééé");
    }

    #[test]
    fn atomic_writes_overwrite_and_leave_no_temp_files() {
        let tmp = std::env::temp_dir().join(format!("j2v_test_tts_atomic_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let cache = TtsCache::new(&tmp);
        let key = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

        let path1 = cache
            .write_for_node(Some("vo-old"), key, b"first-bytes")
            .expect("first write");
        let path1_overwrite = cache
            .write_for_node(Some("vo-old"), key, b"second-bytes")
            .expect("overwrite");
        assert_eq!(path1, path1_overwrite);
        assert_eq!(fs::read(&path1).unwrap(), b"second-bytes");

        let path2 = cache
            .ensure_node_path(&path1, Some("vo-new"), key)
            .expect("ensure_node_path");
        assert_eq!(fs::read(&path2).unwrap(), b"second-bytes");

        let entries: Vec<String> = fs::read_dir(&tmp)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        assert!(
            !entries.iter().any(|n| n.ends_with(".tmp")),
            "no leftover temp files expected: {:?}",
            entries
        );

        let _ = fs::remove_dir_all(&tmp);
    }
}
