//! Pluggable forced-alignment over HTTP.
//!
//! The engine never bundles aligner weights (notably the CC-BY-NC-4.0
//! MMS-300m family). Instead, users run their own aligner — MMS-300m in a
//! container, a per-language XLSR model, Whisper+DTW, or a stub — exposing
//! this contract:
//!
//! ```text
//! POST {endpoint}  Content-Type: application/json
//! {
//!   "audioWavBase64": "<wav bytes as base64>",
//!   "text": "the exact narrator text",
//!   "lang": "en",
//!   "model": "optional model id hint"
//! }
//! → 200 {
//!   "words": [{ "text": "the", "start": 0.12, "end": 0.34, "score": 0.91 }],
//!   "model": "mms-300m-1130-forced-aligner-ONNX-int8"
//! }
//! ```
//!
//! Times are **source-audio seconds**. `score` is optional (defaults to 0).
//! A reference server stub lives under `examples/align-server/`.

use base64::prelude::*;

use super::AlignError;

#[derive(Debug, Clone)]
pub struct HttpAligner {
    pub endpoint: String,
    pub api_key: Option<String>,
    pub timeout_secs: u64,
    pub model_id: String,
}

/// One raw word span in source-audio seconds.
#[derive(Debug, Clone)]
pub struct RawWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub score: f32,
}

impl HttpAligner {
    /// Aligns `audio_wav` against `text`, returning raw source-audio spans in
    /// transcript order (interpolation of dropped tokens happens later, at
    /// injection, so every whitespace token stays addressable).
    pub fn align(&self, audio_wav: &[u8], text: &str, lang: &str) -> Result<Vec<RawWord>, AlignError> {
        let payload = serde_json::json!({
            "audioWavBase64": BASE64_STANDARD.encode(audio_wav),
            "text": text,
            "lang": lang,
            "model": self.model_id,
        });
        let body = serde_json::to_string(&payload).map_err(|e| AlignError::Provider {
            provider: "http".to_string(),
            reason: format!("failed to encode align request: {}", e),
        })?;

        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(self.timeout_secs.max(1)))
            .build()
            .map_err(|e| AlignError::Provider {
                provider: "http".to_string(),
                reason: format!("failed to build HTTP client: {}", e),
            })?;

        let mut req = client
            .post(&self.endpoint)
            .header("content-type", "application/json");
        if let Some(key) = self.api_key.as_deref().filter(|k| !k.is_empty()) {
            req = req.header("authorization", format!("Bearer {}", key));
        }
        let response = req.body(body).send().map_err(|e| AlignError::Provider {
            provider: "http".to_string(),
            reason: format!("POST {} failed: {}", self.endpoint, e),
        })?;

        let status = response.status();
        if !status.is_success() {
            let snippet: String = response.text().unwrap_or_default().chars().take(300).collect();
            return Err(AlignError::Provider {
                provider: "http".to_string(),
                reason: format!("POST {} returned {}: {}", self.endpoint, status, snippet),
            });
        }
        let text_body = response.text().map_err(|e| AlignError::Provider {
            provider: "http".to_string(),
            reason: format!("failed to read align response: {}", e),
        })?;
        parse_words_response(&text_body)
    }
}

fn parse_words_response(body: &str) -> Result<Vec<RawWord>, AlignError> {
    let v: serde_json::Value =
        serde_json::from_str(body).map_err(|e| AlignError::Provider {
            provider: "http".to_string(),
            reason: format!("invalid align JSON: {}", e),
        })?;
    let arr = v.get("words").and_then(|w| w.as_array()).ok_or_else(|| {
        AlignError::Provider {
            provider: "http".to_string(),
            reason: "align response missing 'words' array".to_string(),
        }
    })?;
    let mut out = Vec::with_capacity(arr.len());
    for (i, w) in arr.iter().enumerate() {
        let text = w.get("text").and_then(|t| t.as_str()).ok_or_else(|| {
            AlignError::Provider {
                provider: "http".to_string(),
                reason: format!("align word #{} missing 'text'", i),
            }
        })?;
        let num = |k: &str| {
            w.get(k)
                .and_then(|n| n.as_f64())
                .ok_or_else(|| AlignError::Provider {
                    provider: "http".to_string(),
                    reason: format!("align word '{}' missing numeric '{}'", text, k),
                })
        };
        let (start, end) = (num("start")?, num("end")?);
        if !start.is_finite() || !end.is_finite() || end < 0.0 || start < 0.0 {
            return Err(AlignError::Provider {
                provider: "http".to_string(),
                reason: format!("align word '{}' has invalid span {}..{}", text, start, end),
            });
        }
        out.push(RawWord {
            text: text.to_string(),
            start,
            end: end.max(start),
            score: w
                .get("score")
                .and_then(|s| s.as_f64())
                .unwrap_or(0.0)
                .clamp(0.0, 1.0) as f32,
        });
    }
    Ok(out)
}

/// Merges raw aligner spans (source-audio seconds) with the original
/// whitespace tokens. Aligner vocabularies drop digits/symbols/non-Latin
/// scripts; those tokens get spans interpolated between aligned neighbors
/// and are flagged `estimated` (with `score: 0`).
///
/// `duration` is the narrator's effective length (narrator-local seconds).
/// Aligned spans are clamped to `[0, duration]`; interpolation happens in the
/// same space. Callers apply the narrator `offset`/`playbackRate` transform
/// to the aligner output *before* this merge (or pass `offset = 0`,
/// `rate = 1` and pre-shifted spans).
pub fn merge_with_transcript(
    raw: &[RawWord],
    text: &str,
    duration: f64,
) -> Vec<j2v_types::WordTiming> {
    use j2v_types::WordTiming;

    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() || !duration.is_finite() || duration <= 0.0 {
        return Vec::new();
    }
    if raw.is_empty() {
        return super::estimate_word_timings(text, duration);
    }

    // Greedy monotonic walk: for each transcript token, take the next raw
    // span whose text matches (case-insensitive alphanumeric core), else
    // interpolate. This keeps duplicates (`the … the … the`) distinct and
    // ordered without any string-diff heuristics.
    let key = |t: &str| {
        t.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let raw_keys: Vec<String> = raw.iter().map(|w| key(&w.text)).collect();
    let mut aligned: Vec<Option<(f64, f64, f32)>> = vec![None; tokens.len()];
    let mut cursor = 0usize;
    for (i, tok) in tokens.iter().enumerate() {
        let k = key(tok);
        if k.is_empty() {
            continue;
        }
        if let Some(rel) = raw_keys[cursor..].iter().position(|rk| *rk == k) {
            let ri = cursor + rel;
            let w = &raw[ri];
            aligned[i] = Some((
                w.start.clamp(0.0, duration),
                w.end.clamp(0.0, duration).max(w.start.clamp(0.0, duration)),
                w.score,
            ));
            cursor = ri + 1;
        }
    }

    // Interpolate gaps (leading / interior / trailing) linearly.
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if let Some((s, e, score)) = aligned[i] {
            out.push(WordTiming {
                text: tokens[i].to_string(),
                start: round3(s),
                end: round3(e.max(s)),
                score,
                estimated: false,
            });
            i += 1;
            continue;
        }
        // Gap [i, j): bounded by neighbor spans or [0, duration].
        let mut j = i;
        while j < tokens.len() && aligned[j].is_none() {
            j += 1;
        }
        let lo = if i == 0 {
            0.0
        } else {
            aligned[i - 1].map(|(_, e, _)| e).unwrap_or(0.0)
        };
        let hi = if j < tokens.len() {
            aligned[j].map(|(s, _, _)| s).unwrap_or(duration)
        } else {
            duration
        };
        let gap_dur = (hi - lo).max(0.0);
        let n = (j - i) as f64;
        for (k, idx) in (i..j).enumerate() {
            let s = lo + gap_dur * k as f64 / n;
            let e = lo + gap_dur * (k + 1) as f64 / n;
            out.push(WordTiming {
                text: tokens[idx].to_string(),
                start: round3(s),
                end: round3(e.max(s)),
                score: 0.0,
                estimated: true,
            });
        }
        i = j;
    }
    out
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(text: &str, start: f64, end: f64) -> RawWord {
        RawWord { text: text.to_string(), start, end, score: 0.9 }
    }

    #[test]
    fn merges_duplicates_monotonically() {
        let raw_words = vec![
            raw("the", 0.0, 0.2),
            raw("cat", 0.2, 0.5),
            raw("and", 0.5, 0.7),
            raw("the", 0.7, 0.9),
            raw("dog", 0.9, 1.2),
        ];
        let out = merge_with_transcript(&raw_words, "the cat and the dog", 1.2);
        assert_eq!(out.len(), 5);
        assert!(out.iter().all(|w| !w.estimated));
        assert!((out[0].start - 0.0).abs() < 1e-9);
        assert!((out[3].start - 0.7).abs() < 1e-9);
        for pair in out.windows(2) {
            assert!(pair[0].start <= pair[1].start);
        }
    }

    #[test]
    fn interpolates_dropped_tokens() {
        // Aligner drops "2024" and "&".
        let raw_words = vec![raw("hello", 0.0, 0.5), raw("world", 1.0, 1.5)];
        let out = merge_with_transcript(&raw_words, "hello 2024 & world", 1.5);
        assert_eq!(out.len(), 4);
        assert!(!out[0].estimated);
        assert!(out[1].estimated && out[2].estimated);
        assert!(!out[3].estimated);
        assert_eq!(out[0].text, "hello");
        assert_eq!(out[1].text, "2024");
        assert!(out[1].start >= 0.5 && out[2].end <= 1.0);
    }

    #[test]
    fn falls_back_to_estimator_on_empty_raw() {
        let out = merge_with_transcript(&[], "one two", 2.0);
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|w| w.estimated));
    }

    #[test]
    fn parses_response_leniently() {
        let body = r#"{"words": [
            {"text": "hi", "start": 0, "end": 0.4},
            {"text": "there", "start": 0.4, "end": 0.9, "score": 0.7}
        ], "model": "x"}"#;
        let words = parse_words_response(body).unwrap();
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].score, 0.0);
        assert_eq!(words[1].score, 0.7);
        assert!(parse_words_response(r#"{"nope": []}"#).is_err());
    }
}
