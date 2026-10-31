//! Word-level narrator timing (forced alignment, pluggable).
//!
//! Sources: alignment sidecar cache → configured HTTP aligner.
//!
//! The engine ships **no** aligner weights. Users point the pipeline at
//! their own HTTP aligner (e.g. an MMS-300m container) via
//! `tts.align.endpoint` / `J2V_ALIGN_ENDPOINT`. If word-level alignment
//! is required and the aligner service is not enabled or offline,
//! an error is returned.

use thiserror::Error;

pub mod http;
pub mod service;
pub mod sidecar;

pub use http::{merge_with_transcript, HttpAligner, RawWord};
pub use service::{
    AlignOverrides, AlignReport, EffectiveAlignConfig, ensure_word_timings, inject_cached_words,
    narrator_lang, narrator_text, resolve_effective_config, tts_cache_dir,
};
pub use sidecar::{
    key_for_audio, read_sidecar, sidecar_path, write_sidecar, WordsSidecar,
    SIDECAR_VERSION,
};

#[derive(Debug, Error)]
pub enum AlignError {
    #[error("word-level alignment disabled: {0}")]
    Disabled(String),

    #[error("aligner '{provider}' failed: {reason}")]
    Provider { provider: String, reason: String },
}
