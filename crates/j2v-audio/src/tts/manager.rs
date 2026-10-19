use std::io::Cursor;
use std::path::{Path, PathBuf};

use j2v_timeline::estimate_narrator_duration;
use j2v_types::{Node, Project};

use super::cache::TtsCache;
use super::routed::RoutedTtsService;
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
}

impl TtsManager {
    pub fn new(project: &Project, base_dir: &Path) -> Self {
        let tts_config = project.get_tts_config();
        let service = RoutedTtsService::from_config(tts_config);

        let cache_dir = tts_config
            .and_then(|c| c.cache_dir.as_deref())
            .map(PathBuf::from)
            .unwrap_or_else(|| base_dir.join(".j2v/cache/tts"));

        let no_cache = tts_config.map(|c| c.no_cache).unwrap_or(false);
        let cache = TtsCache::new(cache_dir);

        Self {
            service,
            cache,
            no_cache,
        }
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
                        if lang.eq_ignore_ascii_case("ml-IN") || lang.eq_ignore_ascii_case("od-IN") {
                            "bulbul:v3"
                        } else {
                            "bulbul:v4-flash"
                        }
                    } else {
                        "supertonic-3"
                    };

                    let cache_key = TtsCache::compute_key(
                        provider_id,
                        model,
                        &lang,
                        voice.as_deref(),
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
                            voice: voice.clone(),
                            pace,
                            pitch,
                            model: Some(model.to_string()),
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
                    if node.duration.is_none() && !node.attrs.contains_key("duration") {
                        node.attrs.insert("duration".to_string(), serde_json::json!(exact_dur));
                    }
                }
            } else if let Some(src) = node.attrs.get("src").and_then(|v| v.as_str()) {
                // If local WAV src exists, measure duration if not already present
                if node.duration.is_none() && !node.attrs.contains_key("duration") {
                    let path = Path::new(src);
                    if let Some(dur) = read_wav_file_duration(path) {
                        node.attrs.insert("duration".to_string(), serde_json::json!(dur));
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

    /// Pre-processes all narrator nodes in a project, synthesizing uncached speech
    /// and injecting audio paths and exact durations into nodes.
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
