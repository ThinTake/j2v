use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoice {
    pub id: String,
    pub name: String,
    pub gender: String, // "male", "female", "neutral"
    pub description: String,
    pub use_cases: String,
    pub languages: Vec<String>,
    pub model: String,
    pub service: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_pace: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_pitch: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsLanguage {
    pub code: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_name: Option<String>,
    pub service: String,
}

#[derive(Debug, Clone, Default)]
pub struct TtsVoiceFilter {
    pub gender: Option<String>,
    pub model: Option<String>,
    pub query: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct TtsLanguageFilter {
    pub query: Option<String>,
}

#[derive(Debug, Clone)]
pub struct TtsRequest {
    pub text: String,
    pub lang: String,
    pub voice: Option<String>,
    pub pace: f64,
    pub pitch: f64,
    pub model: Option<String>,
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

pub trait TtsProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn list_languages(&self) -> Vec<TtsLanguage>;
    fn list_voices(&self, filter: &TtsVoiceFilter) -> Vec<TtsVoice>;
    fn supports_language(&self, lang: &str) -> bool;
    fn supports_voice(&self, voice: &str, lang: Option<&str>) -> bool;
    fn synthesize(&self, request: &TtsRequest) -> Result<Vec<u8>, TtsError>;
}
