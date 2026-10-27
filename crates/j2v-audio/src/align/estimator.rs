use j2v_types::WordTiming;

/// Deterministic proportional word timing (no ML, no I/O).
///
/// Splits `duration` across whitespace tokens with weight
/// `chars^0.6` (closer to syllable count than raw chars for English) plus a
/// pause bonus for clause-ending punctuation, then normalizes so the spans
/// exactly cover `[0, duration]`. Output is narrator-local seconds with
/// `estimated: true` on every word.
///
/// Accuracy is roughly ±150–300 ms per boundary — fine for reveals and
/// section sync, visibly loose for karaoke. A forced aligner (HTTP or local)
/// replaces this table whenever one is configured and reachable.
pub fn estimate_word_timings(text: &str, duration: f64) -> Vec<WordTiming> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() || !duration.is_finite() || duration <= 0.0 {
        return Vec::new();
    }
    let weights: Vec<f64> = tokens.iter().map(|t| token_weight(t)).collect();
    let total: f64 = weights.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(tokens.len());
    let mut cursor = 0.0;
    for (i, token) in tokens.iter().enumerate() {
        let is_last = i + 1 == tokens.len();
        let end = if is_last {
            duration
        } else {
            cursor + duration * weights[i] / total
        };
        out.push(WordTiming {
            text: token.to_string(),
            start: round3(cursor),
            end: round3(end.max(cursor)),
            score: 0.0,
            estimated: true,
        });
        cursor = end;
    }
    out
}

fn token_weight(token: &str) -> f64 {
    let chars = token.chars().count().max(1) as f64;
    let mut w = chars.powf(0.6);
    // Clause-ending punctuation carries a pause in natural speech.
    if let Some(last) = token.chars().last() {
        if matches!(last, '.' | '!' | '?') {
            w += 0.8;
        } else if matches!(last, ',' | ';' | ':') {
            w += 0.4;
        } else if matches!(last, '—' | '–' | '-') {
            w += 0.2;
        }
    }
    w.max(0.5)
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_duration_and_preserves_tokens() {
        let words = estimate_word_timings("Hello world, this is a test.", 6.0);
        assert_eq!(words.len(), 6);
        assert_eq!(words[0].text, "Hello");
        assert_eq!(words[0].start, 0.0);
        assert_eq!(words[5].end, 6.0);
        assert!(words.iter().all(|w| w.estimated && w.score == 0.0));
        // Monotonic, gapless.
        for pair in words.windows(2) {
            assert!((pair[0].end - pair[1].start).abs() < 1e-9);
            assert!(pair[0].start < pair[0].end);
        }
    }

    #[test]
    fn deterministic_and_handles_edges() {
        let a = estimate_word_timings("one two three", 3.0);
        let b = estimate_word_timings("one two three", 3.0);
        assert_eq!(a, b);
        assert!(estimate_word_timings("", 3.0).is_empty());
        assert!(estimate_word_timings("hi", 0.0).is_empty());
        assert!(estimate_word_timings("hi", -1.0).is_empty());
        // Punctuation-only tokens stay addressable (by index).
        let w = estimate_word_timings("Hello ... world", 3.0);
        assert_eq!(w.len(), 3);
        assert_eq!(w[1].text, "...");
    }

    #[test]
    fn punctuation_gets_pause_weight() {
        let plain = estimate_word_timings("aa bb cc", 3.0);
        let punct = estimate_word_timings("aa. bb cc", 3.0);
        // "aa." should own a larger span than plain "aa".
        let plain_first = plain[0].end - plain[0].start;
        let punct_first = punct[0].end - punct[0].start;
        assert!(punct_first > plain_first);
    }
}
