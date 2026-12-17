pub mod cache;
pub mod dotenv;
pub mod drivers;
pub mod manager;
pub mod registry;
pub mod types;

pub use cache::{
    default_project_tts_dir, default_tts_cache_dir, parse_managed_wav_hash,
    resolve_tts_cache_dir, resolve_tts_cache_dir_for_project, resolve_tts_cache_dir_unscoped,
    sanitize_node_id, short_cache_hash, tts_entry_filename, PruneStats, TtsCache,
};
pub use dotenv::{load_dotenv_cwd, load_dotenv_dir};
pub use manager::{
    measured_audio_file_duration, normalize_tts_bytes, read_wav_duration, read_wav_file_duration,
    TtsManager,
};
pub use registry::{
    base_language, normalize_language_tag, ModelAudioTag, ResolvedModel, ResolvedService, TtsRegistry,
};
pub use types::{
    ResolvedTtsRequest, TtsAudioTagFilter, TtsAudioTagInfo, TtsError, TtsLanguage,
    TtsLanguageFilter, TtsModelTagSummary, TtsRequest, TtsVoice, TtsVoiceFilter,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_catalog_exposes_expected_voices() {
        let registry = TtsRegistry::from_config(None);
        let voices = registry.list_voices(&TtsVoiceFilter::default());
        assert!(!voices.is_empty());
        assert!(voices
            .iter()
            .any(|v| v.service == "sarvam" && v.id == "aparna_hi_customer"));
        assert!(voices
            .iter()
            .any(|v| v.service == "supertonic-local" && v.id == "M1"));
    }

    #[test]
    fn voices_filter_by_service_and_language() {
        let registry = TtsRegistry::from_config(None);
        let hindi = registry.list_voices(&TtsVoiceFilter {
            language: Some("hi-IN".to_string()),
            ..Default::default()
        });
        assert!(!hindi.is_empty());
        assert!(hindi.iter().any(|v| v.service == "sarvam"));

        let svc = registry.list_voices(&TtsVoiceFilter {
            service: Some("sarvam".to_string()),
            ..Default::default()
        });
        assert!(!svc.is_empty());
        assert!(svc.iter().all(|v| v.service == "sarvam"));
    }

    #[test]
    fn strict_model_resolution_and_defaults() {
        use j2v_types::TtsConfig;
        let mut cfg = TtsConfig::default();
        cfg.default_model = Some("sarvam:bulbul:v3".to_string());
        let registry = TtsRegistry::from_config(Some(&cfg));
        let (svc, model) = registry
            .resolve_model(None)
            .expect("default model resolves");
        assert_eq!((svc.as_str(), model.as_str()), ("sarvam", "bulbul:v3"));
        assert!(registry.resolve_model(Some("bare-model")).is_err());
    }

    #[test]
    fn list_languages_union() {
        let registry = TtsRegistry::from_config(None);
        let langs = registry.list_all_languages(&TtsLanguageFilter::default());
        assert!(langs.iter().any(|l| l.code == "hi-IN"));
        assert!(langs.iter().any(|l| l.code == "ko"));
    }
}
