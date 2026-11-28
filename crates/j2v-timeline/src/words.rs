//! Word-selector matching against narrator [`WordTiming`] tables.
//!
//! Shared by the timeline resolver (scene-relative `@word:` anchors) and the
//! CLI time selector (`-t "vo@word:cat"` frame extraction). Matching is
//! case-insensitive on each token's outer-punctuation-trimmed core; a bare word
//! with multiple occurrences resolves to `#1` with an informational notice.

use j2v_types::WordTiming;

use crate::types::{WordSelector, WordSubAnchor};

/// Alphanumeric core of a token, lowercased (`"Hello,"` → `"hello"`).
/// Tokens with no alphanumeric core (pure punctuation) never match a word
/// selector but stay addressable by index.
pub fn token_key(token: &str) -> String {
    token
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Renders a short transcript excerpt around `idx` (`±3` words) with the
/// hit's own timestamp, e.g. `"audit the API surface" @ 12.500s`. Used in
/// disambiguation errors so authors can pick `#n` without re-reading the
/// whole narrator script.
fn context_snippet(words: &[WordTiming], idx: usize) -> String {
    let lo = idx.saturating_sub(3);
    let hi = (idx + 4).min(words.len());
    let excerpt: Vec<&str> = words[lo..hi].iter().map(|w| w.text.as_str()).collect();
    format!("\"{}\" @ {:.3}s", excerpt.join(" "), words[idx].start)
}

pub fn describe_word_selector(selector: &WordSelector) -> String {
    match selector {
        WordSelector::First(w) => w.clone(),
        WordSelector::Nth(w, n) => format!("{}#{}", w, n),
        WordSelector::Last(w) => format!("{}#last", w),
        WordSelector::Index(n) => format!("{}", n),
        WordSelector::Phrase(p) => format!("\"{}\"", p.join(" ")),
        WordSelector::PhraseNth(p, n) => format!("\"{}\"#{}", p.join(" "), n),
        WordSelector::PhraseLast(p) => format!("\"{}\"#last", p.join(" ")),
    }
}

fn word_point(
    words: &[WordTiming],
    start_idx: usize,
    len: usize,
    sub: &WordSubAnchor,
) -> f64 {
    let first = &words[start_idx];
    let last = &words[start_idx + len - 1];
    match sub {
        WordSubAnchor::Start => first.start,
        WordSubAnchor::End => last.end,
        WordSubAnchor::Frac(f) => first.start + (last.end - first.start) * f,
    }
}

/// Matches `selector` against `words`, returning narrator-local seconds.
/// Unqualified duplicate tokens default to the first occurrence (#1) with an
/// informative hint so projects do not fail unexpectedly.
pub fn match_word_span(
    words: &[WordTiming],
    selector: &WordSelector,
    sub: &WordSubAnchor,
) -> Result<f64, String> {
    match_word_span_scoped(words, selector, sub, None)
}

/// Matches `selector` against `words`, optionally restricted to occurrences
/// starting after `after_time` (for `after:<node>@word:...` anchors).
pub fn match_word_span_scoped(
    words: &[WordTiming],
    selector: &WordSelector,
    sub: &WordSubAnchor,
    after_time: Option<f64>,
) -> Result<f64, String> {
    match selector {
        WordSelector::Index(n) => {
            let w = words.get(n - 1).ok_or_else(|| {
                format!(
                    "word:{} out of range (narrator has {} words)",
                    n,
                    words.len()
                )
            })?;
            Ok(match sub {
                WordSubAnchor::Start => w.start,
                WordSubAnchor::End => w.end,
                WordSubAnchor::Frac(f) => w.start + (w.end - w.start) * f,
            })
        }
        WordSelector::First(word) | WordSelector::Nth(word, _) | WordSelector::Last(word) => {
            let key = token_key(word);
            if key.is_empty() {
                return Err(format!(
                    "word '{}' has no alphanumeric characters and matches nothing (use word:<index> for punctuation tokens)",
                    word
                ));
            }
            let all_hits: Vec<usize> = words
                .iter()
                .enumerate()
                .filter(|(_, w)| token_key(&w.text) == key)
                .map(|(i, _)| i)
                .collect();
            if all_hits.is_empty() {
                let vocab: Vec<&str> = words.iter().take(8).map(|w| w.text.as_str()).collect();
                return Err(format!(
                    "word '{}' not found in narrator text ({} words starting: {})",
                    word,
                    words.len(),
                    vocab.join(" ")
                ));
            }
            let hits = if let Some(min_t) = after_time {
                let filtered: Vec<usize> = all_hits
                    .iter()
                    .copied()
                    .filter(|&i| words[i].start >= min_t - 0.001)
                    .collect();
                if filtered.is_empty() {
                    return Err(format!(
                        "word '{}' occurs {} time(s), but none after {:.3}s (last occurrence @ {:.3}s)",
                        word,
                        all_hits.len(),
                        min_t,
                        words[*all_hits.last().unwrap()].start
                    ));
                }
                filtered
            } else {
                all_hits
            };

            let idx = match selector {
                WordSelector::First(_) => {
                    if hits.len() > 1 {
                        let list: Vec<String> = hits
                            .iter()
                            .enumerate()
                            .map(|(k, &i)| format!("#{} {}", k + 1, context_snippet(words, i)))
                            .collect();
                        eprintln!(
                            "Info: Multiple matches ({}) for word '{}'; resolved to instance #1 ({}). Use '{}#2', phrase anchors, or 'after:' for explicit targeting.",
                            hits.len(),
                            word,
                            list.first().map(|s| s.as_str()).unwrap_or(""),
                            word
                        );
                    }
                    hits[0]
                }
                WordSelector::Nth(_, n) => {
                    hits.get(n - 1).copied().ok_or_else(|| {
                        format!(
                            "word '{}'#{} out of range (only {} occurrence{})",
                            word,
                            n,
                            hits.len(),
                            if hits.len() == 1 { "" } else { "s" }
                        )
                    })?
                }
                WordSelector::Last(_) => *hits.last().unwrap(),
                _ => unreachable!(),
            };
            Ok(word_point(words, idx, 1, sub))
        }
        WordSelector::Phrase(phrase)
        | WordSelector::PhraseNth(phrase, _)
        | WordSelector::PhraseLast(phrase) => {
            let keys: Vec<String> = phrase.iter().map(|t| token_key(t)).collect();
            if keys.iter().all(|k| k.is_empty()) {
                return Err("phrase has no alphanumeric characters and matches nothing".to_string());
            }
            let word_keys: Vec<String> =
                words.iter().map(|w| token_key(&w.text)).collect();
            let mut all_hits: Vec<usize> = Vec::new();
            if word_keys.len() >= keys.len() {
                for i in 0..=(word_keys.len() - keys.len()) {
                    if word_keys[i..i + keys.len()] == keys[..] {
                        all_hits.push(i);
                    }
                }
            }
            if all_hits.is_empty() {
                return Err(format!(
                    "phrase \"{}\" not found in narrator text",
                    phrase.join(" ")
                ));
            }
            let hits = if let Some(min_t) = after_time {
                let filtered: Vec<usize> = all_hits
                    .iter()
                    .copied()
                    .filter(|&i| words[i].start >= min_t - 0.001)
                    .collect();
                if filtered.is_empty() {
                    return Err(format!(
                        "phrase \"{}\" occurs {} time(s), but none after {:.3}s (last occurrence @ {:.3}s)",
                        phrase.join(" "),
                        all_hits.len(),
                        min_t,
                        words[*all_hits.last().unwrap()].start
                    ));
                }
                filtered
            } else {
                all_hits
            };

            let idx = match selector {
                WordSelector::Phrase(_) => {
                    if hits.len() > 1 {
                        let list: Vec<String> = hits
                            .iter()
                            .enumerate()
                            .map(|(k, &i)| format!("#{} {}", k + 1, context_snippet(words, i)))
                            .collect();
                        eprintln!(
                            "Info: Multiple matches ({}) for phrase \"{}\"; resolved to instance #1 ({}). Use #<n> or #last for explicit targeting.",
                            hits.len(),
                            phrase.join(" "),
                            list.first().map(|s| s.as_str()).unwrap_or("")
                        );
                    }
                    hits[0]
                }
                WordSelector::PhraseNth(_, n) => hits.get(n - 1).copied().ok_or_else(|| {
                    format!(
                        "phrase \"{}\"#{} out of range (only {} occurrence{})",
                        phrase.join(" "),
                        n,
                        hits.len(),
                        if hits.len() == 1 { "" } else { "s" }
                    )
                })?,
                WordSelector::PhraseLast(_) => *hits.last().unwrap(),
                _ => unreachable!(),
            };
            Ok(word_point(words, idx, keys.len(), sub))
        }
    }
}
