use std::io::Cursor;
use std::path::{Path, PathBuf};

use j2v_timeline::estimate_narrator_duration;
use j2v_types::{Node, Project};

use super::cache::TtsCache;
use super::dotenv::{load_dotenv_cwd, load_dotenv_dir};
use super::routed::{normalize_language_tag, RoutedTtsService};
use super::sarvam::SarvamTtsProvider;
use super::types::{TtsError, TtsRequest};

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

pub struct TtsManager {
    pub service: RoutedTtsService,
    pub cache: TtsCache,
    pub no_cache: bool,
    /// `tts.sarvam.model` from the project, if explicitly configured.
    pub sarvam_model: Option<String>,
    /// `tts.sarvam.speaker` from the project, if explicitly configured.
    pub sarvam_speaker: Option<String>,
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
        let service = RoutedTtsService::from_config(tts_config);

        let sarvam_model = tts_config
            .and_then(|c| c.sarvam.as_ref())
            .and_then(|s| s.model.clone())
            .filter(|m| !m.trim().is_empty());
        let sarvam_speaker = tts_config
            .and_then(|c| c.sarvam.as_ref())
            .and_then(|s| s.speaker.clone())
            .filter(|s| !s.trim().is_empty());

        let cache_dir = tts_config
            .and_then(|c| c.cache_dir.as_deref())
            .map(PathBuf::from)
            .or_else(|| {
                std::env::var("J2V_TTS_CACHE_DIR")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(PathBuf::from)
            })
            .unwrap_or_else(|| base_dir.join(".j2v/cache/tts"));

        let no_cache = tts_config.map(|c| c.no_cache).unwrap_or(false);
        let cache = TtsCache::new(cache_dir);

        Self {
            service,
            cache,
            no_cache,
            sarvam_model,
            sarvam_speaker,
        }
    }

    fn is_sarvam_v3_required(lang: &str) -> bool {
        matches!(
            normalize_language_tag(lang).split('-').next().unwrap_or(""),
            "ml" | "od"
        )
    }

    fn sarvam_model_for_lang(&self, lang: &str) -> String {
        if let Some(model) = &self.sarvam_model {
            return model.clone();
        }
        if Self::is_sarvam_v3_required(lang) {
            "bulbul:v3".to_string()
        } else {
            "bulbul:v4-flash".to_string()
        }
    }

    fn validate_sarvam_voice(
        &self,
        lang: &str,
        voice: Option<&str>,
        model: &str,
    ) -> Result<(), TtsError> {
        if Self::is_sarvam_v3_required(lang) && !model.eq_ignore_ascii_case("bulbul:v3") {
            return Err(TtsError::InvalidParam(format!(
                "Sarvam model '{}' does not support '{}'; use 'bulbul:v3'",
                model, lang
            )));
        }

        let selected = voice.or(self.sarvam_speaker.as_deref());
        let Some(selected) = selected else {
            return Ok(());
        };
        let catalog = SarvamTtsProvider::catalog_voices();
        let Some(catalog_voice) = catalog
            .iter()
            .find(|v| v.id.eq_ignore_ascii_case(selected))
        else {
            // Unknown/custom voice ids are passed through to the provider.
            return Ok(());
        };

        if !catalog_voice.model.eq_ignore_ascii_case(model) {
            return Err(TtsError::InvalidParam(format!(
                "Sarvam voice '{}' belongs to model '{}', but the configured model is '{}'",
                selected, catalog_voice.model, model
            )));
        }

        let lang_norm = normalize_language_tag(lang);
        let lang_base = lang_norm.split('-').next().unwrap_or("");
        let supported = catalog_voice.languages.iter().any(|l| {
            let supported_norm = normalize_language_tag(l);
            supported_norm == lang_norm
                || supported_norm.split('-').next().unwrap_or("") == lang_base
        });
        if !supported {
            return Err(TtsError::InvalidParam(format!(
                "Sarvam voice '{}' does not support language '{}'",
                selected, lang
            )));
        }

        Ok(())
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

                    let provider_id = self.service.resolve_service_id(&lang);
                    let model = if provider_id == "sarvam" {
                        let model = self.sarvam_model_for_lang(&lang);
                        self.validate_sarvam_voice(&lang, voice.as_deref(), &model)?;
                        model
                    } else {
                        "supertonic-3".to_string()
                    };

                    // The configured Sarvam speaker is part of the selection,
                    // so include it in the cache key and request explicitly.
                    let effective_voice = if provider_id == "sarvam" {
                        voice.clone().or_else(|| self.sarvam_speaker.clone())
                    } else {
                        voice.clone()
                    };

                    let cache_key = TtsCache::compute_key(
                        provider_id,
                        &model,
                        &lang,
                        effective_voice.as_deref(),
                        pace,
                        pitch,
                        &text,
                    );

                    let audio_path: PathBuf = if !self.no_cache && self.cache.exists(&cache_key) {
                        self.cache.get_path(&cache_key)
                    } else {
                        let req = TtsRequest {
                            text: text.clone(),
                            lang: lang.clone(),
                            voice: effective_voice.clone(),
                            pace,
                            pitch,
                            model: Some(model.clone()),
                        };

                        let audio_bytes = self.service.synthesize(&req)?;
                        self.cache.write(&cache_key, &audio_bytes)?
                    };

                    // Compute duration from synthesized audio
                    let exact_dur = read_wav_file_duration(&audio_path)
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
                // If local WAV src exists, measure duration if not already present
                if node.duration.is_none() && !node.attrs.contains_key("speechDuration") {
                    let path = Path::new(src);
                    if let Some(dur) = read_wav_file_duration(path) {
                        node.attrs
                            .insert("speechDuration".to_string(), serde_json::json!(dur));
                        node.attrs.insert("_tts_duration".to_string(), serde_json::json!(dur));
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
    /// (pre-recorded `src`, empty text, or invalid provider voice).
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

        let provider_id = self.service.resolve_service_id(&lang);
        let model = if provider_id == "sarvam" {
            let model = self.sarvam_model_for_lang(&lang);
            // Invalid voice/model combos fall back to estimates; never fail.
            if self.validate_sarvam_voice(&lang, voice.as_deref(), &model).is_err() {
                return None;
            }
            model
        } else {
            "supertonic-3".to_string()
        };
        let effective_voice = if provider_id == "sarvam" {
            voice.clone().or_else(|| self.sarvam_speaker.clone())
        } else {
            voice.clone()
        };
        Some(TtsCache::compute_key(
            provider_id,
            &model,
            &lang,
            effective_voice.as_deref(),
            pace,
            pitch,
            &text,
        ))
    }

    fn inject_cached_node(&self, node: &mut Node) {
        if node.tag == "narrator" && !node.attrs.contains_key("_tts_duration") {
            if let Some(key) = self.narrator_cache_key(node) {
                if self.cache.exists(&key) {
                    let audio_path = self.cache.get_path(&key);
                    if let Some(dur) = read_wav_file_duration(&audio_path) {
                        node.attrs
                            .insert("_tts_duration".to_string(), serde_json::json!(dur));
                        let path_str = audio_path.to_string_lossy().to_string();
                        node.attrs
                            .insert("src".to_string(), serde_json::json!(path_str));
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::project::{SarvamConfig, TtsConfig};

    fn manager_with_model(model: &str) -> TtsManager {
        let project = Project {
            version: "1.0".to_string(),
            meta: Default::default(),
            variables: Default::default(),
            fonts: vec![],
            audio: None,
            outro: None,
            tts: Some(TtsConfig {
                sarvam: Some(SarvamConfig {
                    model: Some(model.to_string()),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            scenes: vec![],
            templates: Default::default(),
            styles: vec![],
            overlays: vec![],
        };
        TtsManager::new(&project, &std::env::temp_dir())
    }

    #[test]
    fn sarvam_model_honours_config_and_validates_voice_pairs() {
        let manager = manager_with_model("bulbul:v3");
        assert_eq!(manager.sarvam_model_for_lang("hi-IN"), "bulbul:v3");
        assert_eq!(manager.sarvam_model_for_lang("ml-IN"), "bulbul:v3");
        assert!(manager
            .validate_sarvam_voice("ml-IN", Some("shubh"), "bulbul:v3")
            .is_ok());
        assert!(manager
            .validate_sarvam_voice("en-IN", Some("shubh"), "bulbul:v3")
            .is_ok());
        assert!(manager
            .validate_sarvam_voice("en-IN", Some("simran_en_customer"), "bulbul:v3")
            .is_err());
        assert!(manager
            .validate_sarvam_voice("ml-IN", None, "bulbul:v4-flash")
            .is_err());
    }

    #[test]
    fn sarvam_defaults_use_v3_for_malayalam_and_odia() {
        let manager = manager_with_model("");
        // `TtsManager::new` filters empty model strings, so this is the default
        // path rather than an explicit model.
        assert_eq!(manager.sarvam_model_for_lang("ml-IN"), "bulbul:v3");
        assert_eq!(manager.sarvam_model_for_lang("od-IN"), "bulbul:v3");
        assert_eq!(manager.sarvam_model_for_lang("hi-IN"), "bulbul:v4-flash");
    }
}
