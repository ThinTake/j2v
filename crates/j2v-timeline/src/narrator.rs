use j2v_types::WordTiming;

/// Estimates speech duration from script text, pace factor, and speech rate.
/// Standard human conversational rate is ~150 words per minute (2.5 words per second).
pub fn estimate_narrator_duration(text: &str, pace: f64) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.6; // Minimum default duration
    }

    let word_count = trimmed.split_whitespace().count() as f64;
    let base_seconds = word_count / 2.5;
    let effective_pace = pace.clamp(0.2, 5.0);
    let adjusted_seconds = (base_seconds / effective_pace).max(0.6);
    (adjusted_seconds * 100.0).round() / 100.0
}

/// Deterministic proportional word timing (no ML, no I/O).
///
/// Splits `duration` across whitespace tokens with weight
/// `chars^0.6` plus pause bonuses for clause-ending punctuation.
/// Output is narrator-local seconds with `estimated: true` on every word.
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
    fn test_estimate_narrator_duration() {
        // 5 words: 5 / 2.5 = 2.0s
        let text = "Welcome to our product walkthrough";
        let dur = estimate_narrator_duration(text, 1.0);
        assert_eq!(dur, 2.0);

        // Faster pace (1.5x): 2.0 / 1.5 = 1.33s
        let dur_fast = estimate_narrator_duration(text, 1.5);
        assert_eq!(dur_fast, 1.33);

        // Empty text gets minimum 0.6s
        assert_eq!(estimate_narrator_duration("", 1.0), 0.6);
    }

    #[test]
    fn test_estimate_word_timings() {
        let words = estimate_word_timings("Hello world, this is a test.", 6.0);
        assert_eq!(words.len(), 6);
        assert_eq!(words[0].start, 0.0);
        assert_eq!(words.last().unwrap().end, 6.0);
    }
}
