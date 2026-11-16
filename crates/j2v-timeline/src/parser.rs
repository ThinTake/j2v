use crate::types::{DurationValue, TimeAnchor, TimeUnit, TimeValue, WordSelector, WordSubAnchor};

pub fn parse_time_value(val: &str) -> Result<TimeValue, String> {
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Err("Empty time value".to_string());
    }

    // 1. Try parsing absolute time
    if let Some(abs) = try_parse_absolute(trimmed) {
        return Ok(abs);
    }

    // 2. Try parsing relative time
    if let Some(rel) = try_parse_relative(trimmed) {
        return Ok(rel);
    }

    Err(format!("Invalid time value format: '{}'", val))
}

pub fn parse_duration_value(val: &str) -> Result<DurationValue, String> {
    let trimmed = val.trim();
    if trimmed.starts_with("until:") {
        let body = trimmed[6..].trim();
        let (target_expr, min_dur) = if let Some(pipe_idx) = body.find('|') {
            let expr = body[..pipe_idx].trim();
            let min_str = body[pipe_idx + 1..].trim();
            let parsed_min = parse_time_value(min_str)?;
            (expr, Some(parsed_min))
        } else {
            (body, None)
        };

        let (target_id, target_anchor, offset, offset_unit) = parse_relative_components(target_expr)?;
        Ok(DurationValue::Until {
            target_id,
            target_anchor,
            offset,
            offset_unit,
            min_duration: min_dur,
        })
    } else {
        let tv = parse_time_value(trimmed)?;
        Ok(DurationValue::Value(tv))
    }
}

fn try_parse_absolute(s: &str) -> Option<TimeValue> {
    if s == "0" {
        return Some(TimeValue::Absolute {
            value: 0.0,
            unit: TimeUnit::Seconds,
        });
    }

    let (num_str, unit) = if s.ends_with("ms") {
        (&s[..s.len() - 2], TimeUnit::Milliseconds)
    } else if s.ends_with('s') {
        (&s[..s.len() - 1], TimeUnit::Seconds)
    } else if s.ends_with('m') {
        (&s[..s.len() - 1], TimeUnit::Minutes)
    } else if s.ends_with('f') {
        (&s[..s.len() - 1], TimeUnit::Frames)
    } else {
        return None;
    };

    let val = num_str.trim().parse::<f64>().ok()?;
    Some(TimeValue::Absolute { value: val, unit })
}

fn try_parse_relative(s: &str) -> Option<TimeValue> {
    let (reference_id, anchor, offset, offset_unit) = parse_relative_components(s).ok()?;
    Some(TimeValue::Relative {
        reference_id,
        anchor,
        offset,
        offset_unit,
    })
}

fn parse_offset_components(off_str: &str) -> Result<(f64, TimeUnit), String> {
    let off_trimmed = off_str.trim();
    if off_trimmed.is_empty() {
        return Err("Empty offset in relative time".to_string());
    }
    let (num_str, unit) = if off_trimmed.ends_with("ms") {
        (&off_trimmed[..off_trimmed.len() - 2], TimeUnit::Milliseconds)
    } else if off_trimmed.ends_with('s') {
        (&off_trimmed[..off_trimmed.len() - 1], TimeUnit::Seconds)
    } else if off_trimmed.ends_with('m') {
        (&off_trimmed[..off_trimmed.len() - 1], TimeUnit::Minutes)
    } else if off_trimmed.ends_with('f') {
        (&off_trimmed[..off_trimmed.len() - 1], TimeUnit::Frames)
    } else {
        return Err(format!("Missing or unknown unit in offset: '{}'", off_trimmed));
    };

    let val = num_str.trim().parse::<f64>().map_err(|e| e.to_string())?;
    Ok((val, unit))
}

fn parse_anchor(anchor_str: &str) -> Result<TimeAnchor, String> {
    if anchor_str.eq_ignore_ascii_case("start") {
        Ok(TimeAnchor::Start)
    } else if anchor_str.eq_ignore_ascii_case("end") {
        Ok(TimeAnchor::End)
    } else if anchor_str.eq_ignore_ascii_case("in:end") {
        Ok(TimeAnchor::AnimationInEnd)
    } else if anchor_str.eq_ignore_ascii_case("out:start") {
        Ok(TimeAnchor::AnimationOutStart)
    } else if anchor_str.ends_with('%') {
        let pct = anchor_str[..anchor_str.len() - 1]
            .trim()
            .parse::<f64>()
            .map_err(|e| format!("Invalid percentage anchor: {}", e))?
            / 100.0;
        Ok(TimeAnchor::Percent(pct))
    } else {
        Err(format!("Unknown anchor: '{}'", anchor_str))
    }
}

/// Splits a `word:` body into `(selector_and_sub, offset, offset_unit)`.
///
/// Unlike legacy anchors (split at the first `+`/`-`), word bodies scan for
/// the offset separator **right-to-left** and only split where the remainder
/// parses as `<number><unit>` — so `word:new-engine` keeps its hyphen while
/// `word:cost +1.2s` still takes the offset. `+`/`-` inside double quotes
/// (e.g. `word:"cost+1.2s"`) never split.
fn split_word_offset(body: &str) -> Result<(String, f64, TimeUnit), String> {
    let mut candidates: Vec<usize> = Vec::new();
    let mut in_quotes = false;
    for (i, c) in body.char_indices() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if (c == '+' || c == '-') && !in_quotes && i > 0 {
            candidates.push(i);
        }
    }
    for idx in candidates.into_iter().rev() {
        // `+`/`-` are single-byte ASCII, so `idx + 1` is a char boundary.
        let off_str = body[idx + 1..].trim();
        if off_str.is_empty() {
            continue;
        }
        if let Ok((val, unit)) = parse_offset_components(off_str) {
            let sign = if body.as_bytes()[idx] == b'+' { 1.0 } else { -1.0 };
            return Ok((body[..idx].trim().to_string(), sign * val, unit));
        }
    }
    Ok((body.trim().to_string(), 0.0, TimeUnit::Seconds))
}

/// Splits `selector[~sub]` at the first `~` outside double quotes.
fn split_word_sub(body: &str) -> (&str, Option<&str>) {
    let mut in_quotes = false;
    for (i, c) in body.char_indices() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if c == '~' && !in_quotes {
            return (body[..i].trim(), Some(body[i + 1..].trim()));
        }
    }
    (body.trim(), None)
}

fn parse_word_sub(sub: Option<&str>) -> Result<WordSubAnchor, String> {
    match sub {
        None | Some("") => Ok(WordSubAnchor::Start),
        Some(s) if s.eq_ignore_ascii_case("start") => Ok(WordSubAnchor::Start),
        Some(s) if s.eq_ignore_ascii_case("end") => Ok(WordSubAnchor::End),
        Some(s) if s.ends_with('%') => {
            let pct = s[..s.len() - 1]
                .trim()
                .parse::<f64>()
                .map_err(|e| format!("Invalid word sub-anchor '~{}': {}", s, e))?
                / 100.0;
            if !(0.0..=1.0).contains(&pct) {
                return Err(format!(
                    "Word sub-anchor '~{}' out of range (use 0%..100%)",
                    s
                ));
            }
            Ok(WordSubAnchor::Frac(pct))
        }
        Some(s) => Err(format!(
            "Unknown word sub-anchor '~{}' (use '~end' or '~50%')",
            s
        )),
    }
}

fn parse_word_selector(sel: &str) -> Result<WordSelector, String> {
    let s = sel.trim();
    if s.is_empty() {
        return Err("Empty word selector after 'word:'".to_string());
    }
    // Quoted phrase, optionally with `#n` / `#last` occurrence suffix.
    if s.starts_with('"') {
        let end = s[1..].find('"').map(|i| i + 1).ok_or_else(|| {
            "Unterminated quote in word selector (e.g. `word:\"new engine\"`)".to_string()
        })?;
        let tokens: Vec<String> = s[1..end].split_whitespace().map(|t| t.to_string()).collect();
        if tokens.is_empty() {
            return Err("Empty phrase in word selector".to_string());
        }
        let rest = s[end + 1..].trim();
        if rest.is_empty() {
            return Ok(WordSelector::Phrase(tokens));
        }
        let occ = rest.strip_prefix('#').ok_or_else(|| {
            format!(
                "Unexpected '{}' after phrase (use `word:\"phrase\"#2`)",
                rest
            )
        })?;
        return match occ.to_ascii_lowercase().as_str() {
            "last" => Ok(WordSelector::PhraseLast(tokens)),
            _ => occ.parse::<usize>().map_err(|_| {
                format!("Invalid occurrence '#{}' (use a number or '#last')", occ)
            }).and_then(|n| {
                if n == 0 {
                    Err("Word occurrence is 1-based (use #1 for the first)".to_string())
                } else {
                    Ok(WordSelector::PhraseNth(tokens, n))
                }
            }),
        };
    }
    // Bare number: 1-based whitespace-token index.
    if !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()) {
        let n: usize = s.parse().map_err(|_| format!("Invalid word index '{}'", s))?;
        if n == 0 {
            return Err("Word index is 1-based (use word:1 for the first word)".to_string());
        }
        return Ok(WordSelector::Index(n));
    }
    // `word#n` / `word#last`.
    if let Some(hash) = s.rfind('#') {
        let word = s[..hash].trim();
        let occ = s[hash + 1..].trim();
        if word.is_empty() || occ.is_empty() {
            return Err(format!("Invalid word selector '{}' (use `word:hello#2`)", s));
        }
        if word.contains(' ') || word.contains('"') || word.contains('@') {
            return Err(format!(
                "Invalid word '{}': quote multi-word phrases (`word:\"{}\")",
                word, word
            ));
        }
        return match occ.to_ascii_lowercase().as_str() {
            "last" => Ok(WordSelector::Last(word.to_string())),
            _ => occ.parse::<usize>().map_err(|_| {
                format!("Invalid occurrence '#{}' (use a number or '#last')", occ)
            }).and_then(|n| {
                if n == 0 {
                    Err("Word occurrence is 1-based (use #1 for the first)".to_string())
                } else {
                    Ok(WordSelector::Nth(word.to_string(), n))
                }
            }),
        };
    }
    if s.contains(' ') {
        return Err(format!(
            "Multi-word selector must be quoted: `word:\"{}\"`",
            s
        ));
    }
    if s.contains('@') {
        return Err(format!(
            "Invalid word selector '{}' (did you mean '#last'?)",
            s
        ));
    }
    Ok(WordSelector::First(s.to_string()))
}

fn parse_phrase_selector(sel: &str) -> Result<WordSelector, String> {
    let s = sel.trim();
    if s.is_empty() {
        return Err("Empty phrase selector after 'phrase:'".to_string());
    }
    if s.starts_with('"') {
        parse_word_selector(s)
    } else if let Some(hash) = s.rfind('#') {
        let phrase_part = s[..hash].trim();
        let occ = s[hash + 1..].trim();
        let tokens: Vec<String> = phrase_part.split_whitespace().map(|t| t.to_string()).collect();
        if tokens.is_empty() {
            return Err("Empty phrase selector".to_string());
        }
        match occ.to_ascii_lowercase().as_str() {
            "last" => Ok(WordSelector::PhraseLast(tokens)),
            _ => {
                let n = occ.parse::<usize>().map_err(|_| format!("Invalid occurrence '#{}'", occ))?;
                if n == 0 {
                    Err("Phrase occurrence is 1-based".to_string())
                } else {
                    Ok(WordSelector::PhraseNth(tokens, n))
                }
            }
        }
    } else {
        let tokens: Vec<String> = s.split_whitespace().map(|t| t.to_string()).collect();
        if tokens.is_empty() {
            return Err("Empty phrase selector".to_string());
        }
        Ok(WordSelector::Phrase(tokens))
    }
}

fn parse_word_or_phrase_anchor(body: &str) -> Result<(WordSelector, WordSubAnchor), String> {
    let trimmed = body.trim();
    if trimmed.get(..7).map(|p| p.eq_ignore_ascii_case("phrase:")).unwrap_or(false) {
        let (sel_part, sub_part) = split_word_sub(&trimmed[7..]);
        let sub = parse_word_sub(sub_part)?;
        let selector = parse_phrase_selector(sel_part)?;
        Ok((selector, sub))
    } else {
        let actual = if trimmed.get(..5).map(|p| p.eq_ignore_ascii_case("word:")).unwrap_or(false) {
            &trimmed[5..]
        } else {
            trimmed
        };
        parse_word_anchor(actual)
    }
}

/// Parses the body after a `word:` prefix (offset already stripped) into
/// `(selector, sub-anchor)`.
fn parse_word_anchor(body: &str) -> Result<(WordSelector, WordSubAnchor), String> {
    let (sel_part, sub_part) = split_word_sub(body);
    let sub = parse_word_sub(sub_part)?;
    let selector = parse_word_selector(sel_part)?;
    Ok((selector, sub))
}

fn parse_relative_components(s: &str) -> Result<(String, TimeAnchor, f64, TimeUnit), String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Empty relative time".to_string());
    }

    if let Some(at_idx) = s.find('@') {
        let id = s[..at_idx].trim().to_string();
        if id.is_empty() {
            return Err("Empty reference id".to_string());
        }
        let rest = s[at_idx + 1..].trim();
        // Scoped word anchor: `vo@after:staging@word:frames` or `vo@after:staging@phrase:dropped frames`
        if rest.get(..6).map(|p| p.eq_ignore_ascii_case("after:")).unwrap_or(false) {
            let after_body = rest.get(6..).unwrap_or("").trim();
            let (after_node, target_part) = after_body.split_once('@').ok_or_else(|| {
                "Expected '@' after 'after:<node_id>' (e.g. vo@after:staging@word:frames)".to_string()
            })?;
            let after_node = after_node.trim().to_string();
            let (sel_body, offset, offset_unit) = split_word_offset(target_part.trim())?;
            let (selector, sub) = parse_word_or_phrase_anchor(&sel_body)?;
            return Ok((id, TimeAnchor::WordAfter { after_node, selector, sub }, offset, offset_unit));
        }
        // Direct phrase anchor: `vo@phrase:"zero dropped frames"` or `vo@phrase:zero dropped frames`
        if rest.get(..7).map(|p| p.eq_ignore_ascii_case("phrase:")).unwrap_or(false) {
            let body = rest.get(7..).unwrap_or("").trim();
            if body.is_empty() {
                return Err("Empty phrase selector after 'phrase:'".to_string());
            }
            let (sel_body, offset, offset_unit) = split_word_offset(body)?;
            let (sel_part, sub_part) = split_word_sub(&sel_body);
            let sub = parse_word_sub(sub_part)?;
            let selector = parse_phrase_selector(sel_part)?;
            return Ok((id, TimeAnchor::Word { selector, sub }, offset, offset_unit));
        }
        // Word-level anchor: `vo@word:hello#2~end +0.2s`.
        // (`get(..5)` — never slice raw bytes; ids may be non-ASCII.)
        if rest.get(..5).map(|p| p.eq_ignore_ascii_case("word:")).unwrap_or(false) {
            let body = rest.get(5..).unwrap_or("").trim();
            if body.is_empty() {
                return Err("Empty word selector after 'word:'".to_string());
            }
            let (sel_body, offset, offset_unit) = split_word_offset(body)?;
            let (selector, sub) = parse_word_anchor(&sel_body)?;
            return Ok((id, TimeAnchor::Word { selector, sub }, offset, offset_unit));
        }
        // rest has format: <anchor>[ +- <offset><unit>]
        let mut split_pos = None;
        for (i, c) in rest.char_indices() {
            if c == '+' {
                split_pos = Some((i, 1.0));
                break;
            } else if c == '-' {
                split_pos = Some((i, -1.0));
                break;
            }
        }

        let (anchor_str, offset, offset_unit) = if let Some((idx, sgn)) = split_pos {
            let anchor = rest[..idx].trim();
            let off_str = rest[idx + 1..].trim();
            let (val, unit) = parse_offset_components(off_str)?;
            (anchor, sgn * val, unit)
        } else {
            (rest, 0.0, TimeUnit::Seconds)
        };

        let anchor = parse_anchor(anchor_str)?;
        Ok((id, anchor, offset, offset_unit))
    } else {
        // No '@'. Format is: <id>[ +- <offset><unit>]
        if let Some(plus_idx) = s.rfind('+') {
            let id = s[..plus_idx].trim().to_string();
            let off_str = s[plus_idx + 1..].trim();
            let (val, unit) = parse_offset_components(off_str)?;
            if id.is_empty() {
                return Err("Empty reference id".to_string());
            }
            return Ok((id, TimeAnchor::End, val, unit));
        }

        // For '-', an ID might contain '-' (e.g. 'card-1', 'narrator-en').
        // Check candidate '-' from right to left. If remainder parses as an offset, split there.
        let mut split = None;
        for (i, c) in s.char_indices().rev() {
            if c == '-' && i > 0 {
                let off_str = s[i + 1..].trim();
                if let Ok((val, unit)) = parse_offset_components(off_str) {
                    split = Some((i, -val, unit));
                    break;
                }
            }
        }

        if let Some((idx, offset, offset_unit)) = split {
            let id = s[..idx].trim().to_string();
            if id.is_empty() {
                return Err("Empty reference id".to_string());
            }
            Ok((id, TimeAnchor::End, offset, offset_unit))
        } else {
            let id = s.to_string();
            Ok((id, TimeAnchor::End, 0.0, TimeUnit::Seconds))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_absolute() {
        assert_eq!(
            parse_time_value("2.5s").unwrap(),
            TimeValue::Absolute { value: 2.5, unit: TimeUnit::Seconds }
        );
        assert_eq!(
            parse_time_value("90f").unwrap(),
            TimeValue::Absolute { value: 90.0, unit: TimeUnit::Frames }
        );
        assert_eq!(
            parse_time_value("500ms").unwrap(),
            TimeValue::Absolute { value: 500.0, unit: TimeUnit::Milliseconds }
        );
    }

    #[test]
    fn test_parse_relative() {
        assert_eq!(
            parse_time_value("title@start + 0.3s").unwrap(),
            TimeValue::Relative {
                reference_id: "title".to_string(),
                anchor: TimeAnchor::Start,
                offset: 0.3,
                offset_unit: TimeUnit::Seconds,
            }
        );
        assert_eq!(
            parse_time_value("voice@50% - 10f").unwrap(),
            TimeValue::Relative {
                reference_id: "voice".to_string(),
                anchor: TimeAnchor::Percent(0.5),
                offset: -10.0,
                offset_unit: TimeUnit::Frames,
            }
        );
        assert_eq!(
            parse_time_value("step1").unwrap(),
            TimeValue::Relative {
                reference_id: "step1".to_string(),
                anchor: TimeAnchor::End,
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );
    }

    #[test]
    fn test_parse_until() {
        let dur = parse_duration_value("until:outro@start + 0.5s|2s").unwrap();
        match dur {
            DurationValue::Until { target_id, target_anchor, offset, offset_unit, min_duration } => {
                assert_eq!(target_id, "outro");
                assert_eq!(target_anchor, TimeAnchor::Start);
                assert_eq!(offset, 0.5);
                assert_eq!(offset_unit, TimeUnit::Seconds);
                assert_eq!(min_duration, Some(TimeValue::Absolute { value: 2.0, unit: TimeUnit::Seconds }));
            }
            _ => panic!("Expected until duration"),
        }
    }

    #[test]
    fn test_parse_word_anchors() {
        use crate::types::{WordSelector, WordSubAnchor};

        // Bare word.
        assert_eq!(
            parse_time_value("vo@word:hello").unwrap(),
            TimeValue::Relative {
                reference_id: "vo".to_string(),
                anchor: TimeAnchor::Word {
                    selector: WordSelector::First("hello".to_string()),
                    sub: WordSubAnchor::Start,
                },
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Occurrence + sub-anchor + offset.
        assert_eq!(
            parse_time_value("vo@word:benchmark#2~end +0.2s").unwrap(),
            TimeValue::Relative {
                reference_id: "vo".to_string(),
                anchor: TimeAnchor::Word {
                    selector: WordSelector::Nth("benchmark".to_string(), 2),
                    sub: WordSubAnchor::End,
                },
                offset: 0.2,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Hyphenated word keeps its hyphen (right-to-left offset scan).
        assert_eq!(
            parse_time_value("vo@word:new-engine").unwrap(),
            TimeValue::Relative {
                reference_id: "vo".to_string(),
                anchor: TimeAnchor::Word {
                    selector: WordSelector::First("new-engine".to_string()),
                    sub: WordSubAnchor::Start,
                },
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Trailing offset on a hyphenated word still splits.
        assert_eq!(
            parse_time_value("vo@word:new-engine +0.5s").unwrap(),
            TimeValue::Relative {
                reference_id: "vo".to_string(),
                anchor: TimeAnchor::Word {
                    selector: WordSelector::First("new-engine".to_string()),
                    sub: WordSubAnchor::Start,
                },
                offset: 0.5,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Phrases, indices, #last, midpoints.
        match parse_time_value("vo@word:\"new engine\"~50%").unwrap() {
            TimeValue::Relative { anchor: TimeAnchor::Word { selector, sub }, .. } => {
                assert_eq!(
                    selector,
                    WordSelector::Phrase(vec!["new".to_string(), "engine".to_string()])
                );
                assert_eq!(sub, WordSubAnchor::Frac(0.5));
            }
            other => panic!("expected word anchor, got {:?}", other),
        }
        match parse_time_value("vo@word:hello#last").unwrap() {
            TimeValue::Relative { anchor: TimeAnchor::Word { selector, .. }, .. } => {
                assert_eq!(selector, WordSelector::Last("hello".to_string()));
            }
            other => panic!("expected word anchor, got {:?}", other),
        }
        match parse_time_value("vo@word:12").unwrap() {
            TimeValue::Relative { anchor: TimeAnchor::Word { selector, .. }, .. } => {
                assert_eq!(selector, WordSelector::Index(12));
            }
            other => panic!("expected word anchor, got {:?}", other),
        }

        // Direct phrase anchor with quotes or unquoted.
        match parse_time_value("vo@phrase:\"zero dropped frames\" +0.2s").unwrap() {
            TimeValue::Relative { anchor: TimeAnchor::Word { selector, sub }, offset, .. } => {
                assert_eq!(selector, WordSelector::Phrase(vec!["zero".to_string(), "dropped".to_string(), "frames".to_string()]));
                assert_eq!(sub, WordSubAnchor::Start);
                assert!((offset - 0.2).abs() < 1e-6);
            }
            other => panic!("expected phrase anchor, got {:?}", other),
        }
        match parse_time_value("vo@phrase:dropped frames~end").unwrap() {
            TimeValue::Relative { anchor: TimeAnchor::Word { selector, sub }, .. } => {
                assert_eq!(selector, WordSelector::Phrase(vec!["dropped".to_string(), "frames".to_string()]));
                assert_eq!(sub, WordSubAnchor::End);
            }
            other => panic!("expected phrase anchor, got {:?}", other),
        }

        // Scoped after anchor.
        match parse_time_value("vo@after:staging@word:frames").unwrap() {
            TimeValue::Relative { anchor: TimeAnchor::WordAfter { after_node, selector, sub }, .. } => {
                assert_eq!(after_node, "staging");
                assert_eq!(selector, WordSelector::First("frames".to_string()));
                assert_eq!(sub, WordSubAnchor::Start);
            }
            other => panic!("expected word-after anchor, got {:?}", other),
        }

        // until: with a word target.
        match parse_duration_value("until:vo@word:\"and that's it\"~end | 0.4s").unwrap() {
            DurationValue::Until { target_id, target_anchor, min_duration, .. } => {
                assert_eq!(target_id, "vo");
                match target_anchor {
                    TimeAnchor::Word { selector, sub } => {
                        assert_eq!(
                            selector,
                            WordSelector::Phrase(vec![
                                "and".to_string(),
                                "that's".to_string(),
                                "it".to_string()
                            ])
                        );
                        assert_eq!(sub, WordSubAnchor::End);
                    }
                    other => panic!("expected word anchor, got {:?}", other),
                }
                assert_eq!(
                    min_duration,
                    Some(TimeValue::Absolute { value: 0.4, unit: TimeUnit::Seconds })
                );
            }
            _ => panic!("Expected until duration"),
        }

        // Malformed word selectors fail loudly.
        assert!(parse_time_value("vo@word:").is_err());
        assert!(parse_time_value("vo@word:\"unterminated").is_err());
        assert!(parse_time_value("vo@word:hello#0").is_err());
        assert!(parse_time_value("vo@word:0").is_err());
        assert!(parse_time_value("vo@word:new engine").is_err());
    }

    #[test]
    fn test_parse_animation_event_anchors() {
        assert_eq!(
            parse_time_value("card@in:end").unwrap(),
            TimeValue::Relative {
                reference_id: "card".to_string(),
                anchor: TimeAnchor::AnimationInEnd,
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );
        assert_eq!(
            parse_time_value("card@out:start").unwrap(),
            TimeValue::Relative {
                reference_id: "card".to_string(),
                anchor: TimeAnchor::AnimationOutStart,
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );
        // Offsets compose.
        assert_eq!(
            parse_time_value("card@in:end + 0.15s").unwrap(),
            TimeValue::Relative {
                reference_id: "card".to_string(),
                anchor: TimeAnchor::AnimationInEnd,
                offset: 0.15,
                offset_unit: TimeUnit::Seconds,
            }
        );
        assert_eq!(
            parse_time_value("card-1@out:start - 10f").unwrap(),
            TimeValue::Relative {
                reference_id: "card-1".to_string(),
                anchor: TimeAnchor::AnimationOutStart,
                offset: -10.0,
                offset_unit: TimeUnit::Frames,
            }
        );
        // Case-insensitive like start/end.
        assert!(matches!(
            parse_time_value("card@IN:END").unwrap(),
            TimeValue::Relative { anchor: TimeAnchor::AnimationInEnd, .. }
        ));
        // Until-targets share the grammar.
        match parse_duration_value("until:card@in:end | 0.4s").unwrap() {
            DurationValue::Until { target_anchor: TimeAnchor::AnimationInEnd, .. } => {}
            other => panic!("expected Until(AnimationInEnd), got {other:?}"),
        }
    }

    #[test]
    fn test_parse_hyphenated_ids_and_relative_expressions() {
        // Hyphenated node id with anchor and no offset
        assert_eq!(
            parse_time_value("narrator-en@start").unwrap(),
            TimeValue::Relative {
                reference_id: "narrator-en".to_string(),
                anchor: TimeAnchor::Start,
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Hyphenated id with anchor and positive offset
        assert_eq!(
            parse_time_value("card-1@start + 0.3s").unwrap(),
            TimeValue::Relative {
                reference_id: "card-1".to_string(),
                anchor: TimeAnchor::Start,
                offset: 0.3,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Hyphenated id with anchor and negative offset
        assert_eq!(
            parse_time_value("hero-title@end - 0.5s").unwrap(),
            TimeValue::Relative {
                reference_id: "hero-title".to_string(),
                anchor: TimeAnchor::End,
                offset: -0.5,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Plain hyphenated id (defaults to anchor @end, offset 0)
        assert_eq!(
            parse_time_value("card-1").unwrap(),
            TimeValue::Relative {
                reference_id: "card-1".to_string(),
                anchor: TimeAnchor::End,
                offset: 0.0,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // Plain hyphenated id with offset
        assert_eq!(
            parse_time_value("hero-title + 1s").unwrap(),
            TimeValue::Relative {
                reference_id: "hero-title".to_string(),
                anchor: TimeAnchor::End,
                offset: 1.0,
                offset_unit: TimeUnit::Seconds,
            }
        );
        assert_eq!(
            parse_time_value("card-1 - 0.2s").unwrap(),
            TimeValue::Relative {
                reference_id: "card-1".to_string(),
                anchor: TimeAnchor::End,
                offset: -0.2,
                offset_unit: TimeUnit::Seconds,
            }
        );

        // until: with hyphenated id and pipe fallback
        let dur = parse_duration_value("until:narrator-en@end|2s").unwrap();
        match dur {
            DurationValue::Until { target_id, target_anchor, offset, offset_unit, min_duration } => {
                assert_eq!(target_id, "narrator-en");
                assert_eq!(target_anchor, TimeAnchor::End);
                assert_eq!(offset, 0.0);
                assert_eq!(offset_unit, TimeUnit::Seconds);
                assert_eq!(min_duration, Some(TimeValue::Absolute { value: 2.0, unit: TimeUnit::Seconds }));
            }
            _ => panic!("Expected until duration"),
        }

        // until: with hyphenated id without pipe fallback
        let dur = parse_duration_value("until:card-1@end").unwrap();
        match dur {
            DurationValue::Until { target_id, target_anchor, offset, .. } => {
                assert_eq!(target_id, "card-1");
                assert_eq!(target_anchor, TimeAnchor::End);
                assert_eq!(offset, 0.0);
            }
            _ => panic!("Expected until duration"),
        }
    }
}
