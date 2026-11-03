use std::env;
use std::time::Duration;

use super::types::{TtsError, TtsLanguage, TtsProvider, TtsRequest, TtsVoice, TtsVoiceFilter};

pub struct SupertonicTtsProvider {
    pub endpoint: String,
    pub timeout: Duration,
}

impl SupertonicTtsProvider {
    pub fn new(endpoint: Option<String>, timeout_ms: Option<u64>) -> Self {
        let ep = env::var("SUPERTONIC_ENDPOINT")
            .ok()
            .or_else(|| env::var("SUPERTONIC_BASE_URL").ok())
            .filter(|s| !s.trim().is_empty())
            .or(endpoint)
            .unwrap_or_else(|| "http://127.0.0.1:7788/v1/tts".to_string());

        let env_timeout = env::var("SUPERTONIC_TIMEOUT")
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok());
        let timeout = Duration::from_millis(
            env_timeout
                .or(timeout_ms)
                .unwrap_or(120_000),
        );

        Self {
            endpoint: ep,
            timeout,
        }
    }

    pub fn catalog_languages() -> Vec<TtsLanguage> {
        vec![
            TtsLanguage { code: "en".to_string(), name: "English".to_string(), native_name: Some("English".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "ko".to_string(), name: "Korean".to_string(), native_name: Some("한국어".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "ja".to_string(), name: "Japanese".to_string(), native_name: Some("日本語".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "ar".to_string(), name: "Arabic".to_string(), native_name: Some("العربية".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "bg".to_string(), name: "Bulgarian".to_string(), native_name: Some("Български".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "cs".to_string(), name: "Czech".to_string(), native_name: Some("Čeština".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "da".to_string(), name: "Danish".to_string(), native_name: Some("Dansk".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "de".to_string(), name: "German".to_string(), native_name: Some("Deutsch".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "el".to_string(), name: "Greek".to_string(), native_name: Some("Ελληνικά".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "es".to_string(), name: "Spanish".to_string(), native_name: Some("Español".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "et".to_string(), name: "Estonian".to_string(), native_name: Some("Eesti".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "fi".to_string(), name: "Finnish".to_string(), native_name: Some("Suomi".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "fr".to_string(), name: "French".to_string(), native_name: Some("Français".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "hi".to_string(), name: "Hindi".to_string(), native_name: Some("हिन्दी".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "hr".to_string(), name: "Croatian".to_string(), native_name: Some("Hrvatski".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "hu".to_string(), name: "Hungarian".to_string(), native_name: Some("Magyar".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "id".to_string(), name: "Indonesian".to_string(), native_name: Some("Bahasa Indonesia".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "it".to_string(), name: "Italian".to_string(), native_name: Some("Italiano".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "lt".to_string(), name: "Lithuanian".to_string(), native_name: Some("Lietuvių".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "lv".to_string(), name: "Latvian".to_string(), native_name: Some("Latviešu".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "nl".to_string(), name: "Dutch".to_string(), native_name: Some("Nederlands".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "pl".to_string(), name: "Polish".to_string(), native_name: Some("Polski".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "pt".to_string(), name: "Portuguese".to_string(), native_name: Some("Português".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "ro".to_string(), name: "Romanian".to_string(), native_name: Some("Română".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "ru".to_string(), name: "Russian".to_string(), native_name: Some("Русский".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "sk".to_string(), name: "Slovak".to_string(), native_name: Some("Slovenčina".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "sl".to_string(), name: "Slovenian".to_string(), native_name: Some("Slovenščina".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "sv".to_string(), name: "Swedish".to_string(), native_name: Some("Svenska".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "tr".to_string(), name: "Turkish".to_string(), native_name: Some("Türkçe".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "uk".to_string(), name: "Ukrainian".to_string(), native_name: Some("Українська".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "vi".to_string(), name: "Vietnamese".to_string(), native_name: Some("Tiếng Việt".to_string()), service: "supertonic".to_string() },
            TtsLanguage { code: "na".to_string(), name: "Unknown / Fallback".to_string(), native_name: None, service: "supertonic".to_string() },
        ]
    }

    pub fn catalog_voices() -> Vec<TtsVoice> {
        let all_langs = vec!["*".to_string()];

        vec![
            // Male voices
            TtsVoice {
                id: "M1".to_string(),
                name: "M1".to_string(),
                gender: "male".to_string(),
                description: "Lively, upbeat male voice with confident energy and clear tone.".to_string(),
                use_cases: "Promotional videos, upbeat explainers, general narration, casual announcements.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "M2".to_string(),
                name: "M2".to_string(),
                gender: "male".to_string(),
                description: "Deep, robust male voice; calm, composed, and serious with grounded presence.".to_string(),
                use_cases: "Corporate content, serious announcements, documentaries, formal guidance.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "M3".to_string(),
                name: "M3".to_string(),
                gender: "male".to_string(),
                description: "Polished, authoritative male voice; confident and trustworthy.".to_string(),
                use_cases: "Business presentations, leadership messages, investor briefings, high-trust narration.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "M4".to_string(),
                name: "M4".to_string(),
                gender: "male".to_string(),
                description: "Soft, neutral-toned male voice; gentle and approachable with a friendly quality.".to_string(),
                use_cases: "Educational content, friendly explainers, onboarding guides, youth-oriented narration.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "M5".to_string(),
                name: "M5".to_string(),
                gender: "male".to_string(),
                description: "Warm, soft-spoken male voice; calm and soothing with storytelling quality.".to_string(),
                use_cases: "Audiobooks, relaxation content, bedtime stories, reflective or emotional narration.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            // Female voices
            TtsVoice {
                id: "F1".to_string(),
                name: "F1".to_string(),
                gender: "female".to_string(),
                description: "Calm female voice with slightly low tone; steady and composed.".to_string(),
                use_cases: "Customer service, guided instructions, meditative content, professional narration.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "F2".to_string(),
                name: "F2".to_string(),
                gender: "female".to_string(),
                description: "Bright, cheerful female voice; lively, playful, and spirited.".to_string(),
                use_cases: "Youth content, playful ads, social media videos, character voices.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "F3".to_string(),
                name: "F3".to_string(),
                gender: "female".to_string(),
                description: "Clear, professional announcer-style female voice; articulate and broadcast-ready.".to_string(),
                use_cases: "Commercials, documentaries, news-style narration, formal presentations.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "F4".to_string(),
                name: "F4".to_string(),
                gender: "female".to_string(),
                description: "Crisp, confident female voice; distinct and expressive with strong delivery.".to_string(),
                use_cases: "Business explainers, training videos, pitch decks, product announcements.".to_string(),
                languages: all_langs.clone(),
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
            TtsVoice {
                id: "F5".to_string(),
                name: "F5".to_string(),
                gender: "female".to_string(),
                description: "Kind, gentle female voice; soft-spoken, calm, and naturally soothing.".to_string(),
                use_cases: "Audiobooks, supportive messages, wellness content, empathetic narration.".to_string(),
                languages: all_langs,
                model: "supertonic-3".to_string(),
                service: "supertonic".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            },
        ]
    }
}

impl TtsProvider for SupertonicTtsProvider {
    fn id(&self) -> &'static str {
        "supertonic"
    }

    fn name(&self) -> &'static str {
        "Supertonic 3"
    }

    fn list_languages(&self) -> Vec<TtsLanguage> {
        Self::catalog_languages()
    }

    fn list_voices(&self, filter: &TtsVoiceFilter) -> Vec<TtsVoice> {
        let all = Self::catalog_voices();
        all.into_iter()
            .filter(|v| {
                if let Some(g) = &filter.gender {
                    if !v.gender.eq_ignore_ascii_case(g) {
                        return false;
                    }
                }
                if let Some(m) = &filter.model {
                    if !v.model.eq_ignore_ascii_case(m) {
                        return false;
                    }
                }
                if let Some(q) = &filter.query {
                    let q_lower = q.to_lowercase();
                    let matches = v.id.to_lowercase().contains(&q_lower)
                        || v.name.to_lowercase().contains(&q_lower)
                        || v.description.to_lowercase().contains(&q_lower)
                        || v.use_cases.to_lowercase().contains(&q_lower);
                    if !matches {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    fn supports_language(&self, lang: &str) -> bool {
        let clean = lang.trim().to_lowercase();
        let base = clean.split(|c| c == '-' || c == '_').next().unwrap_or("");
        Self::catalog_languages().iter().any(|l| l.code.eq_ignore_ascii_case(base) || l.code.eq_ignore_ascii_case(&clean))
    }

    fn supports_voice(&self, voice: &str, _lang: Option<&str>) -> bool {
        let v_upper = voice.trim().to_uppercase();
        Self::catalog_voices().iter().any(|v| v.id.to_uppercase() == v_upper)
    }

    fn synthesize(&self, request: &TtsRequest) -> Result<Vec<u8>, TtsError> {
        let raw_lang = request.lang.trim().to_lowercase();
        let lang = raw_lang.split(|c| c == '-' || c == '_').next().unwrap_or("en");

        let voice = request.voice.as_deref().unwrap_or("M1");
        let speed = request.pace.clamp(0.5, 2.5);

        let payload = serde_json::json!({
            "text": request.text.trim(),
            "voice": voice,
            "lang": lang,
            "speed": speed,
            "steps": 8,
            "response_format": "wav"
        });

        let client = reqwest::blocking::Client::builder()
            .timeout(self.timeout)
            .build()?;

        let response = client
            .post(&self.endpoint)
            .header("content-type", "application/json")
            .body(serde_json::to_string(&payload)?)
            .send()?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().unwrap_or_default();
            return Err(TtsError::ProviderError {
                provider: "supertonic".to_string(),
                status: status.as_u16(),
                message: error_text,
            });
        }

        let bytes = response.bytes()?;
        Ok(bytes.to_vec())
    }
}
