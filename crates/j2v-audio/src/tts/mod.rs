pub mod cache;
pub mod dotenv;
pub mod manager;
pub mod routed;
pub mod sarvam;
pub mod supertonic;
pub mod types;

pub use cache::TtsCache;
pub use dotenv::{load_dotenv_cwd, load_dotenv_dir};
pub use manager::{read_wav_duration, read_wav_file_duration, TtsManager};
pub use routed::{base_language, normalize_language_tag, RoutedTtsService};
pub use sarvam::SarvamTtsProvider;
pub use supertonic::SupertonicTtsProvider;
pub use types::{
    TtsError, TtsLanguage, TtsLanguageFilter, TtsProvider, TtsRequest, TtsVoice, TtsVoiceFilter,
};

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::project::TtsConfig;

    #[test]
    fn test_sarvam_voice_catalog() {
        let voices = SarvamTtsProvider::catalog_voices();
        assert!(!voices.is_empty());
        assert!(voices.iter().any(|v| v.id == "aparna_hi_customer"));
        assert!(voices.iter().any(|v| v.id == "simran_en_customer"));
        assert!(voices.iter().any(|v| v.id == "shubh"));
    }

    #[test]
    fn test_supertonic_voice_catalog() {
        let voices = SupertonicTtsProvider::catalog_voices();
        assert_eq!(voices.len(), 10);
        assert!(voices.iter().any(|v| v.id == "M1"));
        assert!(voices.iter().any(|v| v.id == "F1"));
    }

    #[test]
    fn test_routed_tts_service_smart_routing() {
        let mut cfg = TtsConfig::default();
        cfg.default_service = Some("supertonic".to_string());
        cfg.languages.insert("hi-IN".to_string(), "sarvam".to_string());

        let service = RoutedTtsService::from_config(Some(&cfg));

        // Exact match
        assert_eq!(service.resolve_service_id("hi-IN"), "sarvam");
        // Base match
        assert_eq!(service.resolve_service_id("hi"), "sarvam");
        // Default service
        assert_eq!(service.resolve_service_id("en"), "supertonic");
        assert_eq!(service.resolve_service_id("ko"), "supertonic");

        // Smart Indic default when unmapped (e.g. bn-IN -> sarvam)
        assert_eq!(service.resolve_service_id("bn-IN"), "sarvam");
    }

    #[test]
    fn test_list_voices_for_language() {
        let mut cfg = TtsConfig::default();
        cfg.default_service = Some("supertonic".to_string());
        let service = RoutedTtsService::from_config(Some(&cfg));

        // English voices (Supertonic)
        let (provider, en_voices) = service
            .list_voices_for_language("en", &TtsVoiceFilter::default())
            .expect("list english voices");
        assert_eq!(provider.id(), "supertonic");
        assert!(!en_voices.is_empty());

        // Hindi voices (Sarvam)
        let (provider, hi_voices) = service
            .list_voices_for_language("hi-IN", &TtsVoiceFilter::default())
            .expect("list hindi voices");
        assert_eq!(provider.id(), "sarvam");
        assert!(!hi_voices.is_empty());
        assert!(hi_voices.iter().any(|v| v.id == "aparna_hi_customer"));
    }
}
