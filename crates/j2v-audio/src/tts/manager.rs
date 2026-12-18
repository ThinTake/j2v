use std::collections::HashSet;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Once;

use j2v_timeline::estimate_narrator_duration;
use j2v_types::{Node, Project};

use super::cache::{resolve_tts_cache_dir, PruneStats, TtsCache};
use super::dotenv::{load_dotenv_cwd, load_dotenv_dir};
use super::registry::TtsRegistry;
use super::types::{TtsError, TtsRequest};
use crate::decode::{decode_audio_bytes, AudioCache};

static PITCH_WARN: Once = Once::new();

pub fn read_wav_duration(bytes: &[u8]) -> Option<f64> {
    let reader = hound::WavReader::new(Cursor::new(bytes)).ok()?;
    let spec = reader.spec();
    let samples = reader.duration() as f64;
    Some((samples / spec.sample_rate as f64 * 1000.0).round() / 1000.0)
}

pub fn read_wav_file_duration(path: &Path) -> Option<f64> {
    let reader = hound::WavReader::open(path).ok()?;
    let spec = reader.spec();
    let samples = reader.duration() as f64;
    Some((samples / spec.sample_rate as f64 * 1000.0).round() / 1000.0)
}

/// Measures an audio file's duration: fast WAV-header path first, then a
/// Symphonia probe that handles MP3/Opus/AAC containers. Returns `None` only
/// when the file cannot be decoded at all.
pub fn measured_audio_file_duration(path: &Path) -> Option<f64> {
    read_wav_file_duration(path)
        .or_else(|| AudioCache::new().probe_duration(&path.to_string_lossy()))
}

fn is_wav_bytes(bytes: &[u8]) -> bool {
    bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE"
}

/// Normalizes provider audio bytes for the disk cache. WAV passes through
/// untouched; MP3/Opus/etc. (ElevenLabs, OpenAI-compatible endpoints) are
/// transcoded to 32-bit float WAV at native rate via Symphonia so the cache,
/// duration measurement, and mixer all stay on the WAV path. Returns the
/// cache bytes plus the decoded duration when a transcode happened.
pub fn normalize_tts_bytes(bytes: Vec<u8>) -> (Vec<u8>, Option<f64>) {
    if is_wav_bytes(&bytes) {
        return (bytes, None);
    }
    let Ok(clip) = decode_audio_bytes(&bytes, None, "tts-response") else {
        return (bytes, None);
    };
    if clip.channels == 0 || clip.sample_rate == 0 || clip.frames.is_empty() {
        return (bytes, None);
    }
    static TRANSCODE_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let seq = TRANSCODE_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = std::env::temp_dir().join(format!(
        "j2v_tts_transcode_{}_{}.wav",
        std::process::id(),
        seq
    ));
    let spec = hound::WavSpec {
        channels: clip.channels.min(8) as u16,
        sample_rate: clip.sample_rate,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let channels = clip.channels.min(8);
    let frames = clip.frames[0].len();
    let written = (|| -> Option<()> {
        let mut writer = hound::WavWriter::create(&tmp, spec).ok()?;
        for i in 0..frames {
            for ch in 0..channels {
                let s = clip.frames.get(ch).and_then(|c| c.get(i)).copied().unwrap_or(0.0);
                writer.write_sample(s).ok()?;
            }
        }
        writer.finalize().ok()
    })();
    if written.is_none() {
        let _ = std::fs::remove_file(&tmp);
        return (bytes, None);
    }
    let out = std::fs::read(&tmp).unwrap_or(bytes);
    let _ = std::fs::remove_file(&tmp);
    let is_transcoded = is_wav_bytes(&out);
    (out, is_transcoded.then_some(clip.duration))
}

pub struct TtsManager {
    pub registry: TtsRegistry,
    pub cache: TtsCache,
    pub no_cache: bool,
    base_dir: PathBuf,
}

impl TtsManager {
    pub fn new(project: &Project, base_dir: &Path) -> Self {
        Self::with_config(project, base_dir, None)
    }

    pub fn with_config(project: &Project, base_dir: &Path, explicit_config: Option<&Path>) -> Self {
        // `.env` next to the project is the primary source; the cwd is a
        // fallback. Neither overrides variables already exported by the user.
        load_dotenv_dir(base_dir);
        load_dotenv_cwd();

        let mut app_config = j2v_types::J2vConfig::load_resolved(Some(base_dir), explicit_config);
        if let Some(proj_tts) = project.get_tts_config() {
            app_config.merge_tts(proj_tts);
        }

        let tts_config = app_config.get_tts_config();
        let registry = TtsRegistry::from_config(tts_config);

        // Env > merged config > OS cache dir (see cache::resolve_tts_cache_dir).
        let cache_dir = resolve_tts_cache_dir(
            tts_config.and_then(|c| c.cache_dir.as_deref()),
            base_dir,
        );

        let no_cache = tts_config.map(|c| c.no_cache).unwrap_or(false);
        let cache = TtsCache::new(cache_dir);

        Self {
            registry,
            cache,
            no_cache,
            base_dir: base_dir.to_path_buf(),
        }
    }

    fn resolve_audio_path(&self, src: &str) -> Option<PathBuf> {
        let trimmed = src.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("http://")
            || trimmed.starts_with("https://")
        {
            return None;
        }
        let p = Path::new(trimmed);
        if p.is_absolute() {
            if j2v_types::is_contained_path(&self.base_dir, p)
                || j2v_types::is_contained_path(self.cache.base_dir(), p)
            {
                return Some(p.to_path_buf());
            }
            return None;
        }
        // Cache paths emitted when `base_dir` is relative (e.g. `proj/assets/tts/...`)
        // already include `cache.base_dir()` as a prefix; keep them if strictly
        // contained inside the cache directory without `..` segments.
        let cache_dir = self.cache.base_dir();
        if !cache_dir.is_absolute()
            && p.starts_with(cache_dir)
            && !p.components().any(|c| matches!(c, std::path::Component::ParentDir))
            && j2v_types::is_contained_path(cache_dir, p)
        {
            return Some(p.to_path_buf());
        }
        j2v_types::join_contained(&self.base_dir, trimmed)
    }

    fn node_model(node: &Node) -> Option<String> {
        node.attrs
            .get("model")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Recursively processes all narrator nodes in a node tree.
    fn process_node(&self, node: &mut Node) -> Result<(), TtsError> {
        if node.tag == "narrator" {
            let has_src = node
                .attrs
                .get("src")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);

            if !has_src {
                let text = node
                    .attrs
                    .get("text")
                    .and_then(|v| v.as_str())
                    .or_else(|| node.content.as_deref())
                    .unwrap_or("")
                    .trim()
                    .to_string();

                if !text.is_empty() {
                    let lang = node
                        .attrs
                        .get("lang")
                        .and_then(|v| v.as_str())
                        .unwrap_or("en")
                        .to_string();

                    let voice = node
                        .attrs
                        .get("voice")
                        .and_then(|v| v.as_str())
                        .map(String::from);

                    let pace = node
                        .attrs
                        .get("pace")
                        .or_else(|| node.attrs.get("speed"))
                        .and_then(|v| v.as_f64())
                        .unwrap_or(1.0);

                    let pitch = node
                        .attrs
                        .get("pitch")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0);

                    let req = TtsRequest {
                        text: text.clone(),
                        lang: lang.clone(),
                        voice,
                        pace,
                        pitch,
                        model: Self::node_model(node),
                    };
                    let resolved = self.registry.resolve_request(&req)?;
                    if pitch != 0.0 {
                        if let Some(svc) = self.registry.get_service(&resolved.service_id) {
                            if !matches!(svc.kind, j2v_types::TtsServiceKind::Sarvam) {
                                PITCH_WARN.call_once(|| {
                                    eprintln!(
                                        "Warning: 'pitch' is only supported by sarvam models; ignoring pitch for '{}:{}'",
                                        resolved.service_id, resolved.model
                                    );
                                });
                            }
                        }
                    }

                    let cache_key = TtsCache::compute_key_for_service(
                        &resolved.service_id,
                        &resolved.model,
                        &resolved.lang,
                        Some(&resolved.voice),
                        resolved.pace,
                        resolved.pitch,
                        &resolved.text,
                        self.registry.get_service(&resolved.service_id),
                    );

                    let node_id = node.id.as_deref();
                    let audio_path: PathBuf = if !self.no_cache {
                        if let Some(existing) =
                            self.cache.resolve_existing_path(node_id, &cache_key)
                        {
                            self.cache
                                .ensure_node_path(&existing, node_id, &cache_key)?
                        } else {
                            let audio_bytes = self.registry.synthesize(&req)?;
                            let (cache_bytes, _decoded_dur) = normalize_tts_bytes(audio_bytes);
                            self.cache.write_for_node(node_id, &cache_key, &cache_bytes)?
                        }
                    } else {
                        let audio_bytes = self.registry.synthesize(&req)?;
                        let (cache_bytes, _decoded_dur) = normalize_tts_bytes(audio_bytes);
                        self.cache.write_for_node(node_id, &cache_key, &cache_bytes)?
                    };

                    // Compute duration from synthesized audio. The cache is
                    // always WAV (non-WAV responses are transcoded above), but
                    // entries written by older versions may be MP3 — probe
                    // those via Symphonia before falling back to the estimate.
                    let exact_dur = measured_audio_file_duration(&audio_path)
                        .unwrap_or_else(|| estimate_narrator_duration(&text, pace));

                    // Update node attributes
                    let path_str = audio_path.to_string_lossy().to_string();
                    node.attrs.insert("src".to_string(), serde_json::json!(path_str));
                    node.attrs.insert("_tts_duration".to_string(), serde_json::json!(exact_dur));

                    // If node has no explicit duration, set the synthesized duration
                    if node.duration.is_none() && !node.attrs.contains_key("speechDuration") {
                        node.attrs
                            .insert("speechDuration".to_string(), serde_json::json!(exact_dur));
                    }
                }
            } else if let Some(src) = node.attrs.get("src").and_then(|v| v.as_str()) {
                // If local audio src exists, measure duration if not already present.
                // Symphonia probing handles MP3/Opus as well as WAV.
                if node.duration.is_none() && !node.attrs.contains_key("speechDuration") {
                    if let Some(path) = self.resolve_audio_path(src) {
                        if let Some(dur) = measured_audio_file_duration(&path) {
                            node.attrs
                                .insert("speechDuration".to_string(), serde_json::json!(dur));
                            node.attrs.insert("_tts_duration".to_string(), serde_json::json!(dur));
                        }
                    }
                }
            }
        }

        for child in &mut node.children {
            self.process_node(child)?;
        }

        Ok(())
    }

    /// Computes the disk-cache key for a narrator node without synthesizing.
    /// Returns `None` when the node should keep estimate-based timing
    /// (pre-recorded `src`, empty text, or unresolvable model/voice).
    fn narrator_cache_key(&self, node: &Node) -> Option<String> {
        if node.tag != "narrator" {
            return None;
        }
        let has_src = node
            .attrs
            .get("src")
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if has_src {
            return None;
        }
        let text = node
            .attrs
            .get("text")
            .and_then(|v| v.as_str())
            .or_else(|| node.content.as_deref())
            .unwrap_or("")
            .trim()
            .to_string();
        if text.is_empty() {
            return None;
        }
        let lang = node
            .attrs
            .get("lang")
            .and_then(|v| v.as_str())
            .unwrap_or("en")
            .to_string();
        let voice = node
            .attrs
            .get("voice")
            .and_then(|v| v.as_str())
            .map(String::from);
        let pace = node
            .attrs
            .get("pace")
            .or_else(|| node.attrs.get("speed"))
            .and_then(|v| v.as_f64())
            .unwrap_or(1.0);
        let pitch = node
            .attrs
            .get("pitch")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);

        let req = TtsRequest {
            text,
            lang,
            voice,
            pace,
            pitch,
            model: Self::node_model(node),
        };
        let resolved = self.registry.resolve_request(&req).ok()?;
        Some(TtsCache::compute_key_for_service(
            &resolved.service_id,
            &resolved.model,
            &resolved.lang,
            Some(&resolved.voice),
            resolved.pace,
            resolved.pitch,
            &resolved.text,
            self.registry.get_service(&resolved.service_id),
        ))
    }

    fn inject_cached_node(&self, node: &mut Node) {
        if node.tag == "narrator" && !node.attrs.contains_key("_tts_duration") {
            if let Some(key) = self.narrator_cache_key(node) {
                if let Some(existing_path) =
                    self.cache.resolve_existing_path(node.id.as_deref(), &key)
                {
                    if let Some(dur) = measured_audio_file_duration(&existing_path) {
                        let audio_path = self
                            .cache
                            .ensure_node_path(&existing_path, node.id.as_deref(), &key)
                            .unwrap_or(existing_path);
                        node.attrs
                            .insert("_tts_duration".to_string(), serde_json::json!(dur));
                        let path_str = audio_path.to_string_lossy().to_string();
                        node.attrs
                            .insert("src".to_string(), serde_json::json!(path_str));
                    }
                }
            } else if let Some(src) = node.attrs.get("src").and_then(|v| v.as_str()) {
                let src = src.trim();
                if !src.is_empty() && node.duration.is_none() && !node.attrs.contains_key("speechDuration") {
                    if let Some(path) = self.resolve_audio_path(src) {
                        if let Some(dur) = measured_audio_file_duration(&path) {
                            node.attrs
                                .insert("_tts_duration".to_string(), serde_json::json!(dur));
                        }
                    }
                }
            }
        }
        for child in &mut node.children {
            self.inject_cached_node(child);
        }
    }

    /// Injects exact cached WAV durations into narrator nodes without any
    /// network synthesis. Nodes with a cache hit resolve to sample-accurate
    /// lengths; everything else keeps estimate-based timing. This lets
    /// offline commands (`duration`, `inspect`, `frame`, `strip`) agree with
    /// `render` whenever the TTS cache is warm.
    pub fn inject_cached_durations(&self, project: &mut Project) {
        for scene in &mut project.scenes {
            for node in &mut scene.nodes {
                self.inject_cached_node(node);
            }
        }
    }
    pub fn synthesize_project(&self, project: &mut Project) -> Result<usize, TtsError> {
        let mut count = 0;
        for scene in &mut project.scenes {
            for node in &mut scene.nodes {
                self.process_node(node)?;
                count += 1;
            }
        }
        Ok(count)
    }

    /// Removes unused J2V-managed TTS audio (and optional unused alignment
    /// sidecars) from project-local `assets/tts/` after a successful full
    /// render. Safely no-ops if the resolved cache dir is outside `base_dir`.
    pub fn prune_unused_for_project(
        &self,
        project: &Project,
        keep_sidecars: Option<&HashSet<PathBuf>>,
    ) -> Result<PruneStats, TtsError> {
        let mut keep_files: HashSet<PathBuf> = HashSet::new();
        if let Some(audio) = &project.audio {
            for track in audio.iter() {
                if let Some(path) = self.resolve_audio_path(&track.src) {
                    keep_files.insert(path);
                }
            }
        }

        fn collect_node(manager: &TtsManager, node: &Node, keep: &mut HashSet<PathBuf>) {
            if let Some(src) = node.attrs.get("src").and_then(|v| v.as_str()) {
                if let Some(path) = manager.resolve_audio_path(src) {
                    keep.insert(path);
                }
            }
            if node.tag == "narrator" {
                if let Some(key) = manager.narrator_cache_key(node) {
                    keep.insert(manager.cache.get_path_for_node(node.id.as_deref(), &key));
                    if let Some(existing) =
                        manager.cache.resolve_existing_path(node.id.as_deref(), &key)
                    {
                        keep.insert(existing);
                    }
                }
            }
            for child in &node.children {
                collect_node(manager, child, keep);
            }
        }

        for scene in &project.scenes {
            for node in &scene.nodes {
                collect_node(self, node, &mut keep_files);
            }
        }
        for node in &project.overlays {
            collect_node(self, node, &mut keep_files);
        }

        Ok(self.cache.prune_unused(&self.base_dir, &keep_files, keep_sidecars)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::project::TtsConfig;

    fn manager_for_config(tts: TtsConfig) -> TtsManager {
        let project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: Some(tts),
            theme: None,
            auto_sfx: None,
            scenes: vec![],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };
        TtsManager::new(&project, &std::env::temp_dir())
    }

    #[test]
    fn cache_dir_from_local_config_applies_to_manager_and_align() {
        // Regression: align sidecars previously ignored global/local config
        // cacheDir, so sidecars and WAVs could land in different caches.
        let base = std::env::temp_dir().join(format!("j2v_test_tts_cfg_{}", std::process::id()));
        let cache_path = base.join("configured-cache");
        let cfg_dir = base.join(".j2v");
        std::fs::create_dir_all(&cfg_dir).expect("create config dir");
        let json = format!(
            "{{\"tts\":{{\"cacheDir\":\"{}\"}}}}",
            cache_path.to_string_lossy().replace('\\', "/")
        );
        std::fs::write(cfg_dir.join("config.json"), json).expect("write config");

        let saved_env = std::env::var("J2V_TTS_CACHE_DIR").ok();
        std::env::remove_var("J2V_TTS_CACHE_DIR");
        let project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: None,
            theme: None,
            auto_sfx: None,
            scenes: vec![],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        };
        let manager = TtsManager::with_config(&project, &base, None);
        let align_dir = crate::align::tts_cache_dir(&project, &base);
        match saved_env {
            Some(v) => std::env::set_var("J2V_TTS_CACHE_DIR", v),
            None => std::env::remove_var("J2V_TTS_CACHE_DIR"),
        }
        assert_eq!(manager.cache.base_dir(), cache_path.as_path());
        assert_eq!(align_dir, cache_path);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn strict_model_format_is_enforced() {
        let manager = manager_for_config(j2v_types::default_tts_config());
        assert!(manager
            .registry
            .resolve_model(Some("bulbul:v4-flash"))
            .is_err());
        assert!(manager
            .registry
            .resolve_model(Some("sarvam"))
            .is_err());
        let (svc, model) = manager
            .registry
            .resolve_model(Some("sarvam:bulbul:v3"))
            .expect("strict model must resolve");
        assert_eq!(svc, "sarvam");
        assert_eq!(model, "bulbul:v3");
    }

    #[test]
    fn default_model_and_voice_fallback_chain() {
        let manager = manager_for_config(j2v_types::default_tts_config());
        // No node model -> global defaultModel; no voice -> model defaultVoice.
        let req = TtsRequest {
            text: "hello".to_string(),
            lang: "en".to_string(),
            voice: None,
            pace: 1.0,
            pitch: 0.0,
            model: None,
        };
        let resolved = manager.registry.resolve_request(&req).expect("defaults resolve");
        assert_eq!(resolved.service_id, "supertonic-local");
        assert_eq!(resolved.model, "supertonic-3");
        assert_eq!(resolved.voice, "M1");

        // Explicit voice wins over defaults.
        let req = TtsRequest {
            voice: Some("F3".to_string()),
            ..req
        };
        let resolved = manager.registry.resolve_request(&req).expect("explicit voice");
        assert_eq!(resolved.voice, "F3");
    }

    #[test]
    fn disabled_services_are_rejected() {
        let mut cfg = j2v_types::default_tts_config();
        if let Some(svc) = cfg.services.get_mut("sarvam") {
            svc.enabled = false;
        }
        let manager = manager_for_config(cfg);
        let err = manager
            .registry
            .resolve_model(Some("sarvam:bulbul:v3"))
            .expect_err("disabled service must fail");
        assert!(matches!(err, TtsError::DisabledService { .. }), "{err:?}");
        // Disabled service hidden from listings by default.
        let voices = manager.registry.list_voices(&Default::default());
        assert!(!voices.iter().any(|v| v.service == "sarvam"));
    }

    #[test]
    fn unknown_service_lists_available() {
        let manager = manager_for_config(j2v_types::default_tts_config());
        let err = manager
            .registry
            .resolve_model(Some("nope:voice-1"))
            .expect_err("unknown service must fail");
        match err {
            TtsError::UnknownService { service, .. } => assert_eq!(service, "nope"),
            other => panic!("expected UnknownService, got {other:?}"),
        }
    }

    fn write_test_wav(path: &std::path::Path, sample_rate: u32, secs: f64) {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        };
        let mut writer = hound::WavWriter::create(path, spec).expect("wav writer");
        for _ in 0..(secs * sample_rate as f64) as usize {
            writer.write_sample(0.0f32).expect("sample");
        }
        writer.finalize().expect("finalize");
    }

    #[test]
    fn non_wav_bytes_transcode_to_wav_with_duration() {
        // Genuine WAV passes through untouched with no decoded duration.
        let dir = std::env::temp_dir();
        let wav_path = dir.join("j2v_test_norm.wav");
        write_test_wav(&wav_path, 48_000, 0.5);
        let wav_bytes = std::fs::read(&wav_path).expect("read wav");
        let (same, dur) = normalize_tts_bytes(wav_bytes.clone());
        assert_eq!(same, wav_bytes);
        assert!(dur.is_none());
        let _ = std::fs::remove_file(&wav_path);

        // Garbage bytes are returned as-is so the estimate fallback applies.
        let (same, dur) = normalize_tts_bytes(b"not audio at all".to_vec());
        assert_eq!(same, b"not audio at all");
        assert!(dur.is_none());
    }

    #[test]
    fn measured_audio_file_duration_handles_wav() {
        let dir = std::env::temp_dir();
        let wav_path = dir.join("j2v_test_measure.wav");
        write_test_wav(&wav_path, 48_000, 0.25);
        let dur = measured_audio_file_duration(&wav_path).expect("wav duration");
        assert!((dur - 0.25).abs() < 0.01, "{dur}");
        let _ = std::fs::remove_file(&wav_path);
        assert!(measured_audio_file_duration(&wav_path).is_none());
    }

    #[test]
    fn local_narrator_src_duration_resolves_against_base_dir() {
        let base = std::env::temp_dir().join("j2v_test_local_narrator_src");
        let audio_dir = base.join("audio");
        std::fs::create_dir_all(&audio_dir).expect("mkdir");
        let wav_path = audio_dir.join("line1.wav");
        write_test_wav(&wav_path, 48_000, 0.75);

        let mut attrs = std::collections::HashMap::new();
        attrs.insert("src".to_string(), serde_json::json!("audio/line1.wav"));
        let mut project = Project::default();
        project.scenes.push(j2v_types::Scene {
            id: "s1".to_string(),
            duration: None,
            background: None,
            transition: None,
            beats: Vec::new(),
            nodes: vec![Node {
                tag: "narrator".to_string(),
                id: Some("vo1".to_string()),
                attrs,
                ..Default::default()
            }],
        });

        let manager = TtsManager::with_config(&project, &base, None);

        let mut p_inject = project.clone();
        manager.inject_cached_durations(&mut p_inject);
        let dur_injected = p_inject.scenes[0].nodes[0]
            .attrs
            .get("_tts_duration")
            .and_then(|v| v.as_f64())
            .expect("injected _tts_duration");
        assert!((dur_injected - 0.75).abs() < 0.02, "{dur_injected}");

        let mut p_synth = project;
        manager.synthesize_project(&mut p_synth).expect("synthesize_project");
        let dur_synth = p_synth.scenes[0].nodes[0]
            .attrs
            .get("speechDuration")
            .and_then(|v| v.as_f64())
            .expect("speechDuration");
        assert!((dur_synth - 0.75).abs() < 0.02, "{dur_synth}");

        let _ = std::fs::remove_dir_all(&base);
    }

    fn make_narrator_node(id: &str, text: &str) -> Node {
        let mut attrs = std::collections::HashMap::new();
        attrs.insert("text".to_string(), serde_json::json!(text));
        Node {
            tag: "narrator".to_string(),
            id: Some(id.to_string()),
            attrs,
            ..Default::default()
        }
    }

    fn make_project_with_narrators(nodes: Vec<Node>) -> Project {
        Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: Some(j2v_types::default_tts_config()),
            theme: None,
            auto_sfx: None,
            scenes: vec![j2v_types::Scene {
                id: "s1".to_string(),
                duration: None,
                background: None,
                transition: None,
                beats: Vec::new(),
                nodes,
            }],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
            keyframes: Default::default(),
        }
    }

    #[test]
    fn inject_cached_durations_materializes_renamed_node_path() {
        let base = std::env::temp_dir().join(format!(
            "j2v_test_inject_materialize_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let cache_dir = base.join("assets").join("tts");
        std::fs::create_dir_all(&cache_dir).expect("mkdir");

        let mut proj = make_project_with_narrators(vec![make_narrator_node("vo-new", "Hello world")]);
        let manager = TtsManager::with_config(&proj, &base, None);
        let key = manager
            .narrator_cache_key(&proj.scenes[0].nodes[0])
            .expect("cache key");

        // Pre-populate WAV under old node id.
        let old_wav = cache_dir.join("old.wav");
        write_test_wav(&old_wav, 48_000, 0.5);
        let wav_bytes = std::fs::read(&old_wav).expect("read wav");
        let _ = std::fs::remove_file(&old_wav);
        manager
            .cache
            .write_for_node(Some("vo-old"), &key, &wav_bytes)
            .expect("write old wav");

        manager.inject_cached_durations(&mut proj);

        let expected_new = manager.cache.get_path_for_node(Some("vo-new"), &key);
        assert!(
            expected_new.exists(),
            "renamed cache hit must materialize {} on disk",
            expected_new.display()
        );
        assert_eq!(
            proj.scenes[0].nodes[0].attrs.get("src").and_then(|v| v.as_str()),
            Some(expected_new.to_string_lossy().as_ref())
        );

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn prune_unused_for_project_preserves_legacy_and_renamed_on_partial_failure() {
        let base = std::env::temp_dir().join(format!(
            "j2v_test_prune_partial_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&base);
        let cache_dir = base.join("assets").join("tts");
        std::fs::create_dir_all(&cache_dir).expect("mkdir");

        let n1 = make_narrator_node("vo-legacy", "First line");
        let n2 = make_narrator_node("vo-renamed", "Second line");
        let proj = make_project_with_narrators(vec![n1, n2]);
        let manager = TtsManager::with_config(&proj, &base, None);

        let key1 = manager
            .narrator_cache_key(&proj.scenes[0].nodes[0])
            .expect("key1");
        let key2 = manager
            .narrator_cache_key(&proj.scenes[0].nodes[1])
            .expect("key2");

        // Legacy `<64hex>.wav` for vo-legacy (not yet copied to `vo-legacy-hash_...`).
        let legacy_path = cache_dir.join(format!("{}.wav", key1));
        write_test_wav(&legacy_path, 48_000, 0.2);

        // Old `<oldId>-hash_<h>.wav` for vo-renamed (synthesis failed before materializing vo-renamed).
        let old_renamed_path = manager
            .cache
            .get_path_for_node(Some("vo-old"), &key2);
        write_test_wav(&old_renamed_path, 48_000, 0.2);

        // Truly unused managed WAV that should be pruned.
        let stale_path = cache_dir.join("stale-hash_0000000000000000.wav");
        write_test_wav(&stale_path, 48_000, 0.2);

        let stats = manager
            .prune_unused_for_project(&proj, None)
            .expect("prune");
        assert_eq!(stats.removed_wavs, 1);
        assert!(legacy_path.exists(), "legacy 64-hex WAV must be kept");
        assert!(old_renamed_path.exists(), "renamed WAV fallback must be kept");
        assert!(!stale_path.exists(), "unused stale WAV must be removed");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn resolve_audio_path_blocks_traversal_cwd_fallback_and_outside_absolute() {
        let root = std::env::temp_dir().join(format!(
            "j2v_test_resolve_containment_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let base = root.join("proj");
        let audio_dir = base.join("audio");
        std::fs::create_dir_all(&audio_dir).expect("mkdir");
        let inside_wav = audio_dir.join("ok.wav");
        let outside_wav = root.join("outside.wav");
        write_test_wav(&inside_wav, 48_000, 0.1);
        write_test_wav(&outside_wav, 48_000, 0.1);

        let proj = Project::default();
        let manager = TtsManager::with_config(&proj, &base, None);

        // Traversal relative paths escaping `base_dir` are rejected.
        assert!(manager.resolve_audio_path("../outside.wav").is_none());
        assert!(manager.resolve_audio_path("audio/../../outside.wav").is_none());

        // Outside absolute path is rejected.
        assert!(manager
            .resolve_audio_path(&outside_wav.to_string_lossy())
            .is_none());

        // Contained relative and absolute paths resolve inside `base_dir`.
        assert_eq!(
            manager.resolve_audio_path("audio/ok.wav"),
            Some(base.join("audio/ok.wav"))
        );
        assert_eq!(
            manager.resolve_audio_path(&inside_wav.to_string_lossy()),
            Some(inside_wav.clone())
        );

        // Never falls back to process CWD even for a file that exists in CWD.
        assert_eq!(
            manager.resolve_audio_path("Cargo.toml"),
            Some(base.join("Cargo.toml"))
        );

        let _ = std::fs::remove_dir_all(&root);
    }
}
