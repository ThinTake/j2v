//! Human-like typing cost model (port of `packages/core/src/animation/typing.ts`).
//!
//! Every character costs a base unit scaled by deterministic seeded jitter,
//! with pauses after punctuation, at word starts, and on newlines. The budget
//! is normalized so the last character lands exactly at the effective
//! duration. Jitter uses wrapping integer ops — never randomness — so renders
//! are frame-exact across runs.

/// Default jitter blend (0 = metronome, 1 = full human jitter).
pub const DEFAULT_HUMANIZE: f64 = 0.7;
/// Default jitter seed.
pub const DEFAULT_TYPING_SEED: u32 = 7;

/// Deterministic 0..1 hash from (index, seed). Bit-exact port of the JS
/// `hash01` (`Math.imul` semantics = wrapping `u32` ops).
pub fn hash01(index: u32, seed: u32) -> f64 {
    let mut h = (index.wrapping_add(1).wrapping_mul(2654435761)
        ^ seed.wrapping_add(1).wrapping_mul(40503)) as u32;
    h = (h ^ (h >> 15)).wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(3266489917);
    h ^= h >> 16;
    (h as u64 as f64) / 4294967296.0
}

fn is_word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// How many of `total` characters are shown at `elapsed` seconds.
///
/// `text` (chars, including `\n`) drives pause placement: newline ~6x,
/// punctuation ~3x, word start ~1.4x (all scaled by `humanize`).
/// Returns `total` once `elapsed >= duration`.
pub fn typed_char_count(
    elapsed: f64,
    duration: f64,
    total: usize,
    humanize: f64,
    seed: u32,
    text: &[char],
) -> usize {
    if total == 0 || elapsed <= 0.0 {
        return 0;
    }
    let humanize = humanize.clamp(0.0, 1.0);
    let dur = duration.max(0.001);
    if elapsed >= dur {
        return total;
    }

    let mut sum = 0.0;
    let mut costs = Vec::with_capacity(total);
    for i in 0..total {
        let jitter = 1.0 + (hash01(i as u32, seed) - 0.5) * 2.0 * 0.4 * (0.25 + 0.75 * humanize);
        let mut mult = jitter;
        let prev = if i > 0 { text.get(i - 1).copied().unwrap_or('\0') } else { '\0' };
        if i > 0 && prev == '\n' {
            mult *= 1.0 + 5.0 * humanize;
        } else if i > 0 && matches!(prev, '.' | ',' | ';' | ':' | '!' | '?') {
            mult *= 1.0 + 2.0 * humanize;
        } else if i > 0 && !is_word_char(prev) && text.get(i).map(|c| is_word_char(*c)).unwrap_or(false) {
            mult *= 1.0 + 0.4 * humanize;
        }
        let cost = mult.max(0.05);
        costs.push(cost);
        sum += cost;
    }

    let budget = (elapsed / dur) * sum;
    let mut acc = 0.0;
    let mut shown = 0;
    for (i, c) in costs.iter().enumerate() {
        acc += c;
        if acc <= budget {
            shown = i + 1;
        } else {
            break;
        }
    }
    shown
}

/// Effective typing duration: explicit `speed` (chars/sec) wins over `duration`.
pub fn typing_duration(total: usize, duration: f64, speed: Option<f64>) -> f64 {
    if let Some(s) = speed {
        if s > 0.0 {
            return (total as f64 / s).max(0.001);
        }
    }
    duration.max(0.001)
}

/// Timeline-driven caret blink (no wall-clock — frame-deterministic).
pub fn caret_visible_at(element_time: f64) -> bool {
    (element_time.max(0.0) * 1.6).floor() as i64 % 2 == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hash01_matches_js_reference() {
        // Vectors produced by packages/core/src/animation/typing.ts `hash01`.
        let cases = [
            (0u32, 7u32, 0.82491454249247909),
            (1, 7, 0.44200402009300888),
            (42, 7, 0.73705186694860458),
            (5, 8, 0.68800691189244390),
            (1000, 7, 0.83104761713184416),
        ];
        for (i, s, expected) in cases {
            let got = hash01(i, s);
            assert!(
                (got - expected).abs() < 1e-12,
                "hash01({i}, {s}) = {got}, JS gives {expected}"
            );
        }
    }

    #[test]
    fn test_hash01_deterministic_and_ranged() {
        for i in [0u32, 1, 42, 1000] {
            let a = hash01(i, 7);
            let b = hash01(i, 7);
            assert_eq!(a, b);
            assert!((0.0..1.0).contains(&a), "hash out of range: {a}");
        }
        assert_ne!(hash01(0, 7), hash01(1, 7));
        assert_ne!(hash01(5, 7), hash01(5, 8));
    }

    #[test]
    fn test_typed_char_count_boundaries() {
        let text: Vec<char> = "hello".chars().collect();
        assert_eq!(typed_char_count(0.0, 2.0, 5, 0.7, 7, &text), 0);
        assert_eq!(typed_char_count(-1.0, 2.0, 5, 0.7, 7, &text), 0);
        assert_eq!(typed_char_count(2.0, 2.0, 5, 0.7, 7, &text), 5);
        assert_eq!(typed_char_count(99.0, 2.0, 5, 0.7, 7, &text), 5);
        assert_eq!(typed_char_count(1.0, 1.0, 0, 0.7, 7, &[]), 0);
    }

    #[test]
    fn test_typed_char_count_monotonic_and_exact() {
        let text: Vec<char> = "fn main() {\n    ok();\n}".chars().collect();
        let total = text.len();
        let mut prev = 0;
        let mut t = 0.0;
        while t < 3.0 {
            let shown = typed_char_count(t, 3.0, total, 0.7, 7, &text);
            assert!(shown >= prev, "must never go backwards at t={t}");
            assert!(shown <= total);
            prev = shown;
            t += 0.05;
        }
        assert_eq!(typed_char_count(3.0, 3.0, total, 0.7, 7, &text), total);
    }

    #[test]
    fn test_punctuation_costs_more_than_plain() {
        // Same jitter per index (same seed): the '.' pause must slow the reveal.
        let punct: Vec<char> = "a.b".chars().collect();
        let plain: Vec<char> = "abc".chars().collect();
        let a = typed_char_count(0.5, 2.0, 3, 1.0, 7, &punct);
        let b = typed_char_count(0.5, 2.0, 3, 1.0, 7, &plain);
        assert!(a <= b, "punctuation pause: {a} vs plain {b}");
    }

    #[test]
    fn test_newline_pauses_reveal() {
        // Normalization keeps total duration fixed, so a pause shifts timing:
        // the char after `\n` must arrive later than its flat-text sibling.
        let with_nl: Vec<char> = "ab\ncd".chars().collect();
        let flat: Vec<char> = "ab cd".chars().collect();
        let crossing = |text: &Vec<char>| {
            let mut t = 0.0;
            while typed_char_count(t, 4.0, 5, 1.0, 7, text) < 4 {
                t += 0.01;
            }
            t
        };
        let t_nl = crossing(&with_nl);
        let t_flat = crossing(&flat);
        assert!(t_nl > t_flat, "newline stalls reveal: {t_nl} vs flat {t_flat}");
    }

    #[test]
    fn test_metronome_has_no_pauses() {
        // humanize = 0: jitter still varies per char but no pause multipliers.
        let text: Vec<char> = "a.b\ncd".chars().collect();
        let a = typed_char_count(1.0, 4.0, 6, 0.0, 7, &text);
        let b = typed_char_count(2.0, 4.0, 6, 0.0, 7, &text);
        assert!(b >= a);
    }

    #[test]
    fn test_typing_duration_speed_wins() {
        assert!((typing_duration(100, 5.0, Some(50.0)) - 2.0).abs() < 1e-9);
        assert!((typing_duration(100, 5.0, None) - 5.0).abs() < 1e-9);
        assert!((typing_duration(100, 5.0, Some(0.0)) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn test_caret_blink() {
        assert!(caret_visible_at(0.0));
        assert!(caret_visible_at(0.6));
        assert!(!caret_visible_at(0.625));
        assert!(caret_visible_at(1.25));
    }
}
