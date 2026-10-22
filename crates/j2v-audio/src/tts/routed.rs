use std::collections::HashMap;

use j2v_types::project::TtsConfig;

use super::dotenv::load_dotenv_cwd;
use super::sarvam::SarvamTtsProvider;
use super::supertonic::SupertonicTtsProvider;
use super::types::{TtsError, TtsLanguage, TtsLanguageFilter, TtsProvider, TtsRequest, TtsVoice, TtsVoiceFilter};

pub struct RoutedTtsService {
    providers: HashMap<String, Box<dyn TtsProvider>>,
    language_routes: HashMap<String, String>,
    default_service: String,
}

pub fn normalize_language_tag(lang: &str) -> String {
    lang.trim().replace('_', "-").to_lowercase()
}

pub fn base_language(lang: &str) -> String {
    let norm = normalize_language_tag(lang);
    norm.split('-').next().unwrap_or("").to_string()
}

impl RoutedTtsService {
    pub fn new(default_service: impl Into<String>) -> Self {
        Self {
            providers: HashMap::new(),
            language_routes: HashMap::new(),
            default_service: default_service.into(),
        }
    }

    pub fn register_provider(&mut self, provider: Box<dyn TtsProvider>) {
        self.providers.insert(provider.id().to_lowercase(), provider);
    }

    pub fn set_route(&mut self, lang: impl Into<String>, service_id: impl Into<String>) {
        let norm = normalize_language_tag(&lang.into());
        if !norm.is_empty() {
            self.language_routes.insert(norm, service_id.into().to_lowercase());
        }
    }

    pub fn set_default_service(&mut self, service_id: impl Into<String>) {
        self.default_service = service_id.into().to_lowercase();
    }

    pub fn default_service(&self) -> &str {
        &self.default_service
    }

    pub fn from_config(config: Option<&TtsConfig>) -> Self {
        // Commands without a project directory can still pick up a `.env` from
        // the current directory. Existing process variables are authoritative.
        load_dotenv_cwd();
        let default_svc = config
            .and_then(|c| c.default_service.as_deref())
            .unwrap_or("supertonic")
            .to_string();

        let mut service = Self::new(default_svc);

        // Configure Sarvam provider
        let sarvam_cfg = config.and_then(|c| c.sarvam.as_ref());
        let sarvam_key = sarvam_cfg.and_then(|s| s.api_key.clone());
        let sarvam_url = sarvam_cfg.and_then(|s| s.base_url.clone());
        let sarvam_model = sarvam_cfg.and_then(|s| s.model.clone());
        let sarvam_speaker = sarvam_cfg.and_then(|s| s.speaker.clone());
        let sarvam_timeout = sarvam_cfg.and_then(|s| s.timeout);

        let sarvam_provider = SarvamTtsProvider::new(
            sarvam_key,
            sarvam_url,
            sarvam_model,
            sarvam_speaker,
            sarvam_timeout,
        );
        service.register_provider(Box::new(sarvam_provider));

        // Configure Supertonic provider
        let supertonic_cfg = config.and_then(|c| c.supertonic.as_ref());
        let supertonic_ep = supertonic_cfg.and_then(|s| s.endpoint.clone());
        let supertonic_timeout = supertonic_cfg.and_then(|s| s.timeout);

        let supertonic_provider = SupertonicTtsProvider::new(supertonic_ep, supertonic_timeout);
        service.register_provider(Box::new(supertonic_provider));

        // Register custom language mappings
        if let Some(cfg) = config {
            for (lang, svc) in &cfg.languages {
                service.set_route(lang, svc);
            }
        }

        service
    }

    /// Resolves the active provider ID for the given language.
    pub fn resolve_service_id(&self, lang: &str) -> &str {
        let norm = normalize_language_tag(lang);
        if let Some(svc) = self.language_routes.get(&norm) {
            return svc.as_str();
        }

        let base = base_language(lang);
        if let Some(svc) = self.language_routes.get(&base) {
            return svc.as_str();
        }

        // Smart default: If language is Indic, default to sarvam if available
        if matches!(
            base.as_str(),
            "hi" | "bn" | "gu" | "kn" | "ml" | "mr" | "od" | "pa" | "ta" | "te"
        ) && self.providers.contains_key("sarvam") {
            return "sarvam";
        }

        &self.default_service
    }

    pub fn get_provider_for_lang(&self, lang: &str) -> Option<&dyn TtsProvider> {
        let svc_id = self.resolve_service_id(lang);
        self.providers.get(svc_id).map(|b| b.as_ref())
    }

    pub fn get_provider(&self, service_id: &str) -> Option<&dyn TtsProvider> {
        self.providers.get(&service_id.to_lowercase()).map(|b| b.as_ref())
    }

    /// Lists voices for the enabled service for the given language.
    pub fn list_voices_for_language(
        &self,
        lang: &str,
        filter: &TtsVoiceFilter,
    ) -> Result<(&dyn TtsProvider, Vec<TtsVoice>), TtsError> {
        let provider = self
            .get_provider_for_lang(lang)
            .ok_or_else(|| TtsError::NoProviderForLanguage(lang.to_string()))?;

        let voices = provider.list_voices(filter);
        let norm = normalize_language_tag(lang);
        let base = base_language(lang);

        let filtered = voices
            .into_iter()
            .filter(|v| {
                if v.languages.contains(&"*".to_string()) {
                    return true;
                }
                v.languages.iter().any(|l| {
                    let l_norm = normalize_language_tag(l);
                    let l_base = base_language(l);
                    l_norm == norm || l_base == base
                })
            })
            .collect();

        Ok((provider, filtered))
    }

    /// Lists all supported languages across registered providers.
    pub fn list_all_languages(&self, filter: &TtsLanguageFilter) -> Vec<TtsLanguage> {
        let mut map: HashMap<String, TtsLanguage> = HashMap::new();

        for provider in self.providers.values() {
            for lang in provider.list_languages() {
                let key = normalize_language_tag(&lang.code);
                if !map.contains_key(&key) {
                    map.insert(key, lang);
                }
            }
        }

        let mut list: Vec<TtsLanguage> = map.into_values().collect();
        if let Some(q) = &filter.query {
            let q_lower = q.to_lowercase();
            list.retain(|l| {
                l.code.to_lowercase().contains(&q_lower)
                    || l.name.to_lowercase().contains(&q_lower)
                    || l.native_name.as_deref().unwrap_or("").to_lowercase().contains(&q_lower)
            });
        }

        list.sort_by(|a, b| a.code.cmp(&b.code));
        list
    }

    pub fn synthesize(&self, request: &TtsRequest) -> Result<Vec<u8>, TtsError> {
        let provider = self
            .get_provider_for_lang(&request.lang)
            .ok_or_else(|| TtsError::NoProviderForLanguage(request.lang.clone()))?;
        provider.synthesize(request)
    }
}
