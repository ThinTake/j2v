/// Estimates speech duration from script text, pace factor, and speech rate.
/// Standard human conversational rate is ~150 words per minute (2.5 words per second).
/// Inline speech audio tags (e.g. `[laugh]`, `[clears throat]`) are stripped
/// before counting spoken words so delivery tags do not inflate duration.
pub fn estimate_narrator_duration(text: &str, pace: f64) -> f64 {
    let spoken = j2v_types::strip_speech_tags(text);
    if spoken.is_empty() {
        return 0.6; // Minimum default duration
    }

    let word_count = spoken.split_whitespace().count() as f64;
    let base_seconds = word_count / 2.5;
    let effective_pace = pace.clamp(0.2, 5.0);
    let adjusted_seconds = (base_seconds / effective_pace).max(0.6);
    (adjusted_seconds * 100.0).round() / 100.0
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
    fn test_estimate_narrator_duration_ignores_speech_audio_tags() {
        let tagged = "[excited] Welcome [clears throat] to our [laugh] product walkthrough";
        assert_eq!(estimate_narrator_duration(tagged, 1.0), 2.0);
        assert_eq!(estimate_narrator_duration("[laugh]", 1.0), 0.6);
    }
}
