use std::collections::HashMap;

const MAX_INTERVALS_PER_TRACK: usize = 256;

/// Synchronized timing event for SMIL syncbase references (§19.2.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncEvent {
    Begin,
    End,
    Repeat(u32),
}

/// Parsed single timing token from `begin` / `end` lists (§19.2.6).
#[derive(Debug, Clone, PartialEq)]
pub enum TimeSpec {
    Offset(f64),
    Syncbase {
        id: String,
        event: SyncEvent,
        offset: f64,
    },
    Indefinite,
    Unresolved,
}

/// Behavior when a new begin time arrives while/after a previous interval (§19.2.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RestartMode {
    #[default]
    Always,
    WhenNotActive,
    Never,
}

impl RestartMode {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            Some("whenNotActive") => Self::WhenNotActive,
            Some("never") => Self::Never,
            _ => Self::Always,
        }
    }
}

/// Compiled active interval for a SMIL animation element (§19.2.6).
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveInterval {
    pub begin: f64,
    pub simple_dur: f64,  // f64::INFINITY for dur="indefinite" / "media"
    /// Natural repeat/end active duration before `min` extension (for clamping hold frames).
    pub content_dur: f64, // f64::INFINITY if natural active duration is infinite
    pub active_end: f64,  // f64::INFINITY for indefinite repeat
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
    pub anim_id: Option<String>,
    pub begin_specs: Vec<TimeSpec>,
    pub end_specs: Vec<TimeSpec>,
    pub simple_dur: f64,
    pub dur_valid: bool,
    pub repeat_count: Option<f64>,
    pub repeat_dur: Option<f64>,
    pub min_dur: f64,
    pub max_dur: f64,
    pub restart: RestartMode,
    pub freeze: bool,
}

impl TimingSpec {
    pub fn from_attrs(attrs: &HashMap<String, String>) -> Self {
        let anim_id = attrs
            .get("id")
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let begin_specs = match attrs.get("begin") {
            Some(raw) => parse_time_spec_list(raw),
            None => vec![TimeSpec::Offset(0.0)],
        };

        let mut dur_valid = true;
        let simple_dur = match attrs.get("dur").map(|s| s.trim()) {
            None | Some("") | Some("indefinite") | Some("media") => f64::INFINITY,
            Some(raw) => match parse_clock_value(raw) {
                Some(v) if v > 0.0 => v,
                _ => {
                    dur_valid = false;
                    0.0
                }
            },
        };

        let end_specs = match attrs.get("end") {
            Some(raw) => parse_time_spec_list(raw),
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

        // §19.2.6 min / max clamping: ignore both if min > max.
        let parsed_min = attrs
            .get("min")
            .and_then(|raw| {
                let s = raw.trim();
                if s == "media" {
                    Some(0.0)
                } else {
                    parse_clock_value(s).filter(|v| v.is_finite() && *v >= 0.0)
                }
            })
            .unwrap_or(0.0);

        let parsed_max = attrs
            .get("max")
            .and_then(|raw| {
                let s = raw.trim();
                if s == "indefinite" || s == "media" {
                    Some(f64::INFINITY)
                } else {
                    parse_clock_value(s).filter(|v| v.is_finite() && *v > 0.0)
                }
            })
            .unwrap_or(f64::INFINITY);

        let (min_dur, max_dur) = if parsed_min > parsed_max {
            (0.0, f64::INFINITY)
        } else {
            (parsed_min, parsed_max)
        };

        let restart = RestartMode::parse(attrs.get("restart").map(String::as_str));

        let freeze = attrs
            .get("fill")
            .is_some_and(|v| v.trim() == "freeze");

        Self {
            anim_id,
            begin_specs,
            end_specs,
            simple_dur,
            dur_valid,
            repeat_count,
            repeat_dur,
            min_dur,
            max_dur,
            restart,
            freeze,
        }
    }

    /// Compiles intervals for an isolated element (using only offset begins/ends).
    pub fn compile_intervals(&self) -> Vec<ActiveInterval> {
        let begins: Vec<f64> = self
            .begin_specs
            .iter()
            .filter_map(|s| match s {
                TimeSpec::Offset(v) => Some(*v),
                _ => None,
            })
            .collect();
        let ends: Vec<f64> = self
            .end_specs
            .iter()
            .filter_map(|s| match s {
                TimeSpec::Offset(v) => Some(*v),
                _ => None,
            })
            .collect();
        self.build_intervals_from_times(begins, ends)
    }

    fn build_intervals_from_times(
        &self,
        mut begins: Vec<f64>,
        mut ends: Vec<f64>,
    ) -> Vec<ActiveInterval> {
        if !self.dur_valid {
            return Vec::new();
        }
        begins.retain(|v| v.is_finite());
        begins.sort_by(f64::total_cmp);
        begins.dedup_by(|a, b| (*a - *b).abs() < 1e-12);

        ends.retain(|v| v.is_finite());
        ends.sort_by(f64::total_cmp);

        let mut intervals: Vec<ActiveInterval> = Vec::with_capacity(begins.len().min(MAX_INTERVALS_PER_TRACK));
        for begin in begins {
            if intervals.len() >= MAX_INTERVALS_PER_TRACK {
                break;
            }
            if let Some(last) = intervals.last_mut() {
                match self.restart {
                    RestartMode::Never => break,
                    RestartMode::WhenNotActive => {
                        if begin < last.active_end {
                            continue;
                        }
                    }
                    RestartMode::Always => {
                        if begin < last.active_end {
                            // Interrupt currently active interval when restarted.
                            last.active_end = begin;
                        }
                    }
                }
            }

            let repeat_end_dur = match (self.repeat_count, self.repeat_dur) {
                (Some(rc), Some(rd)) => mul_dur(self.simple_dur, rc).min(rd),
                (Some(rc), None) => mul_dur(self.simple_dur, rc),
                (None, Some(rd)) => rd,
                (None, None) => self.simple_dur,
            };

            let first_end_dur = ends
                .iter()
                .find(|&&e| e >= begin)
                .map(|&e| (e - begin).max(0.0))
                .unwrap_or(f64::INFINITY);

            let content_dur = repeat_end_dur.min(first_end_dur);
            let clamped_dur = content_dur.clamp(self.min_dur, self.max_dur);

            let active_end = if clamped_dur.is_infinite() {
                f64::INFINITY
            } else {
                begin + clamped_dur
            };

            if active_end >= begin {
                intervals.push(ActiveInterval {
                    begin,
                    simple_dur: self.simple_dur,
                    content_dur,
                    active_end,
                    freeze: self.freeze,
                    repeat_count: self.repeat_count,
                });
            }
        }
        intervals
    }
}

/// Multi-pass fixed-point syncbase DAG solver (§19.2.6) with cycle protection.
pub fn solve_syncbase_timings(specs: &[TimingSpec]) -> Vec<Vec<ActiveInterval>> {
    let n = specs.len();
    let mut solved: Vec<Vec<ActiveInterval>> = vec![Vec::new(); n];
    if n == 0 {
        return solved;
    }

    let mut id_to_indices: HashMap<&str, Vec<usize>> = HashMap::new();
    for (idx, spec) in specs.iter().enumerate() {
        if let Some(ref id) = spec.anim_id {
            id_to_indices.entry(id.as_str()).or_default().push(idx);
        }
    }

    let max_iters = (n + 2).min(256);
    for _pass in 0..max_iters {
        let mut changed = false;
        for idx in 0..n {
            let spec = &specs[idx];
            let begins = resolve_spec_list(&spec.begin_specs, &id_to_indices, &solved);
            let ends = resolve_spec_list(&spec.end_specs, &id_to_indices, &solved);
            let next = spec.build_intervals_from_times(begins, ends);
            if next != solved[idx] {
                solved[idx] = next;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }

    solved
}

fn resolve_spec_list(
    list: &[TimeSpec],
    id_to_indices: &HashMap<&str, Vec<usize>>,
    solved: &[Vec<ActiveInterval>],
) -> Vec<f64> {
    let mut out = Vec::new();
    for item in list {
        match item {
            TimeSpec::Offset(v) => out.push(*v),
            TimeSpec::Syncbase { id, event, offset } => {
                if let Some(indices) = id_to_indices.get(id.as_str()) {
                    for &dep_idx in indices {
                        for iv in &solved[dep_idx] {
                            if out.len() >= MAX_INTERVALS_PER_TRACK * 2 {
                                return out;
                            }
                            match event {
                                SyncEvent::Begin => {
                                    if iv.begin.is_finite() {
                                        out.push(iv.begin + offset);
                                    }
                                }
                                SyncEvent::End => {
                                    if iv.active_end.is_finite() {
                                        out.push(iv.active_end + offset);
                                    }
                                }
                                SyncEvent::Repeat(n) => {
                                    if *n >= 1 && iv.simple_dur.is_finite() && iv.simple_dur > 0.0 {
                                        let rep_t = iv.begin + (*n as f64) * iv.simple_dur;
                                        if rep_t < iv.active_end - 1e-9 {
                                            out.push(rep_t + offset);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            TimeSpec::Indefinite | TimeSpec::Unresolved => {}
        }
    }
    out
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

/// Parses semicolon-separated timing tokens (`Offset`, `Syncbase`, `Indefinite`,
/// and graceful `Unresolved` for interactive event/wallclock/accessKey tokens).
pub fn parse_time_spec_list(raw: &str) -> Vec<TimeSpec> {
    let mut out = Vec::new();
    for token in raw.split(';') {
        let t = token.trim();
        if t.is_empty() {
            continue;
        }
        out.push(parse_time_spec_token(t));
    }
    out
}

fn parse_time_spec_token(token: &str) -> TimeSpec {
    let t = token.trim();
    if t == "indefinite" {
        return TimeSpec::Indefinite;
    }
    if let Some(secs) = parse_clock_value(t) {
        return TimeSpec::Offset(secs);
    }

    // Non-deterministic DOM / wallclock / accessKey markers degrade cleanly to Unresolved.
    if t.starts_with("wallclock(") || t.starts_with("accessKey(") {
        return TimeSpec::Unresolved;
    }

    // Syncbase format: `<id>.begin[+/-offset]`, `<id>.end[+/-offset]`, `<id>.repeat(n)[+/-offset]`
    if let Some(sync) = parse_syncbase_token(t) {
        return sync;
    }

    TimeSpec::Unresolved
}

fn parse_syncbase_token(t: &str) -> Option<TimeSpec> {
    let dot_idx = t.find('.')?;
    let id = t[..dot_idx].trim();
    if id.is_empty() || !id.bytes().all(is_id_char) {
        return None;
    }
    let after_dot = t[dot_idx + 1..].trim_start();

    let (event, remainder) = if let Some(rest) = after_dot.strip_prefix("begin") {
        (SyncEvent::Begin, rest)
    } else if let Some(rest) = after_dot.strip_prefix("end") {
        (SyncEvent::End, rest)
    } else if let Some(rest) = after_dot.strip_prefix("repeat(") {
        let close = rest.find(')')?;
        let n_str = rest[..close].trim();
        let n: u32 = n_str.parse().ok()?;
        (SyncEvent::Repeat(n), &rest[close + 1..])
    } else {
        return None;
    };

    let rem = remainder.trim();
    if rem.is_empty() {
        return Some(TimeSpec::Syncbase {
            id: id.to_string(),
            event,
            offset: 0.0,
        });
    }

    // Trailing +/- clock offset (e.g. `+0.5s`, `-250ms`, `+ 1s`).
    if rem.starts_with('+') || rem.starts_with('-') {
        let offset = parse_clock_value(rem)?;
        return Some(TimeSpec::Syncbase {
            id: id.to_string(),
            event,
            offset,
        });
    }

    None
}

fn is_id_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b':'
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
    match s.split_once('.') {
        Some((w, f)) => {
            if f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            check_seconds_whole(w)?;
        }
        None => check_seconds_whole(s)?,
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn check_seconds_whole(whole: &str) -> Option<()> {
    if whole.len() != 2 || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let whole_val: u32 = whole.parse().ok()?;
    (whole_val < 60).then_some(())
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

fn eval_iteration_and_progress(simple_dur: f64, elapsed: f64, at_end: bool) -> (u32, f64) {
    if simple_dur.is_infinite() || simple_dur <= 0.0 {
        return (0, 0.0);
    }
    let ratio = (elapsed / simple_dur).max(0.0);
    if at_end {
        let rounded = ratio.round();
        if elapsed > 0.0 && (ratio - rounded).abs() < 1e-9 && rounded >= 1.0 {
            let k = rounded as u32;
            return (k.saturating_sub(1), 1.0);
        }
    }
    let iter = ratio.floor().max(0.0) as u32;
    let prog = (ratio - iter as f64).clamp(0.0, 1.0);
    (iter, prog)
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
        let elapsed = (t - iv.begin).max(0.0);
        // If `min` extended active_end past natural content_dur, hold the end state while remaining active.
        let (iteration, simple_progress) = if iv.content_dur.is_finite() && elapsed >= iv.content_dur {
            eval_iteration_and_progress(iv.simple_dur, iv.content_dur, true)
        } else {
            eval_iteration_and_progress(iv.simple_dur, elapsed, false)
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
        let elapsed_end = (iv.active_end - iv.begin).max(0.0);
        let sample_elapsed = if iv.content_dur.is_finite() {
            elapsed_end.min(iv.content_dur)
        } else {
            elapsed_end
        };
        let (iteration, simple_progress) =
            eval_iteration_and_progress(iv.simple_dur, sample_elapsed, true);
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
