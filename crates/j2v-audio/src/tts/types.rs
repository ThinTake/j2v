use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoice {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub gender: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub use_cases: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub service: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub enabled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_pace: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_pitch: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsLanguage {
    pub code: String,
    #[serde(default)]
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_name: Option<String>,
    #[serde(default)]
    pub service: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
}

#[derive(Debug, Clone, Default)]
pub struct TtsVoiceFilter {
    pub service: Option<String>,
    pub model: Option<String>,
    pub language: Option<String>,
    pub gender: Option<String>,
    pub query: Option<String>,
    pub include_disabled: bool,
}

#[derive(Debug, Clone, Default)]
pub struct TtsLanguageFilter {
    pub query: Option<String>,
    pub include_disabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsAudioTagInfo {
    pub tag: String,
    pub syntax: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsModelTagSummary {
    pub service: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    pub kind: String,
    pub enabled: bool,
    pub supports_audio_tags: bool,
    pub audio_tag_count: usize,
    #[serde(default)]
    pub audio_tags: Vec<TtsAudioTagInfo>,
}

#[derive(Debug, Clone, Default)]
pub struct TtsAudioTagFilter {
    pub service: Option<String>,
    pub model: Option<String>,
    pub category: Option<String>,
    pub query: Option<String>,
    pub include_disabled: bool,
}

/// Raw synthesis request. `model` is the strict `"service:model"` value from
/// the narrator node (or `None` to use `tts.defaultModel`).
#[derive(Debug, Clone)]
pub struct TtsRequest {
    pub text: String,
    pub lang: String,
    pub voice: Option<String>,
    pub pace: f64,
    pub pitch: f64,
    pub model: Option<String>,
}

/// Fully resolved request after registry resolution.
#[derive(Debug, Clone)]
pub struct ResolvedTtsRequest {
    pub service_id: String,
    pub model: String,
    pub text: String,
    pub lang: String,
    pub voice: String,
    pub pace: f64,
    pub pitch: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum TtsError {
    #[error("Network error calling TTS provider: {0:#}")]
    Network(#[from] reqwest::Error),

    #[error("Provider '{provider}' error (status {status}): {message}")]
    ProviderError {
        provider: String,
        status: u16,
        message: String,
    },

    #[error("Unknown TTS service '{service}'. Available services: {available}")]
    UnknownService { service: String, available: String },

    #[error("TTS service '{service}' is disabled. Enable it with tts.services.{service}.enabled=true")]
    DisabledService { service: String },

    #[error("Unknown model '{model}' for TTS service '{service}'. Available models: {available}")]
    UnknownModel {
        service: String,
        model: String,
        available: String,
    },

    #[error("Invalid TTS model value '{value}'; expected strict 'service:model' (e.g. 'sarvam:bulbul:v4-flash'). Available: {available}")]
    InvalidModelFormat { value: String, available: String },

    #[error("No default TTS model configured. Set narrator 'model=\"service:model\"' or 'tts.defaultModel'")]
    NoDefaultModel,

    #[error("No voice resolved for '{service}:{model}'. Set narrator 'voice' or a default voice")]
    NoVoice {
        service: String,
        model: String,
    },

    #[error("Voice '{voice}' does not support language '{lang}' for '{service}:{model}")]
    UnsupportedLanguage {
        voice: String,
        lang: String,
        service: String,
        model: String,
    },

    #[error("No TTS provider available for language '{0}'")]
    NoProviderForLanguage(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("JSON serialization/deserialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid parameter: {0}")]
    InvalidParam(String),
}
