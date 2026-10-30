use base64::prelude::*;
use std::env;
use std::time::Duration;

use super::types::{TtsError, TtsLanguage, TtsProvider, TtsRequest, TtsVoice, TtsVoiceFilter};

pub struct SarvamTtsProvider {
    pub api_key: Option<String>,
    pub base_url: String,
    pub default_model: String,
    pub default_speaker: Option<String>,
    pub timeout: Duration,
}

impl SarvamTtsProvider {
    pub fn new(
        api_key: Option<String>,
        base_url: Option<String>,
        default_model: Option<String>,
        default_speaker: Option<String>,
        timeout_ms: Option<u64>,
    ) -> Self {
        let key = env::var("SARVAM_API_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or(api_key);
        let url = env::var("SARVAM_BASE_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or(base_url)
            .unwrap_or_else(|| "https://api.sarvam.ai".to_string())
            .trim_end_matches('/')
            .to_string();
        let model = default_model.unwrap_or_else(|| "bulbul:v4-flash".to_string());
        let timeout = Duration::from_millis(timeout_ms.unwrap_or(30_000));

        Self {
            api_key: key,
            base_url: url,
            default_model: model,
            default_speaker,
            timeout,
        }
    }

    pub fn default_speaker_for_lang(&self, lang: &str, model: &str) -> String {
        if let Some(s) = &self.default_speaker {
            return s.clone();
        }

        if model.starts_with("bulbul:v3") {
            return "shubh".to_string();
        }

        let l = lang.trim().replace('_', "-").to_lowercase();
        match l.as_str() {
            "hi-in" | "hi" => "aparna_hi_customer".to_string(),
            "en-in" | "en" => "simran_en_customer".to_string(),
            "bn-in" | "bn" => "roopa_bn_conversational".to_string(),
            "gu-in" | "gu" => "bhavik_gu_conversation".to_string(),
            "kn-in" | "kn" => "chaitra_kn_conversation".to_string(),
            "mr-in" | "mr" => "ishita_mr_conversational".to_string(),
            "pa-in" | "pa" => "anand_pa_conversation".to_string(),
            "ta-in" | "ta" => "gokul_ta_narration".to_string(),
            "te-in" | "te" => "kavitha_te_conversation".to_string(),
            _ => "shubh_enhi_ads".to_string(),
        }
    }

    pub fn catalog_voices() -> Vec<TtsVoice> {
        let mut list = Vec::new();

        let v4_catalog = [
            // Hindi
            ("aparna_hi_customer", "Aparna", "female", "Customer care persona with helpful, warm, and natural delivery.", "Customer service, explainers, announcements", vec!["hi-IN", "hi"]),
            ("shubh_hi_customer", "Shubh", "male", "Customer care male voice; balanced, clear, and confident.", "Customer care, financial services, tech guides", vec!["hi-IN", "hi"]),
            ("simran_hi_recovery", "Simran", "female", "Direct, assertive female voice with clear diction.", "Collections, urgent notices, reminders", vec!["hi-IN", "hi"]),
            ("shubh_enhi_ads", "Shubh (Hinglish)", "male", "Upbeat conversational voice suited for Hinglish mixed dialogue.", "Promotional videos, social ads, startup explainers", vec!["hi-IN", "en-IN", "hi"]),
            ("simran_enhi_customer", "Simran (Hinglish)", "female", "Conversational Hinglish customer care persona.", "E-commerce, onboarding, conversational walkthroughs", vec!["hi-IN", "en-IN", "hi"]),
            // English (India)
            ("simran_en_customer", "Simran", "female", "Clear, professional, and pleasant female English voice.", "Product explainers, software demos, support guides", vec!["en-IN", "en"]),
            ("aparna_en_companion", "Aparna", "female", "Friendly, warm English voice with natural pacing.", "Lifestyle, audio guides, casual tutorials", vec!["en-IN", "en"]),
            ("simran_en_sales", "Simran (Sales)", "female", "Persuasive and dynamic English voice.", "Sales pitches, product highlights, marketing ads", vec!["en-IN", "en"]),
            ("shubh_en_recovery", "Shubh (Formal)", "male", "Authoritative, serious, and professional English voice.", "Financial reports, legal notices, compliance", vec!["en-IN", "en"]),
            ("sunny_en_social", "Sunny", "male", "Youthful, energetic English male voice.", "Social media shorts, tech updates, entertainment", vec!["en-IN", "en"]),
            // Bengali
            ("roopa_bn_conversational", "Roopa", "female", "Warm and expressive Bengali female voice.", "Educational content, audiobooks, explainers", vec!["bn-IN", "bn"]),
            ("arnab_bn_conversation", "Arnab", "male", "Clear, articulate Bengali male narrator.", "Documentaries, corporate videos, news updates", vec!["bn-IN", "bn"]),
            // Gujarati
            ("bhavik_gu_conversation", "Bhavik", "male", "Friendly, conversational Gujarati male voice.", "Business explainers, storytelling, tutorials", vec!["gu-IN", "gu"]),
            // Kannada
            ("chaitra_kn_conversation", "Chaitra", "female", "Soft, expressive Kannada female narrator.", "Educational content, announcements, stories", vec!["kn-IN", "kn"]),
            // Marathi
            ("ishita_mr_conversational", "Ishita", "female", "Articulate and pleasant Marathi female voice.", "Commercials, tutorials, presentations", vec!["mr-IN", "mr"]),
            // Punjabi
            ("anand_pa_conversation", "Anand", "male", "Lively and expressive Punjabi male voice.", "Promotional videos, cultural content, explainers", vec!["pa-IN", "pa"]),
            // Tamil
            ("gokul_ta_narration", "Gokul", "male", "Resonant, clear Tamil male voice.", "Documentaries, educational guides, announcements", vec!["ta-IN", "ta"]),
            ("aravind_ta_ads", "Aravind", "male", "Energetic Tamil male voice built for marketing.", "Product promos, advertisements, quick demos", vec!["ta-IN", "ta"]),
            // Telugu
            ("kavitha_te_conversation", "Kavitha", "female", "Melodious, natural Telugu female voice.", "Walkthroughs, e-learning, customer guidance", vec!["te-IN", "te"]),
        ];

        for (id, name, gender, desc, use_cases, langs) in v4_catalog {
            list.push(TtsVoice {
                id: id.to_string(),
                name: name.to_string(),
                gender: gender.to_string(),
                description: desc.to_string(),
                use_cases: use_cases.to_string(),
                languages: langs.into_iter().map(String::from).collect(),
                model: "bulbul:v4-flash".to_string(),
                service: "sarvam".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            });
        }

        // Bulbul v3 voices (covers ml-IN and od-IN and classic voices)
        let v3_langs = vec![
            "hi-IN".to_string(), "en-IN".to_string(), "bn-IN".to_string(),
            "gu-IN".to_string(), "kn-IN".to_string(), "ml-IN".to_string(),
            "mr-IN".to_string(), "od-IN".to_string(), "pa-IN".to_string(),
            "ta-IN".to_string(), "te-IN".to_string(),
        ];

        let v3_voices = [
            ("shubh", "Shubh (v3)", "male", "Default bulbul:v3 male voice; balanced, clear, and confident."),
            ("priya", "Priya (v3)", "female", "Default bulbul:v3 female voice; warm and articulate."),
            ("aditya", "Aditya (v3)", "male", "Energetic male voice for explainers and tutorials."),
            ("anushka", "Anushka (v3)", "female", "Polished female voice for professional presentations."),
            ("aarav", "Aarav (v3)", "male", "Conversational male voice for stories and dialogue."),
            ("sneha", "Sneha (v3)", "female", "Gentle female voice for audiobooks and e-learning."),
        ];

        for (id, name, gender, desc) in v3_voices {
            list.push(TtsVoice {
                id: id.to_string(),
                name: name.to_string(),
                gender: gender.to_string(),
                description: desc.to_string(),
                use_cases: "General narration across all 11 Indian languages (including Malayalam & Odia)".to_string(),
                languages: v3_langs.clone(),
                model: "bulbul:v3".to_string(),
                service: "sarvam".to_string(),
                default_pace: Some(1.0),
                default_pitch: Some(0.0),
            });
        }

        list
    }
}

impl TtsProvider for SarvamTtsProvider {
    fn id(&self) -> &'static str {
        "sarvam"
    }

    fn name(&self) -> &'static str {
        "Sarvam AI"
    }

    fn list_languages(&self) -> Vec<TtsLanguage> {
        vec![
            TtsLanguage { code: "hi-IN".to_string(), name: "Hindi (India)".to_string(), native_name: Some("हिन्दी".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "en-IN".to_string(), name: "English (India)".to_string(), native_name: Some("English".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "bn-IN".to_string(), name: "Bengali (India)".to_string(), native_name: Some("বাংলা".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "gu-IN".to_string(), name: "Gujarati (India)".to_string(), native_name: Some("ગુજરાતી".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "kn-IN".to_string(), name: "Kannada (India)".to_string(), native_name: Some("ಕನ್ನಡ".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "ml-IN".to_string(), name: "Malayalam (India)".to_string(), native_name: Some("മലയാളം".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "mr-IN".to_string(), name: "Marathi (India)".to_string(), native_name: Some("मराठी".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "od-IN".to_string(), name: "Odia (India)".to_string(), native_name: Some("ଓଡ଼ିଆ".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "pa-IN".to_string(), name: "Punjabi (India)".to_string(), native_name: Some("ਪੰਜਾਬੀ".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "ta-IN".to_string(), name: "Tamil (India)".to_string(), native_name: Some("தமிழ்".to_string()), service: "sarvam".to_string() },
            TtsLanguage { code: "te-IN".to_string(), name: "Telugu (India)".to_string(), native_name: Some("తెలుగు".to_string()), service: "sarvam".to_string() },
        ]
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
        let clean = lang.trim().replace('_', "-").to_lowercase();
        let base = clean.split('-').next().unwrap_or("");
        matches!(
            base,
            "hi" | "en" | "bn" | "gu" | "kn" | "ml" | "mr" | "od" | "pa" | "ta" | "te"
        )
    }

    fn supports_voice(&self, voice: &str, _lang: Option<&str>) -> bool {
        let v_lower = voice.trim().to_lowercase();
        Self::catalog_voices().iter().any(|v| v.id.to_lowercase() == v_lower)
    }

    fn synthesize(&self, request: &TtsRequest) -> Result<Vec<u8>, TtsError> {
        let api_key = self.api_key.as_deref().ok_or_else(|| {
            TtsError::ProviderError {
                provider: "sarvam".to_string(),
                status: 401,
                message: "Missing Sarvam AI API key. Set SARVAM_API_KEY environment variable or configure 'tts.sarvam.apiKey' in project.json".to_string(),
            }
        })?;

        let lang_clean = request.lang.trim().replace('_', "-");
        let lang_code = if lang_clean.contains('-') {
            lang_clean.clone()
        } else {
            format!("{}-IN", lang_clean)
        };

        // Determine model: if language is Malayalam or Odia, bulbul:v3 is required
        let model = if let Some(m) = &request.model {
            m.clone()
        } else if lang_code.eq_ignore_ascii_case("ml-IN") || lang_code.eq_ignore_ascii_case("od-IN") {
            "bulbul:v3".to_string()
        } else {
            self.default_model.clone()
        };

        let speaker = match &request.voice {
            Some(v) if !v.trim().is_empty() => v.trim().to_string(),
            _ => self.default_speaker_for_lang(&lang_code, &model),
        };

        // Parameter ranges according to docs: pitch [-0.5, 0.5], pace [0.5, 2.0]
        let pitch = request.pitch.clamp(-0.5, 0.5);
        let pace = request.pace.clamp(0.5, 2.0);

        let payload = serde_json::json!({
            "text": request.text.trim(),
            "language_code": lang_code,
            "model": model,
            "speaker": speaker,
            "pitch": pitch,
            "pace": pace,
            "loudness": 1.0,
            "speech_sample_rate": 48000,
            "enable_preprocessing": true,
        });

        let client = reqwest::blocking::Client::builder()
            .timeout(self.timeout)
            .build()?;

        let url = format!("{}/text-to-speech", self.base_url);
        let response = client
            .post(&url)
            .header("api-subscription-key", api_key)
            .header("content-type", "application/json")
            .body(serde_json::to_string(&payload)?)
            .send()?;

        let status = response.status();
        if !status.is_success() {
            let error_text = response.text().unwrap_or_default();
            return Err(TtsError::ProviderError {
                provider: "sarvam".to_string(),
                status: status.as_u16(),
                message: error_text,
            });
        }

        let text = response.text()?;
        let resp_json: serde_json::Value = serde_json::from_str(&text)?;
        let audio_b64 = resp_json
            .get("audios")
            .and_then(|a| a.as_array())
            .and_then(|arr| arr.first())
            .and_then(|v| v.as_str())
            .ok_or_else(|| TtsError::ProviderError {
                provider: "sarvam".to_string(),
                status: 200,
                message: "Response missing 'audios' base64 array".to_string(),
            })?;

        let decoded = BASE64_STANDARD.decode(audio_b64.trim())?;
        Ok(decoded)
    }
}
