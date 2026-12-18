use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use j2v_types::{
    extract_speech_tags, strip_speech_tags, unescape_speech_brackets, TtsConfig, TtsLanguageRef,
    TtsServiceKind,
};

use super::drivers;
use super::types::{
    ResolvedTtsRequest, TtsAudioTagFilter, TtsAudioTagInfo, TtsError, TtsLanguage,
    TtsLanguageFilter, TtsModelTagSummary, TtsRequest, TtsVoice, TtsVoiceFilter,
};

/// Remembers which unknown-voice warnings were already emitted so a shared
/// custom voice id warns once per `service:model:voice` instead of per node.
fn warned_unknown_voices() -> &'static Mutex<HashSet<String>> {
    static WARNED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    WARNED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn warn_unknown_voice_once(service_id: &str, model_name: &str, voice: &str) {
    let key = format!("{}:{}:{}", service_id, model_name, voice.to_ascii_lowercase());
    let fresh = warned_unknown_voices()
        .lock()
        .map(|mut set| set.insert(key))
        .unwrap_or(true);
    if fresh {
        eprintln!(
            "Warning: voice '{}' is not in the '{}:{}' catalog; passing it through to the provider (custom/cloned voice id?)",
            voice, service_id, model_name
        );
    }
}

fn warned_stripped_tags() -> &'static Mutex<HashSet<String>> {
    static WARNED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    WARNED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn warn_stripped_tags_once(service_id: &str, model_name: &str, tags: &[String]) {
    let key = format!("{}:{}", service_id, model_name);
    let fresh = warned_stripped_tags()
        .lock()
        .map(|mut set| set.insert(key))
        .unwrap_or(true);
    if fresh {
        let preview = tags
            .iter()
            .take(4)
            .map(|t| format!("[{}]", t))
            .collect::<Vec<_>>()
            .join(", ");
        eprintln!(
            "Warning: TTS model '{}:{}' does not declare speech audioTags support; stripping {} before synthesis",
            service_id, model_name, preview
        );
    }
}

#[derive(Debug, Clone)]
pub struct ModelAudioTag {
    pub tag: String,
    pub syntax: String,
    pub category: Option<String>,
    pub description: Option<String>,
    pub example: Option<String>,
    pub aliases: Vec<String>,
}

impl ModelAudioTag {
    pub fn matches_tag(&self, normalized: &str) -> bool {
        self.tag == normalized || self.aliases.iter().any(|a| a == normalized)
    }

    pub fn to_info(&self) -> TtsAudioTagInfo {
        TtsAudioTagInfo {
            tag: self.tag.clone(),
            syntax: self.syntax.clone(),
            category: self.category.clone(),
            description: self.description.clone(),
            example: self.example.clone(),
            aliases: self.aliases.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedModel {
    pub name: String,
    pub display_name: Option<String>,
    pub default_voice: Option<String>,
    pub languages: Vec<ModelLanguage>,
    pub voices: Vec<ModelVoice>,
    pub audio_tags: Vec<ModelAudioTag>,
}

#[derive(Debug, Clone)]
pub struct ModelLanguage {
    pub code: String,
    pub name: String,
    pub native_name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ModelVoice {
    pub id: String,
    pub name: String,
    pub gender: String,
    pub description: String,
    pub use_cases: String,
    pub languages: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct ResolvedService {
    pub id: String,
    pub kind: TtsServiceKind,
    pub display_name: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub api_key_env: Option<String>,
    pub timeout_ms: u64,
    pub default_model: Option<String>,
    /// OpenAI-compatible audio response format: "wav" | "mp3" | "pcm".
    pub response_format: String,
    /// Sample rate used when wrapping headerless `pcm` responses into WAV.
    pub pcm_sample_rate: u32,
    /// Channel count used when wrapping headerless `pcm` responses into WAV.
    pub pcm_channels: u16,
    /// Whether to forward the narrator `pace` as the `speed` request field.
    pub send_speed: bool,
    /// Whether to forward the narrator `lang` as the `lang` request field.
    pub send_language: bool,
    pub models: HashMap<String, ResolvedModel>,
    pub enabled: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TtsServiceInfo {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub enabled: bool,
}

pub struct TtsRegistry {
    services: HashMap<String, ResolvedService>,
    disabled: HashMap<String, ResolvedService>,
    default_model: Option<String>,
    default_voice: Option<String>,
}

pub fn normalize_language_tag(lang: &str) -> String {
    lang.trim().replace('_', "-").to_lowercase()
}

pub fn base_language(lang: &str) -> String {
    let norm = normalize_language_tag(lang);
    norm.split('-').next().unwrap_or("").to_string()
}

fn language_matches(entry: &str, lang: &str) -> bool {
    if entry.trim() == "*" {
        return true;
    }
    let e_norm = normalize_language_tag(entry);
    let l_norm = normalize_language_tag(lang);
    if e_norm == l_norm {
        return true;
    }
    base_language(&e_norm) == base_language(&l_norm)
}

fn expand_env(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '$' {
            if matches!(chars.peek(), Some('{')) {
                chars.next();
                let mut name = String::new();
                for ch in chars.by_ref() {
                    if ch == '}' {
                        break;
                    }
                    name.push(ch);
                }
                if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                }
            } else {
                let mut name = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_alphanumeric() || ch == '_' {
                        name.push(ch);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if name.is_empty() {
                    out.push('$');
                } else if let Ok(v) = std::env::var(&name) {
                    out.push_str(&v);
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn default_timeout(kind: TtsServiceKind) -> u64 {
    match kind {
        TtsServiceKind::Sarvam => 30_000,
        TtsServiceKind::Elevenlabs => 60_000,
        TtsServiceKind::OpenaiCompatible => 120_000,
    }
}

fn default_base_url(kind: TtsServiceKind) -> &'static str {
    match kind {
        TtsServiceKind::Sarvam => "https://api.sarvam.ai",
        TtsServiceKind::Elevenlabs => "https://api.elevenlabs.io/v1",
        TtsServiceKind::OpenaiCompatible => "",
    }
}

/// Canonicalizes a configured `responseFormat` to `"wav"`, `"mp3"`, or
/// `"pcm"`. Unknown values fall back to `"wav"` (the OpenAI default).
fn normalize_response_format(raw: Option<&str>) -> String {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("pcm") | Some("pcm16") | Some("s16le") => "pcm".to_string(),
        Some("mp3") | Some("mpeg") => "mp3".to_string(),
        _ => "wav".to_string(),
    }
}

impl TtsRegistry {
    /// Builds the registry from the merged `TtsConfig`, always layered on top
    /// of the built-in default catalog (`data/default-tts.json`). User config
    /// supplies overrides (credentials, defaults, extra services/models) and
    /// can disable services via `enabled: false` without deleting them.
    pub fn from_config(config: Option<&TtsConfig>) -> Self {
        let mut merged = j2v_types::default_tts_config();
        if let Some(c) = config {
            merged.merge_from(c);
        }

        let mut services = HashMap::new();
        let mut disabled = HashMap::new();
        for (id, def) in &merged.services {
            let mut models = HashMap::new();
            for m in &def.models {
                let languages = m
                    .languages
                    .iter()
                    .map(|l| match l {
                        TtsLanguageRef::Code(c) => ModelLanguage {
                            code: c.clone(),
                            name: c.clone(),
                            native_name: None,
                        },
                        TtsLanguageRef::Detailed(d) => ModelLanguage {
                            code: d.code.clone(),
                            name: d.name.clone().unwrap_or_else(|| d.code.clone()),
                            native_name: d.native_name.clone(),
                        },
                    })
                    .collect();
                let voices = m
                    .voices
                    .iter()
                    .map(|v| ModelVoice {
                        id: v.id.clone(),
                        name: if v.name.is_empty() { v.id.clone() } else { v.name.clone() },
                        gender: v.gender.clone(),
                        description: v.description.clone(),
                        use_cases: v.use_cases.clone(),
                        languages: v.languages.clone(),
                    })
                    .collect();
                let audio_tags = m
                    .audio_tags
                    .iter()
                    .filter_map(|t| {
                        let tag = t.tag_name();
                        if tag.is_empty() {
                            return None;
                        }
                        Some(ModelAudioTag {
                            syntax: format!("[{}]", tag),
                            tag,
                            category: t.category().map(str::to_string),
                            description: t.description().map(str::to_string),
                            example: t.example().map(str::to_string),
                            aliases: t.aliases(),
                        })
                    })
                    .collect();
                models.insert(
                    m.name.clone(),
                    ResolvedModel {
                        name: m.name.clone(),
                        display_name: m.display_name.clone(),
                        default_voice: m.default_voice.clone(),
                        languages,
                        voices,
                        audio_tags,
                    },
                );
            }

            let kind = def.effective_kind(id);
            let api_key = match def.api_key_env.as_deref() {
                Some(env) if !env.trim().is_empty() => match std::env::var(env.trim()) {
                    Ok(v) if !v.trim().is_empty() => Some(v),
                    _ => def.api_key.as_deref().map(expand_env).filter(|s| !s.trim().is_empty()),
                },
                _ => def.api_key.as_deref().map(expand_env).filter(|s| !s.trim().is_empty()),
            };
            let base_url = def
                .base_url
                .clone()
                .map(|b| expand_env(&b))
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| default_base_url(kind).to_string());

            let svc = ResolvedService {
                id: id.clone(),
                kind,
                display_name: def
                    .display_name
                    .clone()
                    .unwrap_or_else(|| id.clone()),
                base_url,
                api_key,
                api_key_env: def.api_key_env.clone(),
                timeout_ms: def.timeout_ms.unwrap_or_else(|| default_timeout(kind)),
                default_model: def.default_model.clone(),
                response_format: normalize_response_format(def.response_format.as_deref()),
                pcm_sample_rate: def.pcm_sample_rate.filter(|r| *r > 0).unwrap_or(44_100),
                pcm_channels: def.pcm_channels.filter(|c| *c > 0).unwrap_or(1),
                send_speed: def.send_speed.unwrap_or(true),
                send_language: def.send_language.unwrap_or(true),
                models,
                enabled: def.enabled,
            };
            if svc.enabled {
                services.insert(id.clone(), svc);
            } else {
                disabled.insert(id.clone(), svc);
            }
        }

        Self {
            services,
            disabled,
            default_model: merged.default_model.clone(),
            default_voice: merged.default_voice.clone(),
        }
    }

    pub fn default_model(&self) -> Option<&str> {
        self.default_model.as_deref()
    }

    pub fn default_voice(&self) -> Option<&str> {
        self.default_voice.as_deref()
    }

    pub fn service_ids(&self, include_disabled: bool) -> Vec<String> {
        let mut ids: Vec<String> = self.services.keys().cloned().collect();
        if include_disabled {
            ids.extend(self.disabled.keys().cloned());
        }
        ids.sort();
        ids
    }

    fn available_list(&self) -> String {
        let mut ids = self.service_ids(false);
        if ids.is_empty() {
            ids = self.service_ids(true);
        }
        if ids.is_empty() {
            return "(none configured)".to_string();
        }
        ids.iter()
            .map(|id| {
                let pairs = self
                    .services
                    .get(id)
                    .or_else(|| self.disabled.get(id))
                    .map(|s| {
                        let mut names: Vec<&String> = s.models.keys().collect();
                        names.sort();
                        names
                            .iter()
                            .map(|m| format!("{}:{}", id, m.as_str()))
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                pairs
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Resolves a strict `"service:model"` value (or the configured default).
    pub fn resolve_model(&self, model_opt: Option<&str>) -> Result<(String, String), TtsError> {
        let raw = match model_opt {
            Some(m) if !m.trim().is_empty() => m.trim().to_string(),
            _ => match self.default_model.as_deref() {
                Some(d) if !d.trim().is_empty() => d.trim().to_string(),
                _ => return Err(TtsError::NoDefaultModel),
            },
        };
        let (svc_id, model_name) = TtsConfig::split_model_value(&raw).ok_or_else(|| {
            TtsError::InvalidModelFormat {
                value: raw.clone(),
                available: self.available_list(),
            }
        })?;
        if let Some(svc) = self.disabled.get(&svc_id) {
            let _ = svc;
            return Err(TtsError::DisabledService { service: svc_id });
        }
        let svc = self.services.get(&svc_id).ok_or_else(|| TtsError::UnknownService {
            service: svc_id.clone(),
            available: self.available_list(),
        })?;
        if !svc.models.contains_key(&model_name) {
            let mut names: Vec<&String> = svc.models.keys().collect();
            names.sort();
            let available = names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
            return Err(TtsError::UnknownModel {
                service: svc_id,
                model: model_name,
                available: if available.is_empty() { "(no models)".to_string() } else { available },
            });
        }
        Ok((svc_id, model_name))
    }

    pub fn get_service(&self, id: &str) -> Option<&ResolvedService> {
        self.services.get(id)
    }

    pub fn get_model(&self, service_id: &str, model_name: &str) -> Option<&ResolvedModel> {
        self.services
            .get(service_id)
            .and_then(|s| s.models.get(model_name))
    }

    pub fn supports_audio_tags(&self, service_id: &str, model_name: &str) -> bool {
        self.get_model(service_id, model_name)
            .map(|m| !m.audio_tags.is_empty())
            .unwrap_or(false)
    }

    /// Prepares `raw_text` for TTS synthesis and cache keying against `(service_id, model_name)`.
    ///
    /// Returns `(effective_text, stripped_tags)`:
    /// - If the model declares `audioTags`, `[tag]` markers are preserved intact and
    ///   escaped brackets (`\[` / `\]`) are unescaped.
    /// - If the model does NOT declare `audioTags`, any `[tag]` occurrences are
    ///   stripped so the TTS model will not literally read them aloud.
    pub fn prepare_tts_text(
        &self,
        service_id: &str,
        model_name: &str,
        raw_text: &str,
    ) -> (String, Vec<String>) {
        let trimmed = raw_text.trim();
        let occs = extract_speech_tags(trimmed);
        if occs.is_empty() {
            return (unescape_speech_brackets(trimmed), Vec::new());
        }
        if self.supports_audio_tags(service_id, model_name) {
            return (unescape_speech_brackets(trimmed), Vec::new());
        }
        let stripped_tags: Vec<String> = occs.into_iter().map(|o| o.tag).collect();
        (strip_speech_tags(trimmed), stripped_tags)
    }

    /// Metadata for services backing `list_voices` results (id, display
    /// name, driver kind, enabled flag) for CLI/MCP output.
    pub fn describe_services(&self, include_disabled: bool) -> Vec<TtsServiceInfo> {
        let mut infos: Vec<TtsServiceInfo> = self
            .services
            .values()
            .map(|s| TtsServiceInfo {
                id: s.id.clone(),
                name: s.display_name.clone(),
                kind: s.kind.as_str().to_string(),
                enabled: true,
            })
            .collect();
        if include_disabled {
            infos.extend(self.disabled.values().map(|s| TtsServiceInfo {
                id: s.id.clone(),
                name: s.display_name.clone(),
                kind: s.kind.as_str().to_string(),
                enabled: false,
            }));
        }
        infos.sort_by(|a, b| a.id.cmp(&b.id));
        infos
    }

    /// Resolves the voice for an already-resolved service+model.
    pub fn resolve_voice(
        &self,
        service_id: &str,
        model_name: &str,
        voice_opt: Option<&str>,
    ) -> Result<String, TtsError> {
        let svc = self.services.get(service_id).ok_or_else(|| TtsError::UnknownService {
            service: service_id.to_string(),
            available: self.available_list(),
        })?;
        let model = svc.models.get(model_name).ok_or_else(|| TtsError::UnknownModel {
            service: service_id.to_string(),
            model: model_name.to_string(),
            available: String::new(),
        })?;
        if let Some(v) = voice_opt {
            if !v.trim().is_empty() {
                let voice = v.trim().to_string();
                if !model.voices.iter().any(|known| known.id.eq_ignore_ascii_case(&voice)) {
                    warn_unknown_voice_once(service_id, model_name, &voice);
                }
                return Ok(voice);
            }
        }
        let is_default_model = self
            .default_model
            .as_deref()
            .and_then(TtsConfig::split_model_value)
            .map(|(d_svc, d_model)| d_svc == service_id && d_model == model_name)
            .unwrap_or(false);
        if is_default_model {
            if let Some(v) = self.default_voice.as_deref() {
                if !v.trim().is_empty() {
                    return Ok(v.trim().to_string());
                }
            }
            if let Some(v) = model.default_voice.as_deref() {
                if !v.trim().is_empty() {
                    return Ok(v.trim().to_string());
                }
            }
        } else if let Some(v) = model.default_voice.as_deref() {
            if !v.trim().is_empty() {
                return Ok(v.trim().to_string());
            }
        }
        Err(TtsError::NoVoice {
            service: service_id.to_string(),
            model: model_name.to_string(),
        })
    }

    fn validate_voice_language(
        &self,
        service_id: &str,
        model_name: &str,
        voice: &str,
        lang: &str,
    ) -> Result<(), TtsError> {
        let model = self
            .services
            .get(service_id)
            .and_then(|s| s.models.get(model_name));
        let Some(model) = model else { return Ok(()) };
        let Some(catalog_voice) = model.voices.iter().find(|v| v.id.eq_ignore_ascii_case(voice)) else {
            // Custom/cloned voice ids pass through without language checks.
            return Ok(());
        };
        if catalog_voice.languages.is_empty() {
            return Ok(());
        }
        if catalog_voice.languages.iter().any(|l| language_matches(l, lang)) {
            return Ok(());
        }
        Err(TtsError::UnsupportedLanguage {
            voice: voice.to_string(),
            lang: lang.to_string(),
            service: service_id.to_string(),
            model: model_name.to_string(),
        })
    }

    pub fn synthesize(&self, request: &TtsRequest) -> Result<Vec<u8>, TtsError> {
        let resolved = self.resolve_request(request)?;
        let svc = self.services.get(&resolved.service_id).ok_or_else(|| TtsError::UnknownService {
            service: resolved.service_id.clone(),
            available: self.available_list(),
        })?;
        if svc.base_url.trim().is_empty() {
            return Err(TtsError::InvalidParam(format!(
                "TTS service '{}' has no baseUrl configured (tts.services.{}.baseUrl)",
                resolved.service_id, resolved.service_id
            )));
        }
        match svc.kind {
            TtsServiceKind::OpenaiCompatible => drivers::synthesize_openai_compat(svc, &resolved),
            TtsServiceKind::Sarvam => drivers::synthesize_sarvam(svc, &resolved),
            TtsServiceKind::Elevenlabs => drivers::synthesize_elevenlabs(svc, &resolved),
        }
    }

    /// Resolves everything without network I/O (used by the render cache path).
    pub fn resolve_request(&self, request: &TtsRequest) -> Result<ResolvedTtsRequest, TtsError> {
        let (service_id, model_name) = self.resolve_model(request.model.as_deref())?;
        let voice = self.resolve_voice(&service_id, &model_name, request.voice.as_deref())?;
        self.validate_voice_language(&service_id, &model_name, &voice, &request.lang)?;
        let (effective_text, stripped) =
            self.prepare_tts_text(&service_id, &model_name, &request.text);
        if !stripped.is_empty() {
            warn_stripped_tags_once(&service_id, &model_name, &stripped);
        }
        Ok(ResolvedTtsRequest {
            service_id,
            model: model_name,
            text: effective_text,
            lang: request.lang.clone(),
            voice,
            pace: request.pace,
            pitch: request.pitch,
        })
    }

    pub fn list_voices(&self, filter: &TtsVoiceFilter) -> Vec<TtsVoice> {
        let mut out = Vec::new();
        let mut services: Vec<&ResolvedService> = self.services.values().collect();
        if filter.include_disabled {
            services.extend(self.disabled.values());
        }
        for svc in services {
            if let Some(f) = filter.service.as_deref() {
                if !svc.id.eq_ignore_ascii_case(f) {
                    continue;
                }
            }
            for model in svc.models.values() {
                if let Some(f) = filter.model.as_deref() {
                    if !model.name.eq_ignore_ascii_case(f) {
                        continue;
                    }
                }
                for v in &model.voices {
                    if let Some(lang) = filter.language.as_deref() {
                        if !lang.trim().is_empty()
                            && !v.languages.is_empty()
                            && !v.languages.iter().any(|l| language_matches(l, lang))
                        {
                            // Also accept model-level language match for voices
                            // with an empty language list.
                            continue;
                        }
                        if v.languages.is_empty()
                            && !model.languages.is_empty()
                            && !model
                                .languages
                                .iter()
                                .any(|l| language_matches(&l.code, lang))
                        {
                            continue;
                        }
                    }
                    if let Some(g) = filter.gender.as_deref() {
                        if !v.gender.eq_ignore_ascii_case(g) {
                            continue;
                        }
                    }
                    if let Some(q) = filter.query.as_deref() {
                        if !q.trim().is_empty() {
                            let ql = q.to_lowercase();
                            let hit = v.id.to_lowercase().contains(&ql)
                                || v.name.to_lowercase().contains(&ql)
                                || v.description.to_lowercase().contains(&ql)
                                || v.use_cases.to_lowercase().contains(&ql);
                            if !hit {
                                continue;
                            }
                        }
                    }
                    out.push(TtsVoice {
                        id: v.id.clone(),
                        name: v.name.clone(),
                        gender: v.gender.clone(),
                        description: v.description.clone(),
                        use_cases: v.use_cases.clone(),
                        languages: v.languages.clone(),
                        model: model.name.clone(),
                        service: svc.id.clone(),
                        kind: svc.kind.as_str().to_string(),
                        enabled: svc.enabled,
                        default_pace: None,
                        default_pitch: None,
                    });
                }
            }
        }
        out.sort_by(|a, b| {
            (a.service.clone(), a.model.clone(), a.id.clone())
                .cmp(&(b.service.clone(), b.model.clone(), b.id.clone()))
        });
        out
    }

    pub fn list_all_languages(&self, filter: &TtsLanguageFilter) -> Vec<TtsLanguage> {
        let mut map: BTreeMap<String, TtsLanguage> = BTreeMap::new();
        let mut services: Vec<&ResolvedService> = self.services.values().collect();
        if filter.include_disabled {
            services.extend(self.disabled.values());
        }
        // Deterministic ownership: when several services declare the same
        // language, the alphabetically first service (then model) is reported,
        // so repeated runs and docs agree. `list_voices` still shows every
        // service's voices for a language.
        services.sort_by(|a, b| a.id.cmp(&b.id));
        for svc in services {
            let mut models: Vec<&ResolvedModel> = svc.models.values().collect();
            models.sort_by(|a, b| a.name.cmp(&b.name));
            for model in models {
                for l in &model.languages {
                    let key = normalize_language_tag(&l.code);
                    map.entry(key).or_insert_with(|| TtsLanguage {
                        code: l.code.clone(),
                        name: l.name.clone(),
                        native_name: l.native_name.clone(),
                        service: svc.id.clone(),
                        model: model.name.clone(),
                    });
                }
                // Include voice-level languages not present at model level.
                for v in &model.voices {
                    for code in &v.languages {
                        if code.trim() == "*" || code.trim().is_empty() {
                            continue;
                        }
                        let key = normalize_language_tag(code);
                        map.entry(key.clone()).or_insert_with(|| TtsLanguage {
                            code: code.clone(),
                            name: key.clone(),
                            native_name: None,
                            service: svc.id.clone(),
                            model: model.name.clone(),
                        });
                    }
                }
            }
        }
        let mut list: Vec<TtsLanguage> = map.into_values().collect();
        if let Some(q) = filter.query.as_deref() {
            if !q.trim().is_empty() {
                let ql = q.to_lowercase();
                list.retain(|l| {
                    l.code.to_lowercase().contains(&ql)
                        || l.name.to_lowercase().contains(&ql)
                        || l.native_name.as_deref().unwrap_or("").to_lowercase().contains(&ql)
                });
            }
        }
        list.sort_by(|a, b| a.code.cmp(&b.code));
        list
    }

    /// Lists configured models and their declared speech audio tags.
    pub fn list_audio_tags(&self, filter: &TtsAudioTagFilter) -> Vec<TtsModelTagSummary> {
        let mut services: Vec<&ResolvedService> = self.services.values().collect();
        if filter.include_disabled {
            services.extend(self.disabled.values());
        }
        services.sort_by(|a, b| a.id.cmp(&b.id));

        let (filter_svc_from_model, filter_model_name) = match filter.model.as_deref() {
            Some(m) => {
                if let Some((s, mn)) = TtsConfig::split_model_value(m) {
                    (Some(s), Some(mn))
                } else {
                    (None, Some(m.trim().to_string()))
                }
            }
            None => (None, None),
        };
        let eff_service = filter.service.as_deref().or(filter_svc_from_model.as_deref());

        let cat_filter = filter
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        let query_filter = filter
            .query
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);

        let mut out = Vec::new();
        for svc in services {
            if let Some(f) = eff_service {
                if !svc.id.eq_ignore_ascii_case(f) {
                    continue;
                }
            }
            let mut models: Vec<&ResolvedModel> = svc.models.values().collect();
            models.sort_by(|a, b| a.name.cmp(&b.name));
            for model in models {
                if let Some(m) = filter_model_name.as_deref() {
                    if !model.name.eq_ignore_ascii_case(m) {
                        continue;
                    }
                }
                let supports_audio_tags = !model.audio_tags.is_empty();
                let mut tags: Vec<TtsAudioTagInfo> = model
                    .audio_tags
                    .iter()
                    .filter(|t| {
                        if let Some(cat) = cat_filter.as_deref() {
                            if !t
                                .category
                                .as_deref()
                                .map(|c| c.eq_ignore_ascii_case(cat))
                                .unwrap_or(false)
                            {
                                return false;
                            }
                        }
                        if let Some(q) = query_filter.as_deref() {
                            let hit = t.tag.contains(q)
                                || t.syntax.contains(q)
                                || t.category
                                    .as_deref()
                                    .map(|c| c.to_ascii_lowercase().contains(q))
                                    .unwrap_or(false)
                                || t.description
                                    .as_deref()
                                    .map(|d| d.to_ascii_lowercase().contains(q))
                                    .unwrap_or(false)
                                || t.aliases.iter().any(|a| a.contains(q));
                            if !hit {
                                return false;
                            }
                        }
                        true
                    })
                    .map(ModelAudioTag::to_info)
                    .collect();
                tags.sort_by(|a, b| a.tag.cmp(&b.tag));

                if (cat_filter.is_some() || query_filter.is_some()) && tags.is_empty() {
                    continue;
                }

                out.push(TtsModelTagSummary {
                    service: svc.id.clone(),
                    model: model.name.clone(),
                    display_name: model.display_name.clone(),
                    kind: svc.kind.as_str().to_string(),
                    enabled: svc.enabled,
                    supports_audio_tags,
                    audio_tag_count: tags.len(),
                    audio_tags: tags,
                });
            }
        }
        out
    }

    /// Summarizes model audio-tag capabilities for the `(service, model)` pairs
    /// appearing in a `list_voices` result.
    pub fn summarize_models_for_voices(
        &self,
        voices: &[TtsVoice],
        include_disabled: bool,
    ) -> Vec<TtsModelTagSummary> {
        let mut seen: HashSet<(String, String)> = HashSet::new();
        for v in voices {
            seen.insert((v.service.clone(), v.model.clone()));
        }
        let all = self.list_audio_tags(&TtsAudioTagFilter {
            include_disabled,
            ..Default::default()
        });
        all.into_iter()
            .filter(|m| seen.contains(&(m.service.clone(), m.model.clone())))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single_service_config(id: &str, svc: j2v_types::TtsServiceDefinition) -> TtsConfig {
        let mut cfg = TtsConfig::default();
        cfg.services.insert(id.to_string(), svc);
        cfg
    }

    fn blank_svc() -> j2v_types::TtsServiceDefinition {
        j2v_types::TtsServiceDefinition {
            kind: None,
            display_name: None,
            enabled: true,
            base_url: None,
            api_key: None,
            api_key_env: None,
            timeout_ms: None,
            default_model: None,
            models: Vec::new(),
            ..Default::default()
        }
    }

    #[test]
    fn single_service_config_keeps_default_catalog_and_defaults() {
        let mut svc = blank_svc();
        svc.api_key = Some("sk_test".to_string());
        let cfg = single_service_config("sarvam", svc);
        let registry = TtsRegistry::from_config(Some(&cfg));
        // Built-in services survive a single-service override (report §1.1).
        assert!(registry.get_service("supertonic-local").is_some());
        assert!(registry.get_service("sarvam").is_some());
        assert_eq!(
            registry.default_model(),
            Some("supertonic-local:supertonic-3")
        );
        assert_eq!(
            registry.get_service("sarvam").and_then(|s| s.api_key.clone()).as_deref(),
            Some("sk_test")
        );
    }

    #[test]
    fn env_interpolation_applies_to_api_key_and_base_url() {
        std::env::set_var("J2V_TEST_TTS_KEY_A", "interpolated-key");
        std::env::set_var("J2V_TEST_TTS_URL_A", "http://mock-a:9999/v1");
        let mut svc = blank_svc();
        svc.api_key = Some("${J2V_TEST_TTS_KEY_A}".to_string());
        svc.base_url = Some("$J2V_TEST_TTS_URL_A".to_string());
        let cfg = single_service_config("custom-svc", svc);
        let registry = TtsRegistry::from_config(Some(&cfg));
        let resolved = registry.get_service("custom-svc").expect("custom service present");
        assert_eq!(resolved.api_key.as_deref(), Some("interpolated-key"));
        assert_eq!(resolved.base_url.as_str(), "http://mock-a:9999/v1");
        std::env::remove_var("J2V_TEST_TTS_KEY_A");
        std::env::remove_var("J2V_TEST_TTS_URL_A");
    }

    #[test]
    fn api_key_env_takes_precedence_over_literal_key() {
        std::env::set_var("J2V_TEST_TTS_KEY_B", "from-env");
        let mut svc = blank_svc();
        svc.api_key = Some("literal-key".to_string());
        svc.api_key_env = Some("J2V_TEST_TTS_KEY_B".to_string());
        let cfg = single_service_config("custom-svc", svc);
        let registry = TtsRegistry::from_config(Some(&cfg));
        let resolved = registry.get_service("custom-svc").expect("custom service present");
        assert_eq!(resolved.api_key.as_deref(), Some("from-env"));
        std::env::remove_var("J2V_TEST_TTS_KEY_B");
    }

    #[test]
    fn malformed_default_model_reports_available_pairs() {
        let registry = TtsRegistry::from_config(None);
        let err = registry
            .resolve_model(Some("baremodel"))
            .expect_err("missing colon must fail");
        let msg = err.to_string();
        assert!(msg.contains("baremodel"), "{msg}");
        assert!(msg.contains("sarvam:bulbul:v4-flash"), "{msg}");
        assert!(msg.contains("supertonic-local:supertonic-3"), "{msg}");
    }

    #[test]
    fn response_format_defaults_and_pcm_overrides_resolve() {
        // Defaults: wav / 44.1 kHz / mono, speed and lang forwarded.
        let registry = TtsRegistry::from_config(None);
        let svc = registry.get_service("supertonic-local").expect("built-in service");
        assert_eq!(svc.response_format, "wav");
        assert_eq!(svc.pcm_sample_rate, 44_100);
        assert_eq!(svc.pcm_channels, 1);
        assert!(svc.send_speed);
        assert!(svc.send_language);

        // Explicit pcm config for a pcm-only provider (e.g. HeyGen Voice).
        let mut svc_def = blank_svc();
        svc_def.response_format = Some("PCM".to_string());
        svc_def.pcm_sample_rate = Some(44_100);
        svc_def.pcm_channels = Some(1);
        svc_def.send_speed = Some(false);
        svc_def.send_language = Some(false);
        let cfg = single_service_config("heygen", svc_def);
        let registry = TtsRegistry::from_config(Some(&cfg));
        let svc = registry.get_service("heygen").expect("heygen service");
        assert_eq!(svc.response_format, "pcm");
        assert!(!svc.send_speed);
        assert!(!svc.send_language);

        // Unknown formats fall back to wav; zero sample rate/channels to defaults.
        let mut svc_def = blank_svc();
        svc_def.response_format = Some("flac".to_string());
        svc_def.pcm_sample_rate = Some(0);
        svc_def.pcm_channels = Some(0);
        let cfg = single_service_config("odd", svc_def);
        let registry = TtsRegistry::from_config(Some(&cfg));
        let svc = registry.get_service("odd").expect("odd service");
        assert_eq!(svc.response_format, "wav");
        assert_eq!(svc.pcm_sample_rate, 44_100);
        assert_eq!(svc.pcm_channels, 1);
    }

    #[test]
    fn language_ownership_is_deterministic_across_shared_languages() {
        // Two custom services both claim "en"; the alphabetically first id wins
        // regardless of HashMap iteration order.
        let mut svc_a = blank_svc();
        svc_a.models.push(j2v_types::TtsModelDefinition {
            name: "a-model".to_string(),
            display_name: None,
            default_voice: None,
            languages: vec![j2v_types::TtsLanguageRef::Code("en".to_string())],
            voices: Vec::new(),
            audio_tags: Vec::new(),
        });
        let mut svc_b = blank_svc();
        svc_b.models.push(j2v_types::TtsModelDefinition {
            name: "b-model".to_string(),
            display_name: None,
            default_voice: None,
            languages: vec![j2v_types::TtsLanguageRef::Code("en".to_string())],
            voices: Vec::new(),
            audio_tags: Vec::new(),
        });
        for _ in 0..5 {
            let mut cfg = TtsConfig::default();
            cfg.services.insert("zzz-last".to_string(), svc_a.clone());
            cfg.services.insert("aaa-first".to_string(), svc_b.clone());
            let registry = TtsRegistry::from_config(Some(&cfg));
            let langs = registry.list_all_languages(&TtsLanguageFilter::default());
            let en = langs.iter().find(|l| l.code.eq_ignore_ascii_case("en")).expect("en present");
            assert_eq!(en.service, "aaa-first");
        }
    }

    #[test]
    fn audio_tags_discovery_and_stripping_respect_model_support() {
        let mut eleven = blank_svc();
        eleven.default_model = Some("eleven_v3".to_string());
        eleven.models.push(j2v_types::TtsModelDefinition {
            name: "eleven_v3".to_string(),
            display_name: Some("Eleven v3".to_string()),
            default_voice: Some("rachel".to_string()),
            languages: vec![j2v_types::TtsLanguageRef::Code("en".to_string())],
            voices: Vec::new(),
            audio_tags: vec![
                j2v_types::TtsAudioTagRef::Name("laugh".to_string()),
                j2v_types::TtsAudioTagRef::Detailed(j2v_types::TtsAudioTagDetail {
                    tag: "whisper".to_string(),
                    category: Some("delivery".to_string()),
                    description: Some("Soft whispered delivery".to_string()),
                    example: Some("[whisper] Keep this secret.".to_string()),
                    aliases: vec!["whispering".to_string()],
                }),
            ],
        });
        let cfg = single_service_config("eleven", eleven);
        let registry = TtsRegistry::from_config(Some(&cfg));

        assert!(registry.supports_audio_tags("eleven", "eleven_v3"));
        assert!(!registry.supports_audio_tags("supertonic-local", "supertonic-3"));

        // Supporting model preserves [tag] in effective text and cache request
        let (eff_supported, stripped_supported) =
            registry.prepare_tts_text("eleven", "eleven_v3", "[whisper] Hello [laugh] world!");
        assert_eq!(eff_supported, "[whisper] Hello [laugh] world!");
        assert!(stripped_supported.is_empty());

        // Non-supporting model strips [tag] so TTS doesn't read it aloud
        let (eff_plain, stripped_plain) = registry.prepare_tts_text(
            "supertonic-local",
            "supertonic-3",
            "[excited] Hello [laugh], world!",
        );
        assert_eq!(eff_plain, "Hello, world!");
        assert_eq!(stripped_plain, vec!["excited".to_string(), "laugh".to_string()]);

        // list_audio_tags filtering
        let all_models = registry.list_audio_tags(&TtsAudioTagFilter::default());
        assert!(all_models.iter().any(|m| m.service == "eleven" && m.supports_audio_tags));
        assert!(all_models.iter().any(|m| m.service == "supertonic-local" && !m.supports_audio_tags));

        let delivery_only = registry.list_audio_tags(&TtsAudioTagFilter {
            category: Some("delivery".to_string()),
            ..Default::default()
        });
        assert_eq!(delivery_only.len(), 1);
        assert_eq!(delivery_only[0].audio_tags.len(), 1);
        assert_eq!(delivery_only[0].audio_tags[0].tag, "whisper");
    }

    #[test]
    fn project_default_voice_overrides_model_default_voice() {
        let mut heygen = blank_svc();
        heygen.default_model = Some("h1".to_string());
        heygen.models.push(j2v_types::TtsModelDefinition {
            name: "h1".to_string(),
            display_name: None,
            default_voice: Some("nadine".to_string()),
            languages: vec![j2v_types::TtsLanguageRef::Code("en".to_string())],
            voices: vec![
                j2v_types::TtsVoiceDef {
                    id: "nadine".to_string(),
                    name: "Nadine".to_string(),
                    gender: String::new(),
                    description: String::new(),
                    use_cases: String::new(),
                    languages: vec!["en".to_string()],
                    model: String::new(),
                    service: String::new(),
                },
                j2v_types::TtsVoiceDef {
                    id: "sabrina".to_string(),
                    name: "Sabrina".to_string(),
                    gender: String::new(),
                    description: String::new(),
                    use_cases: String::new(),
                    languages: vec!["en".to_string()],
                    model: String::new(),
                    service: String::new(),
                },
            ],
            audio_tags: Vec::new(),
        });

        let mut machine_cfg = single_service_config("heygen", heygen);
        machine_cfg.default_model = Some("heygen:h1".to_string());

        // Switching defaultModel without defaultVoice uses the new model's defaultVoice.
        let reg_model_default = TtsRegistry::from_config(Some(&machine_cfg));
        let resolved_default = reg_model_default
            .resolve_request(&TtsRequest {
                text: "hello".to_string(),
                lang: "en".to_string(),
                voice: None,
                pace: 1.0,
                pitch: 0.0,
                model: None,
            })
            .expect("resolve");
        assert_eq!(resolved_default.voice, "nadine");

        // Project sets defaultModel + defaultVoice -> overrides model.defaultVoice.
        let mut proj_cfg = TtsConfig {
            default_model: Some("heygen:h1".to_string()),
            default_voice: Some("sabrina".to_string()),
            ..Default::default()
        };
        let mut merged = machine_cfg.clone();
        merged.merge_from(&proj_cfg);
        let reg_proj = TtsRegistry::from_config(Some(&merged));
        let resolved_proj = reg_proj
            .resolve_request(&TtsRequest {
                text: "hello".to_string(),
                lang: "en".to_string(),
                voice: None,
                pace: 1.0,
                pitch: 0.0,
                model: None,
            })
            .expect("resolve");
        assert_eq!(resolved_proj.voice, "sabrina");

        // Explicit narrator override to a different model still uses that model's defaultVoice.
        let resolved_other = reg_proj
            .resolve_request(&TtsRequest {
                text: "नमस्ते".to_string(),
                lang: "hi-IN".to_string(),
                voice: None,
                pace: 1.0,
                pitch: 0.0,
                model: Some("sarvam:bulbul:v4-flash".to_string()),
            })
            .expect("resolve");
        assert_eq!(resolved_other.voice, "aparna_hi_customer");

        // Project sets only defaultVoice (inheriting machine defaultModel).
        proj_cfg.default_model = None;
        let mut merged_voice_only = machine_cfg;
        merged_voice_only.merge_from(&proj_cfg);
        let reg_voice_only = TtsRegistry::from_config(Some(&merged_voice_only));
        let resolved_voice_only = reg_voice_only
            .resolve_request(&TtsRequest {
                text: "hello".to_string(),
                lang: "en".to_string(),
                voice: None,
                pace: 1.0,
                pitch: 0.0,
                model: None,
            })
            .expect("resolve");
        assert_eq!(resolved_voice_only.voice, "sabrina");
    }

    #[test]
    fn resolve_voice_does_not_leak_global_default_voice_to_other_models() {
        let mut custom = blank_svc();
        custom.models.push(j2v_types::TtsModelDefinition {
            name: "no-default".to_string(),
            display_name: None,
            default_voice: None,
            languages: vec![j2v_types::TtsLanguageRef::Code("en".to_string())],
            voices: Vec::new(),
            audio_tags: Vec::new(),
        });
        custom.models.push(j2v_types::TtsModelDefinition {
            name: "with-default".to_string(),
            display_name: None,
            default_voice: Some("model-voice".to_string()),
            languages: vec![j2v_types::TtsLanguageRef::Code("en".to_string())],
            voices: Vec::new(),
            audio_tags: Vec::new(),
        });

        // Case 1: default_model points to supertonic-local, default_voice is "M1".
        // Requesting `custom:no-default` without a voice must return NoVoice, not "M1".
        let mut cfg = single_service_config("custom", custom.clone());
        cfg.default_model = Some("supertonic-local:supertonic-3".to_string());
        cfg.default_voice = Some("M1".to_string());
        let reg = TtsRegistry::from_config(Some(&cfg));
        let err = reg
            .resolve_voice("custom", "no-default", None)
            .expect_err("non-default model without default_voice must fail");
        assert!(matches!(err, TtsError::NoVoice { .. }), "{err:?}");

        // Case 2: default_model is unset (`None`) and default_voice is "M1".
        // `is_default_model` must default to false so `custom:no-default` still fails,
        // and `custom:with-default` uses its own `model.default_voice` instead of "M1".
        let mut reg_no_default_model = TtsRegistry::from_config(Some(&cfg));
        reg_no_default_model.default_model = None;
        let err = reg_no_default_model
            .resolve_voice("custom", "no-default", None)
            .expect_err("unset default_model must not treat model as default");
        assert!(matches!(err, TtsError::NoVoice { .. }), "{err:?}");
        assert_eq!(
            reg_no_default_model
                .resolve_voice("custom", "with-default", None)
                .expect("model default_voice"),
            "model-voice"
        );
    }
}
