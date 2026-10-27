pub mod decode;
pub mod mix;
pub mod segments;
pub mod tts;
pub mod align;

pub use decode::{AudioCache, AudioClip};
pub use mix::{ATTRS_DOC, DEFAULT_SAMPLE_RATE, mix_segments, write_stereo_f32_wav};
pub use segments::{parse_offset, AudioSegment, collect_audio_segments};
pub use align::{
    estimate_word_timings, inject_cached_words, ensure_word_timings, AlignError, AlignOverrides,
    AlignReport, EffectiveAlignConfig, HttpAligner, RawWord, WordsSidecar,
};
pub use tts::{
    load_dotenv_cwd, load_dotenv_dir, read_wav_duration, read_wav_file_duration,
    RoutedTtsService, SarvamTtsProvider, SupertonicTtsProvider, TtsCache, TtsError, TtsLanguage,
    TtsLanguageFilter, TtsManager, TtsProvider, TtsRequest, TtsVoice, TtsVoiceFilter,
};
