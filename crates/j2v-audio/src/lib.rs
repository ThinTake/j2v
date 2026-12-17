pub mod decode;
pub mod mix;
pub mod segments;
pub mod sfx;
pub mod tts;
pub mod align;

pub use decode::{decode_audio_bytes, AudioCache, AudioClip, AudioError};
pub use mix::{ATTRS_DOC, DEFAULT_SAMPLE_RATE, mix_segments, mix_segments_with_auto_sfx, write_stereo_f32_wav};
pub use segments::{parse_offset, AudioSegment, DuckConfig, collect_audio_segments};
pub use align::{
    ensure_word_timings, inject_cached_words, tts_cache_dir, AlignError, AlignOverrides,
    AlignReport, EffectiveAlignConfig, HttpAligner, RawWord, WordsSidecar,
};
pub use j2v_types::AlignMode;
pub use sfx::{collect_auto_sfx_events, SfxEvent};
pub use tts::{
    default_project_tts_dir, default_tts_cache_dir, load_dotenv_cwd, load_dotenv_dir,
    measured_audio_file_duration, normalize_tts_bytes, read_wav_duration,
    read_wav_file_duration, resolve_tts_cache_dir, resolve_tts_cache_dir_for_project,
    resolve_tts_cache_dir_unscoped, PruneStats, ResolvedService, TtsAudioTagFilter,
    TtsAudioTagInfo, TtsCache, TtsError, TtsLanguage, TtsLanguageFilter, TtsManager,
    TtsModelTagSummary, TtsRegistry, TtsRequest, TtsVoice, TtsVoiceFilter,
};
