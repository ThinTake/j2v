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

fn parse_relative_components(s: &str) -> Result<(String, TimeAnchor, f64, TimeUnit), String> {
    // Relative format: <id>[@<anchor>][ +- <offset><unit>]
    // Find sign if any: '+' or '-' (not preceded by 'e' or 'E' in float)
    let mut split_idx = None;
    let mut sign = 1.0;

    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if (c == '+' || c == '-') && i > 0 {
            split_idx = Some(i);
            if c == '-' {
                sign = -1.0;
            }
            break;
        }
    }

    let (base_part, offset, offset_unit) = if let Some(idx) = split_idx {
        let base = s[..idx].trim();
        let off_str = s[idx + 1..].trim();
        if off_str.is_empty() {
            return Err("Empty offset in relative time".to_string());
        }
        let (num_str, unit) = if off_str.ends_with("ms") {
            (&off_str[..off_str.len() - 2], TimeUnit::Milliseconds)
        } else if off_str.ends_with('s') {
            (&off_str[..off_str.len() - 1], TimeUnit::Seconds)
        } else if off_str.ends_with('m') {
            (&off_str[..off_str.len() - 1], TimeUnit::Minutes)
        } else if off_str.ends_with('f') {
            (&off_str[..off_str.len() - 1], TimeUnit::Frames)
        } else {
            return Err(format!("Missing or unknown unit in offset: '{}'", off_str));
        };

        let val = num_str.trim().parse::<f64>().map_err(|e| e.to_string())?;
        (base, sign * val, unit)
    } else {
        (s.trim(), 0.0, TimeUnit::Seconds)
    };

    // Now parse base_part: <id>[@<anchor>]
    let (id, anchor) = if let Some(at_idx) = base_part.find('@') {
        let id = base_part[..at_idx].trim().to_string();
        let anchor_str = base_part[at_idx + 1..].trim();
        let anchor = if anchor_str.eq_ignore_ascii_case("start") {
            TimeAnchor::Start
        } else if anchor_str.eq_ignore_ascii_case("end") {
            TimeAnchor::End
        } else if anchor_str.ends_with('%') {
            let pct = anchor_str[..anchor_str.len() - 1]
                .trim()
                .parse::<f64>()
                .map_err(|e| format!("Invalid percentage anchor: {}", e))?
                / 100.0;
            TimeAnchor::Percent(pct)
        } else {
            return Err(format!("Unknown anchor: '{}'", anchor_str));
        };
        (id, anchor)
    } else {
        (base_part.to_string(), TimeAnchor::End) // default anchor is @end
    };

    if id.is_empty() {
        return Err("Empty reference id".to_string());
    }

    Ok((id, anchor, offset, offset_unit))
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
}
