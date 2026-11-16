//! Sample-accurate `typing` SFX schedules (M4).
//!
//! Shares the exact reveal math with the renderer (`code_node::
//! typing_shown_count`): same `typed_char_count` cost model, same
//! `typingDelay` / `typingDuration` / `typingSpeed` / `humanize` /
//! `typingSeed` inputs, same 40 chars/sec default. Code text is cleaned the
//! same way for the common case (per-line `trim_end`, `///`-directive lines
//! dropped); projects using exotic line directives may drift by those lines.
//!
//! Only `rich-code` targets with `typing: true` get a scheduled track —
//! otherwise (and for `terminal`, whose chunk schedule is command-based)
//! synthesis falls back to the `cps` metronome.

use std::collections::HashMap;

use serde_json::Value;

/// Must match `code_node::DEFAULT_TYPING_SPEED` (chars/sec).
pub const DEFAULT_TYPING_SPEED: f64 = 40.0;

/// Minimum gap between consecutive ticks (dense bursts stay legible).
pub const MIN_TICK_INTERVAL: f64 = 0.012;

/// Mirrors `code_node::attr_secs` (fps 30, exactly like the renderer).
fn attr_secs(attrs: &HashMap<String, Value>, key: &str, default: f64) -> f64 {
    attrs
        .get(key)
        .map(|v| {
            if let Some(n) = v.as_f64() {
                n
            } else if let Some(s) = v.as_str() {
                j2v_animation::parse_time_secs(s, 30.0) as f64
            } else {
                default
            }
        })
        .unwrap_or(default)
}

fn attr_u64(attrs: &HashMap<String, Value>, key: &str) -> Option<u64> {
    attrs.get(key).and_then(|v| {
        v.as_u64().or_else(|| {
            v.as_str()
                .and_then(|s| s.trim().parse::<u64>().ok())
        })
    })
}

fn attr_bool(attrs: &HashMap<String, Value>, key: &str, default: bool) -> bool {
    attrs.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

/// Approximates `code_node::preprocess_code` for reveal purposes: per-line
/// `trim_end`, `///`-directive-only lines dropped, joined with `\n`.
/// Exact when the code contains no line directives (the common case).
pub fn clean_code_text(raw: &str) -> String {
    raw.lines()
        .filter_map(|line| {
            // Renderer directives live in `///` comments; a line that is
            // *only* a directive carries no revealed text. Genuinely empty
            // lines are kept (they are revealed characters).
            if line.trim_start().starts_with("///") {
                None
            } else {
                Some(line.trim_end().to_string())
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Reveal times (seconds, target-local, relative to the target's start) for
/// each non-whitespace character of a `rich-code` target. `None` when the
/// target is not a typing reveal (no `typing: true`, no code text).
pub fn rich_code_reveal_times(target_attrs: &HashMap<String, Value>) -> Option<Vec<f64>> {
    if !attr_bool(target_attrs, "typing", false) {
        return None;
    }
    let raw = target_attrs.get("code")?.as_str()?;
    let text = clean_code_text(raw);
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return None;
    }
    let total = chars.len();
    let delay = attr_secs(target_attrs, "typingDelay", 0.0);
    let speed = target_attrs.get("typingSpeed").and_then(|v| v.as_f64());
    let default_dur = total as f64 / DEFAULT_TYPING_SPEED;
    let nominal = attr_secs(target_attrs, "typingDuration", default_dur);
    let dur = j2v_animation::typing_duration(total, nominal, speed);
    let humanize = target_attrs
        .get("humanize")
        .and_then(|v| v.as_f64())
        .unwrap_or(j2v_animation::DEFAULT_HUMANIZE);
    let seed = attr_u64(target_attrs, "typingSeed")
        .unwrap_or(j2v_animation::DEFAULT_TYPING_SEED as u64) as u32;

    Some(reveal_boundaries(&chars, delay, dur, total, humanize, seed))
}

/// Linear reveal schedule for plain-text targets (mirrors the text
/// typewriter's `chars.len() * progress` reveal) over `window_secs`.
pub fn linear_reveal_times(text: &str, window_secs: f64) -> Vec<f64> {
    let chars: Vec<char> = text.chars().collect();
    let total = chars.len().max(1) as f64;
    chars
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.is_whitespace())
        .map(|(i, _)| (i as f64 + 1.0) / total * window_secs)
        .collect()
}

/// For each shown-count `1..=total`, binary-search the earliest time the
/// reveal reaches it; keep non-whitespace chars with `MIN_TICK_INTERVAL`
/// spacing. Times are target-local (include `delay`).
fn reveal_boundaries(
    chars: &[char],
    delay: f64,
    dur: f64,
    total: usize,
    humanize: f64,
    seed: u32,
) -> Vec<f64> {
    let count_at = |t: f64| j2v_animation::typed_char_count(t, dur, total, humanize, seed, chars);
    let mut times = Vec::new();
    let mut last = f64::NEG_INFINITY;
    let hi = delay + dur;
    for want in 1..=total {
        // Binary search earliest t in [delay, delay + dur] with count >= want.
        if count_at(hi) < want {
            continue;
        }
        let mut lo = delay;
        let mut hi_b = hi;
        for _ in 0..48 {
            let mid = (lo + hi_b) / 2.0;
            if count_at(mid) >= want {
                hi_b = mid;
            } else {
                lo = mid;
            }
        }
        let idx = want - 1;
        if chars.get(idx).map(|c| c.is_whitespace()).unwrap_or(true) {
            continue;
        }
        if hi_b - last >= MIN_TICK_INTERVAL {
            times.push(hi_b);
            last = hi_b;
        }
    }
    times
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rich_attrs(code: &str) -> HashMap<String, Value> {
        let mut m = HashMap::new();
        m.insert("typing".to_string(), Value::Bool(true));
        m.insert("code".to_string(), Value::String(code.to_string()));
        m.insert("typingSpeed".to_string(), serde_json::json!(30.0));
        m
    }

    #[test]
    fn schedule_matches_typed_char_count_boundaries() {
        let attrs = rich_attrs("abc def");
        let times = rich_code_reveal_times(&attrs).unwrap();
        // 6 non-space chars ("abc def" minus the space).
        assert_eq!(times.len(), 6, "{times:?}");
        assert!(times.windows(2).all(|w| w[1] > w[0]), "{times:?}");
        // All ticks land inside the reveal window and the last tick + a
        // grain of time reveals the whole text.
        let text: Vec<char> = clean_code_text("abc def").chars().collect();
        let total = text.len();
        let dur = total as f64 / 30.0;
        for t in &times {
            assert!(*t >= 0.0 && *t <= dur + 1e-6, "{t}");
        }
        let end = j2v_animation::typed_char_count(times[times.len() - 1] + 0.01, dur, total, 0.7, 7, &text);
        assert_eq!(end, total);
        // Each tick time is (approximately) a reveal transition: the count
        // just before never exceeds the count at the tick.
        for t in &times {
            let before = j2v_animation::typed_char_count((t - 1e-4).max(0.0), dur, total, 0.7, 7, &text);
            let at = j2v_animation::typed_char_count(*t, dur, total, 0.7, 7, &text);
            assert!(at >= before, "{t}: {before} -> {at}");
        }
    }

    #[test]
    fn spaces_skipped_and_no_typing_flag_is_none() {
        let mut attrs = rich_attrs("a b");
        let times = rich_code_reveal_times(&attrs).unwrap();
        assert_eq!(times.len(), 2);
        attrs.insert("typing".to_string(), Value::Bool(false));
        assert!(rich_code_reveal_times(&attrs).is_none());
    }

    #[test]
    fn linear_schedule_even() {
        let times = linear_reveal_times("ab", 2.0);
        assert_eq!(times.len(), 2);
        assert!((times[0] - 1.0).abs() < 1e-9);
        assert!((times[1] - 2.0).abs() < 1e-9);
        assert!(linear_reveal_times("a b", 3.0).len() == 2);
    }
}
