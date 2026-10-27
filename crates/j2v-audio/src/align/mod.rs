//! Word-level narrator timing (forced alignment, pluggable).
//!
//! Sources, in order: alignment sidecar cache → configured HTTP aligner →
//! deterministic proportional estimator. Every [`WordTiming`] carries
//! `estimated: bool` so downstream code (timeline resolver, frame baker,
//! captions) never cares which source produced the table.
//!
//! The engine ships **no** aligner weights. Users point the pipeline at
//! their own HTTP aligner (e.g. an MMS-300m container) via
//! `tts.align.endpoint` / `J2V_ALIGN_ENDPOINT`. A local ONNX provider is
//! reserved for the future (`provider: "local"` currently warns and falls
//! back to the estimator).

use thiserror::Error;

pub mod estimator;
pub mod http;
pub mod service;
pub mod sidecar;

pub use estimator::estimate_word_timings;
pub use http::{merge_with_transcript, HttpAligner, RawWord};
pub use service::{
    AlignOverrides, AlignReport, EffectiveAlignConfig, ensure_word_timings, inject_cached_words,
    narrator_lang, narrator_text, resolve_effective_config, tts_cache_dir,
};
pub use sidecar::{
    key_for_audio, key_for_estimate, read_sidecar, sidecar_path, write_sidecar, WordsSidecar,
    SIDECAR_VERSION,
};

#[derive(Debug, Error)]
pub enum AlignError {
    #[error("word-level alignment disabled: {0}")]
    Disabled(String),

    #[error("aligner '{provider}' failed: {reason}")]
    Provider { provider: String, reason: String },
}
