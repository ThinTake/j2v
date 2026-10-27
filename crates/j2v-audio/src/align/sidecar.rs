//! Sidecar cache for word timings.
//!
//! Alignment is the slowest step in the pipeline (network round-trip or ONNX
//! inference), so every result is persisted next to the TTS cache and reused
//! by `render`, `frame`, `strip`, `duration`, and `inspect`. The key binds
//! the exact inputs, so a cache hit is always consistent with a fresh run:
//!
//! - aligner path: `sha256("j2v-words-v1" ‖ aligner_id ‖ lang ‖ text ‖ audio_bytes)`
//! - estimator path (no audio on disk, offline commands): `sha256("j2v-words-v1" ‖ "estimate" ‖ lang ‖ text ‖ duration_ms)`
//!
//! Sidecars store **raw source-audio** word times; the narrator
//! `offset`/`playbackRate` transform is applied at injection from the node's
//! current attrs, so retiming a narrator never invalidates its sidecar.

use std::path::{Path, PathBuf};

use j2v_types::WordTiming;
use sha2::{Digest, Sha256};
use serde::{Deserialize, Serialize};

pub const SIDECAR_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordsSidecar {
    pub version: u32,
    pub aligner: String,
    pub lang: String,
    pub text: String,
    pub words: Vec<WordTiming>,
}

fn hash_hex(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for p in parts {
        hasher.update(p);
        hasher.update(b"\x00");
    }
    format!("{:x}", hasher.finalize())
}

/// Cache key for aligner-produced timings (audio bytes identify the take).
pub fn key_for_audio(aligner_id: &str, lang: &str, text: &str, audio: &[u8]) -> String {
    hash_hex(&[
        b"j2v-words-v1",
        aligner_id.as_bytes(),
        lang.as_bytes(),
        text.as_bytes(),
        audio,
    ])
}

/// Cache key for estimator timings (no audio file available).
pub fn key_for_estimate(lang: &str, text: &str, duration: f64) -> String {
    let ms = (duration.max(0.0) * 1000.0).round() as i64;
    hash_hex(&[
        b"j2v-words-v1",
        b"estimate",
        lang.as_bytes(),
        text.as_bytes(),
        ms.to_string().as_bytes(),
    ])
}

/// `<tts-cache-dir>/align/<key>.words.json`.
pub fn sidecar_path(tts_cache_dir: &Path, key: &str) -> PathBuf {
    tts_cache_dir.join("align").join(format!("{}.words.json", key))
}

/// Loads a sidecar when it exists, parses, and matches the expected text.
/// Returns `None` on any mismatch (missing file, bad JSON, version skew,
/// or text drift) so callers transparently recompute.
pub fn read_sidecar(path: &Path, expected_text: &str) -> Option<WordsSidecar> {
    let bytes = std::fs::read(path).ok()?;
    let sc: WordsSidecar = serde_json::from_slice(&bytes).ok()?;
    if sc.version != SIDECAR_VERSION {
        return None;
    }
    if sc.text != expected_text {
        return None;
    }
    if sc.words.is_empty() && !expected_text.split_whitespace().next().is_none() {
        return None;
    }
    Some(sc)
}

pub fn write_sidecar(path: &Path, sidecar: &WordsSidecar) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(sidecar)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_words() -> Vec<WordTiming> {
        vec![WordTiming {
            text: "hi".to_string(),
            start: 0.0,
            end: 0.4,
            score: 0.9,
            estimated: false,
        }]
    }

    #[test]
    fn keys_are_stable_and_input_sensitive() {
        let audio = vec![0u8, 1, 2, 3];
        let a = key_for_audio("http:x", "en", "hello world", &audio);
        assert_eq!(a, key_for_audio("http:x", "en", "hello world", &audio));
        assert_ne!(a, key_for_audio("http:x", "en", "hello world!", &audio));
        assert_ne!(a, key_for_audio("http:y", "en", "hello world", &audio));
        assert_ne!(a, key_for_audio("http:x", "en", "hello world", &[0, 1, 2, 4]));

        let e1 = key_for_estimate("en", "hello", 2.0);
        assert_eq!(e1, key_for_estimate("en", "hello", 2.0));
        assert_ne!(e1, key_for_estimate("en", "hello", 2.5));
    }

    #[test]
    fn round_trips_and_rejects_drift() {
        let dir = std::env::temp_dir().join(format!("j2v-words-test-{}", std::process::id()));
        let path = sidecar_path(&dir, "abc123");
        let sc = WordsSidecar {
            version: SIDECAR_VERSION,
            aligner: "http:x".to_string(),
            lang: "en".to_string(),
            text: "hello world".to_string(),
            words: sample_words(),
        };
        write_sidecar(&path, &sc).unwrap();
        let back = read_sidecar(&path, "hello world").unwrap();
        assert_eq!(back.words, sample_words());
        // Text drift invalidates.
        assert!(read_sidecar(&path, "hello world!").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
