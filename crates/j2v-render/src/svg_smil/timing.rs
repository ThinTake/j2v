use std::collections::HashMap;

/// Compiled active interval for a SMIL animation element (§19.2.6).
#[derive(Debug, Clone)]
pub struct ActiveInterval {
    pub begin: f64,
    pub simple_dur: f64, // f64::INFINITY for dur="indefinite" / "media"
    pub active_end: f64, // f64::INFINITY for indefinite repeat
    pub freeze: bool,
    pub repeat_count: Option<f64>,
}

/// Result of sampling an animation's timeline at timestamp `t`.
#[derive(Debug, Clone, Copy, Default)]
pub struct SmilSample {
    pub active: bool,
    pub frozen: bool,
    pub iteration: u32,
    /// Normalized progress in `[0.0, 1.0]` within the current simple duration.
    pub simple_progress: f64,
    /// The begin time of the winning interval (used by sandwich priority ordering).
    pub interval_begin: f64,
}

#[derive(Debug, Clone)]
pub struct TimingSpec {
    pub begin_offsets: Vec<f64>,
    pub simple_dur: f64,
    pub end_offsets: Vec<f64>,
    pub repeat_count: Option<f64>,
    pub repeat_dur: Option<f64>,
    pub freeze: bool,
}

impl TimingSpec {
    pub fn from_attrs(attrs: &HashMap<String, String>) -> Self {
        let begin_offsets = match attrs.get("begin") {
            Some(raw) => parse_time_list(raw),
            None => vec![0.0],
        };

        let simple_dur = match attrs.get("dur").map(|s| s.trim()) {
            None | Some("") | Some("indefinite") | Some("media") => f64::INFINITY,
            Some(raw) => match parse_clock_value(raw) {
                Some(v) if v > 0.0 => v,
                _ => f64::INFINITY,
            },
        };

        let end_offsets = match attrs.get("end") {
            Some(raw) => parse_time_list(raw),
            None => Vec::new(),
        };

        let repeat_count = attrs.get("repeatCount").and_then(|raw| {
            let s = raw.trim();
            if s == "indefinite" {
                Some(f64::INFINITY)
            } else {
                s.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v >= 0.0)
            }
        });

        let repeat_dur = attrs.get("repeatDur").and_then(|raw| {
            let s = raw.trim();
            if s == "indefinite" {
                Some(f64::INFINITY)
            } else {
                parse_clock_value(s).filter(|v| v.is_finite() && *v >= 0.0)
            }
        });

        let freeze = attrs
            .get("fill")
            .is_some_and(|v| v.trim() == "freeze");

        Self {
            begin_offsets,
            simple_dur,
            end_offsets,
            repeat_count,
            repeat_dur,
            freeze,
        }
    }

    pub fn compile_intervals(&self) -> Vec<ActiveInterval> {
        let mut begins = self.begin_offsets.clone();
        begins.sort_by(f64::total_cmp);

        let mut ends = self.end_offsets.clone();
        ends.sort_by(f64::total_cmp);

        let mut intervals = Vec::with_capacity(begins.len());
        for begin in begins {
            let repeat_end_dur = match (self.repeat_count, self.repeat_dur) {
                (Some(rc), Some(rd)) => mul_dur(self.simple_dur, rc).min(rd),
                (Some(rc), None) => mul_dur(self.simple_dur, rc),
                (None, Some(rd)) => rd,
                (None, None) => self.simple_dur,
            };

            let mut active_end = if repeat_end_dur.is_infinite() {
                f64::INFINITY
            } else {
                begin + repeat_end_dur
            };

            if let Some(&earliest_end) = ends.iter().find(|&&e| e >= begin) {
                active_end = active_end.min(earliest_end);
            }

            if active_end >= begin {
                intervals.push(ActiveInterval {
                    begin,
                    simple_dur: self.simple_dur,
                    active_end,
                    freeze: self.freeze,
                    repeat_count: self.repeat_count,
                });
            }
        }
        intervals
    }
}

fn mul_dur(simple_dur: f64, repeat_count: f64) -> f64 {
    if repeat_count == 0.0 {
        0.0
    } else if simple_dur.is_infinite() || repeat_count.is_infinite() {
        f64::INFINITY
    } else {
        simple_dur * repeat_count
    }
}

/// Parses semicolon-separated timing tokens, keeping resolved clock offsets
/// and gracefully ignoring `"indefinite"` or non-deterministic event/syncbase tokens.
fn parse_time_list(raw: &str) -> Vec<f64> {
    let mut out = Vec::new();
    for token in raw.split(';') {
        let t = token.trim();
        if t.is_empty() || t == "indefinite" {
            continue;
        }
        if let Some(secs) = parse_clock_value(t) {
            out.push(secs);
        }
    }
    out
}

/// Parses W3C SVG 1.0 CR §19.2.6 clock values and offset values:
/// - `Full-clock-value`: `hh:mm:ss[.fff]`
/// - `Partial-clock-value`: `mm:ss[.fff]`
/// - `Timecount-value`: `<number>(h|min|s|ms)?`
/// - Optional leading `+` or `-` for offset values.
pub fn parse_clock_value(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }

    let (sign, rest) = if let Some(r) = s.strip_prefix('-') {
        (-1.0, r.trim_start())
    } else if let Some(r) = s.strip_prefix('+') {
        (1.0, r.trim_start())
    } else {
        (1.0, s)
    };

    if rest.is_empty() {
        return None;
    }

    if rest.contains(':') {
        let parts: Vec<&str> = rest.split(':').collect();
        match parts.as_slice() {
            [hh_str, mm_str, ss_str] => {
                if hh_str.is_empty() || !hh_str.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let hh: f64 = hh_str.parse().ok()?;
                let mm = parse_two_digit_lt_60(mm_str)?;
                let ss = parse_seconds_part(ss_str)?;
                Some(sign * (hh * 3600.0 + mm * 60.0 + ss))
            }
            [mm_str, ss_str] => {
                let mm = parse_two_digit_lt_60(mm_str)?;
                let ss = parse_seconds_part(ss_str)?;
                Some(sign * (mm * 60.0 + ss))
            }
            _ => None,
        }
    } else {
        let (num_str, unit_str) = split_number_and_unit(rest)?;
        let num = parse_unsigned_decimal(num_str)?;
        let factor = match unit_str {
            "" | "s" => 1.0,
            "ms" => 0.001,
            "min" => 60.0,
            "h" => 3600.0,
            _ => return None,
        };
        let val = sign * num * factor;
        val.is_finite().then_some(val)
    }
}

fn parse_two_digit_lt_60(s: &str) -> Option<f64> {
    if s.len() != 2 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let val: u32 = s.parse().ok()?;
    (val < 60).then_some(val as f64)
}

fn parse_seconds_part(s: &str) -> Option<f64> {
    let (whole, frac_valid) = match s.split_once('.') {
        Some((w, f)) => {
            if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            (w, true)
        }
        None => (s, false),
    };
    let _ = frac_valid;
    if whole.len() != 2 || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let whole_val: u32 = whole.parse().ok()?;
    if whole_val >= 60 {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn split_number_and_unit(s: &str) -> Option<(&str, &str)> {
    let idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let (num, unit) = s.split_at(idx);
    if num.is_empty() {
        return None;
    }
    Some((num, unit))
}

fn parse_unsigned_decimal(s: &str) -> Option<f64> {
    if s.is_empty() {
        return None;
    }
    let mut has_digit = false;
    let mut dot_count = 0usize;
    for b in s.bytes() {
        if b.is_ascii_digit() {
            has_digit = true;
        } else if b == b'.' {
            dot_count += 1;
            if dot_count > 1 {
                return None;
            }
        } else {
            return None;
        }
    }
    if !has_digit {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Samples compiled intervals at time `t` (in seconds).
pub fn sample_intervals(intervals: &[ActiveInterval], t: f64) -> SmilSample {
    if !t.is_finite() || intervals.is_empty() {
        return SmilSample::default();
    }

    // Active interval wins; if multiple overlap, the latest begin wins.
    let active_iv = intervals
        .iter()
        .filter(|iv| t >= iv.begin && t < iv.active_end)
        .max_by(|a, b| a.begin.total_cmp(&b.begin));

    if let Some(iv) = active_iv {
        let (iteration, simple_progress) = if iv.simple_dur.is_infinite() || iv.simple_dur <= 0.0 {
            (0, 0.0)
        } else {
            let elapsed = (t - iv.begin).max(0.0);
            let ratio = elapsed / iv.simple_dur;
            let iter = ratio.floor().max(0.0) as u32;
            let prog = (ratio - iter as f64).clamp(0.0, 1.0);
            (iter, prog)
        };
        return SmilSample {
            active: true,
            frozen: false,
            iteration,
            simple_progress,
            interval_begin: iv.begin,
        };
    }

    // Otherwise check the most recent ended interval with fill="freeze".
    let frozen_iv = intervals
        .iter()
        .filter(|iv| t >= iv.active_end && iv.begin <= t && iv.freeze)
        .max_by(|a, b| {
            a.active_end
                .total_cmp(&b.active_end)
                .then_with(|| a.begin.total_cmp(&b.begin))
        });

    if let Some(iv) = frozen_iv {
        let (iteration, simple_progress) = if iv.simple_dur.is_infinite() || iv.simple_dur <= 0.0 {
            (0, 0.0)
        } else {
            let frozen_time = (iv.active_end - iv.begin).max(0.0);
            let ratio = frozen_time / iv.simple_dur;
            let rounded = ratio.round();
            if frozen_time > 0.0 && (ratio - rounded).abs() < 1e-9 && rounded >= 1.0 {
                let k = rounded as u32;
                (k.saturating_sub(1), 1.0)
            } else {
                let iter = ratio.floor().max(0.0) as u32;
                let prog = (ratio - iter as f64).clamp(0.0, 1.0);
                (iter, prog)
            }
        };
        return SmilSample {
            active: false,
            frozen: true,
            iteration,
            simple_progress,
            interval_begin: iv.begin,
        };
    }

    SmilSample::default()
}
