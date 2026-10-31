use j2v_types::WordTiming;

/// Deterministic proportional word timing (no ML, no I/O).
///
/// Re-exports the central implementation in `j2v_timeline::estimate_word_timings`.
pub fn estimate_word_timings(text: &str, duration: f64) -> Vec<WordTiming> {
    j2v_timeline::estimate_word_timings(text, duration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimate_word_timings_monotonic_and_covers_duration() {
        let words = estimate_word_timings("Hello world, this is a test.", 6.0);
        assert_eq!(words.len(), 6);
        assert_eq!(words[0].start, 0.0);
        assert_eq!(words.last().unwrap().end, 6.0);

        let mut prev_end = 0.0;
        for w in &words {
            assert!(w.start <= w.end);
            assert!(w.start >= prev_end - 1e-6);
            assert!(w.estimated);
            prev_end = w.end;
        }
    }

    #[test]
    fn test_empty_or_zero_duration() {
        assert!(estimate_word_timings("", 3.0).is_empty());
        assert!(estimate_word_timings("hi", 0.0).is_empty());
        assert!(estimate_word_timings("hi", -1.0).is_empty());
    }
}
