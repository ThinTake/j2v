use crate::types::{DurationValue, TimeAnchor, TimeUnit, TimeValue};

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
