//! `<captions>` node — timed subtitle pills with karaoke word highlighting.
//!
//! Port of `packages/core/src/nodes/captions.ts` + `captions/parse.ts`.
//! Cue sources: inline `attrs.cues` (primary in the offline renderer) and
//! `attrs.src` (`.srt`/`.vtt` read from the local filesystem; remote URLs
//! are unsupported offline and render nothing). File content wins over
//! inline cues when both are present, mirroring the TS precedence.
//!
//! Cue timing is read on node-local time. The TS `audioId` narrator binding
//! has no instance registry to resolve against here, so it falls back to
//! node-local timing (the TS fallback when no narrator matches).
//!
//! Rendering mirrors the TS DOM: one `rgba(0,0,0,0.65)` pill per active cue
//! (`10px` radius, `8px`/`18px` padding), up to `maxLines` cues stacked
//! bottom-center with an `8px` gap. Karaoke mode colors the current word
//! with `highlightColor` at weight 800, dims unspoken words to 45% alpha.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use j2v_types::values::Color as J2vColor;
use j2v_types::WordTiming;
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect};

use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, TextRenderParams};

// ---------------------------------------------------------------------------
// Attr helpers
// ---------------------------------------------------------------------------

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| {
        if let Some(n) = v.as_f64() {
            Some(n)
        } else if let Some(s) = v.as_str() {
            s.trim().parse::<f64>().ok()
        } else {
            None
        }
    })
}

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn attr_bool(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<bool> {
    attrs.get(key).and_then(|v| v.as_bool())
}

fn parse_color_opt(s: &str) -> Option<Color4f> {
    J2vColor::from_hex(s)
        .or_else(|| J2vColor::from_rgb_str(s))
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
}

// ---------------------------------------------------------------------------
// Caption model (parity with captions/parse.ts)
// ---------------------------------------------------------------------------

/// A word with cue-relative timings (seconds from cue start).
#[derive(Debug, Clone, PartialEq)]
pub struct CaptionWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
}

/// A timed cue (seconds from captions-node start).
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    pub start: f64,
    pub end: f64,
    pub lines: Vec<String>,
    pub words: Vec<CaptionWord>,
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// `HH:MM:SS,mmm` (SRT) or `HH:MM:SS.mmm` / `MM:SS.mmm` (VTT).
pub fn parse_timestamp(raw: &str) -> Option<f64> {
    let t = raw.trim();
    let (head, frac) = t.rsplit_once([',', '.'])?;
    if frac.is_empty() || frac.len() > 3 || !frac.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parts: Vec<&str> = head.split(':').collect();
    let (h, m, s) = match parts.as_slice() {
        [mm, ss] => (0u64, mm.parse::<u64>().ok()?, ss.parse::<u64>().ok()?),
        [hh, mm, ss] => (
            hh.parse::<u64>().ok()?,
            mm.parse::<u64>().ok()?,
            ss.parse::<u64>().ok()?,
        ),
        _ => return None,
    };
    if m > 59 || s > 59 {
        return None;
    }
    let ms: u64 = if frac.len() == 3 {
        frac.parse().ok()?
    } else {
        let scale = 10u64.pow(3 - frac.len() as u32);
        frac.parse::<u64>().ok()? * scale
    };
    Some(h as f64 * 3600.0 + m as f64 * 60.0 + s as f64 + ms as f64 / 1000.0)
}

/// Strip VTT voice spans, classes and timestamp tags; unescape entities.
fn strip_vtt_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let after = &rest[lt + 1..];
        match after.find('>') {
            Some(gt) => rest = &after[gt + 1..],
            None => {
                out.push_str(&rest[lt..]);
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .trim()
        .to_string()
}

/// Split caption text into display lines on newlines / `<br>` tags.
fn split_caption_lines(text: &str) -> Vec<String> {
    // Normalize <br>, <br/>, <br /> (any case) to newlines.
    let mut norm = String::with_capacity(text.len());
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<'
            && text[i..].len() >= 4
            && text[i + 1..].to_ascii_lowercase().starts_with("br")
        {
            if let Some(gt) = text[i..].find('>') {
                norm.push('\n');
                i += gt + 1;
                continue;
            }
        }
        norm.push(bytes[i] as char);
        i += 1;
    }
    norm.split('\n')
        .map(strip_vtt_tags)
        .filter(|l| !l.is_empty())
        .collect()
}

/// Evenly distribute words across a cue duration (SRT fallback).
pub fn distribute_words(text: &str, duration: f64) -> Vec<CaptionWord> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() || duration <= 0.0 {
        return vec![];
    }
    let per = duration / tokens.len() as f64;
    tokens
        .iter()
        .enumerate()
        .map(|(i, t)| CaptionWord {
            text: t.to_string(),
            start: round3(i as f64 * per),
            end: round3((i + 1) as f64 * per),
        })
        .collect()
}

/// Extract word timings from VTT inline timestamps
/// (`<00:00.000>hello <00:00.400>world`).
pub fn extract_vtt_words(raw: &str, cue_start: f64, cue_end: f64) -> Vec<CaptionWord> {
    // Split keeping `<MM:...>` tags.
    let mut parts: Vec<&str> = Vec::new();
    let mut rest = raw;
    while !rest.is_empty() {
        if let Some(lt) = rest.find('<') {
            if lt > 0 {
                parts.push(&rest[..lt]);
                rest = &rest[lt..];
            }
            match rest.find('>') {
                Some(gt) => {
                    parts.push(&rest[..=gt]);
                    rest = &rest[gt + 1..];
                }
                None => {
                    parts.push(rest);
                    break;
                }
            }
        } else {
            parts.push(rest);
            break;
        }
    }

    let mut words: Vec<CaptionWord> = Vec::new();
    let mut cursor = cue_start;
    let mut pending: Option<(String, f64)> = None;
    let flush = |end: f64,
                     pending: &mut Option<(String, f64)>,
                     words: &mut Vec<CaptionWord>| {
        if let Some((text, start)) = pending.take() {
            if !text.trim().is_empty() {
                words.push(CaptionWord {
                    text: text.trim().to_string(),
                    start: round3(start - cue_start),
                    end: round3(end - cue_start),
                });
            }
        }
    };
    for part in parts {
        let is_ts = part.starts_with('<')
            && part.ends_with('>')
            && part.len() >= 8
            && part.as_bytes()[1].is_ascii_digit()
            && part.as_bytes()[2].is_ascii_digit()
            && part[3..].contains(':');
        if is_ts {
            if let Some(t) = parse_timestamp(&part[1..part.len() - 1]) {
                flush(t, &mut pending, &mut words);
                cursor = t;
            }
        } else {
            let clean = strip_vtt_tags(part);
            if clean.is_empty() {
                continue;
            }
            match &mut pending {
                Some((text, _)) => {
                    if !text.ends_with(' ') && !clean.starts_with(' ') {
                        text.push(' ');
                    }
                    text.push_str(&clean);
                }
                None => pending = Some((clean, cursor)),
            }
        }
    }
    flush(cue_end, &mut pending, &mut words);
    words
}

fn finalize_cue(start: f64, end: f64, raw_lines: &[String], from_vtt: bool) -> Cue {
    let text = raw_lines.join("\n");
    let lines = split_caption_lines(&text);
    let has_inline_ts = text.contains("<") && {
        let mut found = false;
        let mut r = text.as_str();
        while let Some(lt) = r.find('<') {
            let a = &r[lt + 1..];
            if a.len() >= 3
                && a.as_bytes()[0].is_ascii_digit()
                && a.as_bytes()[1].is_ascii_digit()
                && a[2..].starts_with(':')
            {
                found = true;
                break;
            }
            r = &a[1.min(a.len())..];
        }
        found
    };
    let words = if from_vtt && has_inline_ts {
        extract_vtt_words(&text, start, end)
    } else {
        distribute_words(&lines.join(" "), end - start)
    };
    Cue { start, end, lines, words }
}

/// Builds cues from narrator-bound word timings (cue-less `audioId` mode).
/// Groups words into sentence-ish cues capped at `max_words` words: a cue
/// ends at `.`/`!`/`?` or when the cap is reached. Spans stay in the same
/// clock the input words use (captions-local after bake-time binding).
pub fn words_to_cues(words: &[CaptionWord], max_words: usize) -> Vec<Cue> {
    let max_words = max_words.max(1);
    let mut cues = Vec::new();
    let mut buf: Vec<&CaptionWord> = Vec::new();
    for w in words {
        if w.end <= 0.0 {
            continue;
        }
        buf.push(w);
        let ends_sentence = w
            .text
            .chars()
            .last()
            .map(|c| matches!(c, '.' | '!' | '?'))
            .unwrap_or(false);
        if ends_sentence || buf.len() >= max_words {
            if let Some(cue) = words_group_to_cue(&buf) {
                cues.push(cue);
            }
            buf.clear();
        }
    }
    if !buf.is_empty() {
        if let Some(cue) = words_group_to_cue(&buf) {
            cues.push(cue);
        }
    }
    cues
}

fn words_group_to_cue(buf: &[&CaptionWord]) -> Option<Cue> {
    if buf.is_empty() {
        return None;
    }
    let start = buf.first().unwrap().start.max(0.0);
    let end = buf.last().unwrap().end.max(start + 0.001);
    let lines = vec![buf
        .iter()
        .map(|w| w.text.as_str())
        .collect::<Vec<_>>()
        .join(" ")];
    if lines[0].trim().is_empty() {
        return None;
    }
    let dur = (end - start).max(0.001);
    let words = buf
        .iter()
        .map(|w| CaptionWord {
            text: w.text.clone(),
            start: round3((w.start - start).max(0.0)),
            end: round3((w.end - start).max(0.0).min(dur)),
        })
        .collect();
    Some(Cue {
        start: round3(start),
        end: round3(end),
        lines,
        words,
    })
}

fn caption_token_key(token: &str) -> String {
    token
        .trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

/// Upgrades explicit cue word timings using narrator-bound spans (`bound` in
/// captions-local seconds). Cue tokens are matched against the bound table
/// with a monotonic greedy walk (duplicates stay ordered); unmatched tokens
/// are interpolated inside the cue window. Cue boundaries are preserved.
pub fn retime_cues_with_words(cues: &[Cue], bound: &[CaptionWord]) -> Vec<Cue> {
    if bound.is_empty() {
        return cues.to_vec();
    }
    let keys: Vec<String> = bound.iter().map(|w| caption_token_key(&w.text)).collect();
    let mut cursor = 0usize;
    cues.iter()
        .map(|cue| {
            let (words, next) = retime_one_cue(cue, bound, &keys, cursor);
            cursor = next;
            Cue {
                start: cue.start,
                end: cue.end,
                lines: cue.lines.clone(),
                words,
            }
        })
        .collect()
}

fn retime_one_cue(
    cue: &Cue,
    bound: &[CaptionWord],
    keys: &[String],
    mut cursor: usize,
) -> (Vec<CaptionWord>, usize) {
    let tokens: Vec<String> = cue
        .lines
        .join(" ")
        .split_whitespace()
        .map(|t| t.to_string())
        .collect();
    if tokens.is_empty() {
        return (cue.words.clone(), cursor);
    }
    let mut slots: Vec<Option<(f64, f64)>> = vec![None; tokens.len()];
    for (i, tok) in tokens.iter().enumerate() {
        let k = caption_token_key(tok);
        if k.is_empty() {
            continue;
        }
        if let Some(rel) = keys[cursor..].iter().position(|bk| *bk == k) {
            let bi = cursor + rel;
            let s = bound[bi].start.clamp(cue.start, cue.end);
            let e = bound[bi].end.clamp(cue.start, cue.end).max(s);
            slots[i] = Some((s, e));
            cursor = bi + 1;
        }
    }
    // Interpolate unmatched tokens inside the cue window.
    let mut out = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if let Some((s, e)) = slots[i] {
            out.push(CaptionWord {
                text: tokens[i].clone(),
                start: round3((s - cue.start).max(0.0)),
                end: round3((e - cue.start).max(0.0)),
            });
            i += 1;
            continue;
        }
        let mut j = i;
        while j < tokens.len() && slots[j].is_none() {
            j += 1;
        }
        let lo = if i == 0 {
            cue.start
        } else {
            slots[i - 1].map(|(_, e)| e).unwrap_or(cue.start)
        };
        let hi = if j < tokens.len() {
            slots[j].map(|(s, _)| s).unwrap_or(cue.end)
        } else {
            cue.end
        };
        let n = (j - i) as f64;
        for (k, idx) in (i..j).enumerate() {
            let s = lo + (hi - lo) * k as f64 / n;
            let e = lo + (hi - lo) * (k + 1) as f64 / n;
            out.push(CaptionWord {
                text: tokens[idx].clone(),
                start: round3((s - cue.start).max(0.0)),
                end: round3((e - cue.start).max(0.0)),
            });
        }
        i = j;
    }
    (out, cursor)
}

/// Converts injected [`WordTiming`] spans (bake-time bound from `audioId`)
/// into cue-relative [`CaptionWord`] spans for the painter.
pub fn bound_words_to_caption_words(words: &[WordTiming]) -> Vec<CaptionWord> {
    words
        .iter()
        .filter(|w| w.end > 0.0)
        .map(|w| CaptionWord {
            text: w.text.clone(),
            start: w.start.max(0.0),
            end: w.end.max(0.0),
        })
        .collect()
}
/// Parse SubRip (`.srt`) content.
pub fn parse_srt(input: &str) -> Vec<Cue> {
    let norm = input.replace("\r\n", "\n").replace('\r', "\n");
    // Split on blank lines.
    let mut blocks: Vec<String> = Vec::new();
    let mut cur = String::new();
    for line in norm.split('\n') {
        if line.trim().is_empty() {
            if !cur.trim().is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
        } else {
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(line);
        }
    }
    if !cur.trim().is_empty() {
        blocks.push(cur);
    }

    let mut cues = Vec::new();
    for block in blocks {
        let mut lines: Vec<&str> = block.split('\n').collect();
        lines.retain(|l| !l.trim().is_empty());
        if lines.is_empty() {
            continue;
        }
        if lines[0].trim().bytes().all(|b| b.is_ascii_digit()) {
            lines.remove(0);
        }
        if lines.is_empty() {
            continue;
        }
        let arrow = match lines[0].find("-->") {
            Some(i) => i,
            None => continue,
        };
        let (ls, rs) = lines[0].split_at(arrow);
        let start = match parse_timestamp(ls) {
            Some(t) => t,
            None => continue,
        };
        let end_token = rs[3..].split_whitespace().next().unwrap_or("");
        let end = match parse_timestamp(end_token) {
            Some(t) => t,
            None => continue,
        };
        if end <= start {
            continue;
        }
        let text_lines: Vec<String> = lines[1..].iter().map(|s| s.to_string()).collect();
        if text_lines.iter().all(|l| l.trim().is_empty()) {
            continue;
        }
        cues.push(finalize_cue(start, end, &text_lines, false));
    }
    cues.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    cues
}

/// Parse WebVTT (`.vtt`) content.
pub fn parse_vtt(input: &str) -> Vec<Cue> {
    let norm = input
        .strip_prefix('\u{FEFF}')
        .unwrap_or(input)
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    let mut i = 0;
    if !lines.is_empty() && lines[0].trim().starts_with("WEBVTT") {
        i += 1;
    }
    while i < lines.len() && lines[i].trim().is_empty() {
        i += 1;
    }
    let mut cues = Vec::new();
    while i < lines.len() {
        let head = lines[i].trim();
        if head.starts_with("NOTE") || head.starts_with("STYLE") || head.starts_with("REGION") {
            i += 1;
            while i < lines.len() && !lines[i].trim().is_empty() {
                i += 1;
            }
            while i < lines.len() && lines[i].trim().is_empty() {
                i += 1;
            }
            continue;
        }
        if head.is_empty() {
            i += 1;
            continue;
        }
        let mut timing = head.to_string();
        if !timing.contains("-->") {
            i += 1;
            if i >= lines.len() {
                break;
            }
            timing = lines[i].trim().to_string();
        }
        let arrow = match timing.find("-->") {
            Some(a) => a,
            None => {
                while i < lines.len() && !lines[i].trim().is_empty() {
                    i += 1;
                }
                continue;
            }
        };
        let start = match parse_timestamp(timing[..arrow].trim()) {
            Some(t) => t,
            None => {
                while i < lines.len() && !lines[i].trim().is_empty() {
                    i += 1;
                }
                continue;
            }
        };
        let end_token = timing[arrow + 3..].split_whitespace().next().unwrap_or("");
        let end = match parse_timestamp(end_token) {
            Some(t) => t,
            None => {
                while i < lines.len() && !lines[i].trim().is_empty() {
                    i += 1;
                }
                continue;
            }
        };
        if end <= start {
            while i < lines.len() && !lines[i].trim().is_empty() {
                i += 1;
            }
            continue;
        }
        i += 1;
        let mut text_lines: Vec<String> = Vec::new();
        while i < lines.len() && !lines[i].trim().is_empty() {
            text_lines.push(lines[i].to_string());
            i += 1;
        }
        if !text_lines.iter().all(|l| l.trim().is_empty()) {
            cues.push(finalize_cue(start, end, &text_lines, true));
        }
        while i < lines.len() && lines[i].trim().is_empty() {
            i += 1;
        }
    }
    cues.sort_by(|a, b| a.start.partial_cmp(&b.start).unwrap_or(std::cmp::Ordering::Equal));
    cues
}

/// Parse caption file content, auto-detecting the format (`hint` is a file
/// extension like `.srt` / `.vtt`).
pub fn parse_captions(input: &str, hint: Option<&str>) -> Vec<Cue> {
    match hint.map(|h| h.to_ascii_lowercase()).as_deref() {
        Some("vtt") | Some(".vtt") => parse_vtt(input),
        Some("srt") | Some(".srt") => parse_srt(input),
        _ if input.trim_start_matches('\u{FEFF}').starts_with("WEBVTT") => parse_vtt(input),
        _ => parse_srt(input),
    }
}

// ---------------------------------------------------------------------------
// Inline cues + file loading
// ---------------------------------------------------------------------------

fn cue_time_value(v: &serde_json::Value, fps: f32) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    v.as_str()
        .map(|s| j2v_animation::interpolate::parse_time_secs(s, fps) as f64)
}

/// Convert inline `attrs.cues` to runtime cues (even word split, like the TS
/// `inlineCuesToRuntime`: `end ?? start + (duration ?? 2s)`).
pub fn inline_cues_to_runtime(
    raw_cues: &[serde_json::Value],
    fps: f32,
) -> Vec<Cue> {
    raw_cues
        .iter()
        .filter_map(|c| {
            let text = c.get("text")?.as_str()?;
            if text.is_empty() {
                return None;
            }
            let start = c.get("start").and_then(|v| cue_time_value(v, fps)).unwrap_or(0.0);
            let end = match c.get("end") {
                Some(v) => cue_time_value(v, fps).unwrap_or(start + 2.0),
                None => {
                    let dur = c
                        .get("duration")
                        .and_then(|v| cue_time_value(v, fps))
                        .unwrap_or(2.0);
                    start + dur
                }
            };
            let end = end.max(start + 0.001);
            let lines = split_caption_lines(text);
            if lines.is_empty() {
                return None;
            }
            let dur = (end - start).max(0.001);
            let joined = lines.join(" ");
            let tokens: Vec<&str> = joined.split_whitespace().collect();
            let words = tokens
                .iter()
                .enumerate()
                .map(|(i, t)| CaptionWord {
                    text: t.to_string(),
                    start: round3((i as f64 / tokens.len() as f64) * dur),
                    end: round3(((i + 1) as f64 / tokens.len() as f64) * dur),
                })
                .collect();
            Some(Cue { start, end, lines, words })
        })
        .collect()
}

fn extension_hint(src: &str) -> &str {
    let clean = src.split('?').next().unwrap_or(src).split('#').next().unwrap_or(src);
    match clean.rfind('.') {
        Some(dot)
            if clean[dot..].len() <= 5 && !clean[dot..].contains('/') && !clean[dot..].contains('\\') =>
        {
            &src[src.len() - clean[dot..].len()..]
        }
        _ => "",
    }
}

/// Load `.srt`/`.vtt` cues from a local file or remote URL.
pub fn load_file_cues(src: &str, base_dir: Option<&Path>) -> Option<Vec<Cue>> {
    let s = src.trim();
    if s.is_empty() {
        return None;
    }
    let text = if s.starts_with("http://") || s.starts_with("https://") {
        reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .ok()?
            .get(s)
            .send()
            .ok()?
            .error_for_status()
            .ok()?
            .text()
            .ok()?
    } else {
        let path = if let Some(base) = base_dir {
            let candidate = base.join(s);
            if candidate.exists() {
                candidate
            } else {
                PathBuf::from(s)
            }
        } else {
            PathBuf::from(s)
        };
        std::fs::read_to_string(&path).ok()?
    };
    Some(parse_captions(&text, Some(extension_hint(s))))
}

/// Resolve the cue list: file wins when loaded, else inline cues.
pub fn resolve_cues(attrs: &HashMap<String, serde_json::Value>, base_dir: Option<&Path>) -> Vec<Cue> {
    if let Some(src) = attr_str(attrs, "src").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        if let Some(cues) = load_file_cues(src, base_dir) {
            return cues;
        }
        // Unreadable/remote file → empty (TS: empty captions + warning).
        if attr_str(attrs, "src").is_some() {
            return vec![];
        }
    }
    match attrs.get("cues").and_then(|v| v.as_array()) {
        Some(raw) => inline_cues_to_runtime(raw, 30.0),
        None => vec![],
    }
}

/// Cues active at `clock` seconds, capped to the last `max_lines`.
pub fn active_cues(cues: &[Cue], clock: f64, max_lines: usize) -> Vec<&Cue> {
    let n = max_lines.max(1);
    cues.iter()
        .filter(|c| clock >= c.start && clock < c.end)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .take(n)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect()
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

fn measure_word(
    word: &str,
    font_family: &str,
    font_size: f32,
    font_weight: u16,
    font_registry: &FontRegistry,
) -> f32 {
    if word.is_empty() {
        return 0.0;
    }
    let params = TextRenderParams {
        text: word,
        font_family,
        font_size,
        font_weight,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    create_paragraph(&params, font_registry, 100_000.0).max_intrinsic_width()
}

/// Renders a `<captions>` node into `rect` (local node space): active cue
/// pills stacked bottom-center.
///
/// `narrator_words` carries the bake-time `audioId` binding (narrator spans
/// shifted into this node's local clock; empty when unbound). When the node
/// has no explicit cues, cues are synthesized from the bound words; when it
/// does, karaoke word timings are upgraded to the bound spans.
#[allow(clippy::too_many_arguments)]
pub fn render_captions_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    base_dir: Option<&Path>,
    narrator_words: &[WordTiming],
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let clock = active_state.local_time.max(0.0);
    let bound = bound_words_to_caption_words(narrator_words);
    let mut cues = resolve_cues(attrs, base_dir);
    if cues.is_empty() {
        if !bound.is_empty() {
            // Cue-less `audioId` mode: synthesize cues from word timings.
            cues = words_to_cues(&bound, 8);
        }
    } else if !bound.is_empty() {
        // Explicit cues: upgrade karaoke timings to the bound spans.
        cues = retime_cues_with_words(&cues, &bound);
    }
    if cues.is_empty() {
        return;
    }
    let max_lines = attr_f64(attrs, "maxLines").map(|v| v as usize).unwrap_or(2).clamp(1, 10);
    let karaoke = attr_bool(attrs, "wordHighlight").unwrap_or(false);
    let highlight = parse_color_opt(attr_str(attrs, "highlightColor").unwrap_or("#38bdf8"))
        .unwrap_or(Color4f::new(0.22, 0.74, 0.97, 1.0));

    let active = active_cues(&cues, clock, max_lines);
    if active.is_empty() {
        return;
    }

    let font_size = style
        .and_then(|s| s.font_size.clone())
        .map(|s| match s {
            j2v_types::values::LengthPercentage::Points(p) => p,
            j2v_types::values::LengthPercentage::Percent(p) => (h * p).max(8.0),
            j2v_types::values::LengthPercentage::Calc(c) => c.evaluate(h).max(8.0),
            j2v_types::values::LengthPercentage::Relative(_) => 0.0,
        })
        .unwrap_or(24.0)
        .max(1.0);
    let font_weight = style.and_then(|s| s.font_weight).map(|x| x.to_u16()).unwrap_or(400);
    let font_family = style.and_then(|s| s.font_family.as_deref()).unwrap_or("Google Sans");
    let base_color = style
        .and_then(|s| s.color)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
    let line_height = font_size * 1.3;
    let max_w = (w * 0.9).max(50.0);
    let inner_max = (max_w - 36.0).max(40.0);
    let space_w = measure_word(" ", font_family, font_size, font_weight, font_registry).max(font_size * 0.25);

    struct Pill<'a> {
        cue_idx: usize,
        rows: Vec<Vec<(&'a str, Color4f, u16)>>,
        width: f32,
        height: f32,
    }
    let mut pills: Vec<Pill> = Vec::new();
    for (cue_idx, cue) in active.iter().enumerate() {
        let cue_time = clock - cue.start;
        if karaoke && !cue.words.is_empty() {
            // Partition words across the cue's logical lines (like the TS node).
            let counts: Vec<usize> = cue
                .lines
                .iter()
                .map(|l| l.split_whitespace().count())
                .collect();
            let mut wi = 0usize;
            let mut logical: Vec<Vec<(usize, f32)>> = Vec::new();
            for count in counts {
                let mut line: Vec<(usize, f32)> = Vec::new();
                for _ in 0..count {
                    if wi >= cue.words.len() {
                        break;
                    }
                    let wd = &cue.words[wi];
                    let ww = measure_word(&wd.text, font_family, font_size, font_weight, font_registry);
                    line.push((wi, ww));
                    wi += 1;
                }
                if !line.is_empty() {
                    logical.push(line);
                }
            }
            // Wrap logical lines into visual rows within inner_max.
            let mut rows: Vec<Vec<(&str, Color4f, u16)>> = Vec::new();
            for line in logical {
                let mut row: Vec<(usize, f32)> = Vec::new();
                let mut row_w = 0.0f32;
                for (idx, ww) in line {
                    let add = if row.is_empty() { ww } else { space_w + ww };
                    if !row.is_empty() && row_w + add > inner_max {
                        rows.push(row_to_styled(&row, cue, cue_time, base_color, highlight));
                        row = Vec::new();
                        row_w = 0.0;
                    }
                    row_w += if row.is_empty() { ww } else { space_w + ww };
                    row.push((idx, ww));
                }
                if !row.is_empty() {
                    rows.push(row_to_styled(&row, cue, cue_time, base_color, highlight));
                }
            }
            if rows.is_empty() {
                continue;
            }
            let width = rows
                .iter()
                .map(|r| {
                    r.iter().map(|(t, _, _)| measure_word(t, font_family, font_size, font_weight, font_registry)).sum::<f32>()
                        + space_w * (r.len().saturating_sub(1) as f32)
                })
                .fold(0.0f32, f32::max)
                + 36.0;
            let width = width.min(max_w);
            pills.push(Pill { cue_idx, rows, width, height: 0.0 });
        } else {
            // Plain lines (wrapped to inner_max via the shaper).
            let text = cue.lines.join("\n");
            if text.is_empty() {
                continue;
            }
            let params = TextRenderParams {
                text: &text,
                font_family,
                font_size,
                font_weight,
                color: base_color,
                text_align: skia_safe::textlayout::TextAlign::Center,
                ..Default::default()
            };
            let probe = create_paragraph(&params, font_registry, 100_000.0);
            // +8px wrap slack: laying out at exactly the intrinsic width can
            // spill the last word onto a second line through float rounding.
            let layout_w = (probe.max_intrinsic_width() + 8.0).min(inner_max).max(40.0);
            let sized = create_paragraph(&params, font_registry, layout_w);
            let rows: Vec<Vec<(&str, Color4f, u16)>> = cue
                .lines
                .iter()
                .map(|l| vec![(l.as_str(), base_color, font_weight)])
                .collect();
            let width = (layout_w + 36.0).min(max_w);
            let height = sized.height() + 16.0;
            pills.push(Pill { cue_idx, rows, width, height });
        }
    }
    if pills.is_empty() {
        return;
    }

    // Bottom-center stack (12px margin inside the node box).
    let gap = 8.0;
    for pill in pills.iter_mut() {
        if pill.height <= 0.0 {
            pill.height = pill.rows.len() as f32 * line_height + 16.0;
        }
    }
    let heights: Vec<f32> = pills.iter().map(|p| p.height).collect();
    let total_h: f32 = heights.iter().sum::<f32>() + gap * (pills.len().saturating_sub(1) as f32);
    let mut y = h - 12.0 - total_h;
    if y < 0.0 {
        y = 0.0;
    }
    for (pi, pill) in pills.iter().enumerate() {
        let pill_h = heights[pi];
        let pill_x = (w - pill.width) / 2.0;
        let pill_rect = Rect::from_xywh(pill_x, y, pill.width, pill_h);
        let mut bg = Paint::default();
        bg.set_style(PaintStyle::Fill);
        bg.set_color4f(Color4f::new(0.0, 0.0, 0.0, 0.65), None);
        bg.set_anti_alias(true);
        canvas.draw_rrect(RRect::new_rect_xy(pill_rect, 10.0, 10.0), &bg);

        if karaoke && attr_bool(attrs, "wordHighlight").unwrap_or(false) {
            for (ri, row) in pill.rows.iter().enumerate() {
                let row_w: f32 = row
                    .iter()
                    .map(|(t, _, _)| measure_word(t, font_family, font_size, font_weight, font_registry))
                    .sum::<f32>()
                    + space_w * (row.len().saturating_sub(1) as f32);
                let mut x = pill_x + (pill.width - row_w) / 2.0;
                let wy = y + 8.0 + ri as f32 * line_height;
                for (wi, (text, color, weight)) in row.iter().enumerate() {
                    let params = TextRenderParams {
                        text,
                        font_family,
                        font_size,
                        font_weight: *weight,
                        color: *color,
                        text_align: skia_safe::textlayout::TextAlign::Left,
                        ..Default::default()
                    };
                    let ww = measure_word(text, font_family, font_size, font_weight, font_registry);
                    render_cached_paragraph_or_create(
                        canvas,
                        Point::new(x, wy),
                        &format!("cap_kw_{}_{}_{}", pill.cue_idx, ri, wi),
                        &params,
                        font_registry,
                        ww + 20.0,
                        paragraph_cache,
                    );
                    x += ww + space_w;
                }
            }
        } else {
            for (ri, row) in pill.rows.iter().enumerate() {
                let line = row.first().map(|r| r.0).unwrap_or("");
                let params = TextRenderParams {
                    text: line,
                    font_family,
                    font_size,
                    font_weight,
                    color: base_color,
                    text_align: skia_safe::textlayout::TextAlign::Center,
                    ..Default::default()
                };
                render_cached_paragraph_or_create(
                    canvas,
                    Point::new(pill_x + 18.0, y + 8.0 + ri as f32 * line_height),
                    &format!("cap_cue_{}_{}", pill.cue_idx, ri),
                    &params,
                    font_registry,
                    (pill.width - 36.0).max(40.0),
                    paragraph_cache,
                );
            }
        }
        y += pill_h + gap;
    }

    fn row_to_styled<'a>(
        row: &[(usize, f32)],
        cue: &'a Cue,
        cue_time: f64,
        base: Color4f,
        highlight: Color4f,
    ) -> Vec<(&'a str, Color4f, u16)> {
        row.iter()
            .map(|(idx, _)| {
                let wd = &cue.words[*idx];
                let spoken = cue_time >= wd.end;
                let current = !spoken && cue_time >= wd.start;
                if current {
                    (wd.text.as_str(), highlight, 800u16)
                } else if spoken {
                    (wd.text.as_str(), base, 400u16)
                } else {
                    (
                        wd.text.as_str(),
                        Color4f::new(base.r, base.g, base.b, base.a * 0.45),
                        400u16,
                    )
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect()
    }

    fn read_rgba(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let (w, h) = (surface.width(), surface.height());
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row_bytes = (w * 4) as usize;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        assert!(surface.read_pixels(&info, &mut buf, row_bytes, (0, 0)));
        buf
    }

    fn resolved_node() -> j2v_timeline::types::ResolvedNode {
        let node: j2v_types::Node = serde_json::from_str(r#"{"tag": "captions"}"#).unwrap();
        j2v_timeline::types::ResolvedNode {
            id: None,
            tag: "captions".to_string(),
            resolved_start: 0.0,
            resolved_end: 8.0,
            node,
            children: vec![],
            resolved_attr_times: Default::default(),
        }
    }

    fn render_pixels(
        w: i32,
        h: i32,
        attrs_map: &HashMap<String, serde_json::Value>,
        local_time: f64,
    ) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let fonts = FontRegistry::new();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_captions_node(
            canvas,
            Rect::from_xywh(0.0, 0.0, w as f32, h as f32),
            attrs_map,
            None,
            &st,
            &fonts,
            None,
            None,
            &[],
        );
        read_rgba(&mut surface)
    }

    fn demo_attrs() -> HashMap<String, serde_json::Value> {
        attrs(&[(
            "cues",
            serde_json::json!([
                {"start": "0.5s", "end": "2.5s", "text": "Hello world"},
                {"start": "2.5s", "end": "4.5s", "text": "Second line here"},
                {"start": "4.5s", "duration": "2s", "text": "Third cue\nwith break"}
            ]),
        )])
    }

    #[test]
    fn test_parse_timestamp_formats() {
        assert!((parse_timestamp("00:00:01,500").unwrap() - 1.5).abs() < 1e-9);
        assert!((parse_timestamp("00:01.250").unwrap() - 1.25).abs() < 1e-9);
        assert!((parse_timestamp("01:02:03.040").unwrap() - 3723.04).abs() < 1e-9);
        assert!((parse_timestamp("00:00:01,5").unwrap() - 1.5).abs() < 1e-9);
        assert!(parse_timestamp("nope").is_none());
        assert!(parse_timestamp("00:99:00.000").is_none());
    }

    #[test]
    fn test_parse_srt_and_vtt_match_js() {
        let srt = "1\n00:00:01,000 --> 00:00:03,000\nHello world\n\n2\n00:00:03,500 --> 00:00:05,000\nSecond cue\n";
        let cues = parse_srt(srt);
        assert_eq!(cues.len(), 2);
        assert_eq!(cues[0].lines, vec!["Hello world"]);
        assert!((cues[0].start - 1.0).abs() < 1e-9 && (cues[0].end - 3.0).abs() < 1e-9);
        // Even word split: 2 words over 2s → [0,1],[1,2].
        assert_eq!(cues[0].words.len(), 2);
        assert_eq!((cues[0].words[0].start, cues[0].words[0].end), (0.0, 1.0));
        assert_eq!((cues[0].words[1].start, cues[0].words[1].end), (1.0, 2.0));

        let vtt = "WEBVTT\n\n00:01.000 --> 00:03.000\n<00:01.000>Hello <00:02.000>world\n";
        let vcues = parse_vtt(vtt);
        assert_eq!(vcues.len(), 1);
        assert_eq!(vcues[0].lines, vec!["Hello world"]);
        // Inline timestamps → word timings [0,1],[1,2].
        assert_eq!(vcues[0].words.len(), 2);
        assert_eq!(vcues[0].words[0].text, "Hello");
        assert_eq!((vcues[0].words[1].start, vcues[0].words[1].end), (1.0, 2.0));
        // Auto-detect by content.
        assert_eq!(parse_captions(vtt, None).len(), 1);
        assert_eq!(parse_captions(srt, None).len(), 2);
        assert_eq!(parse_captions(srt, Some(".vtt")).len(), 2); // hint routes parser; VTT tolerates SRT blocks
    }

    #[test]
    fn test_inline_cues_end_duration_defaults() {
        let raw = serde_json::json!([
            {"start": "1s", "text": "A"},
            {"start": 5.0, "duration": "1.5s", "text": "B"},
            {"start": "7s", "end": "8s", "text": "C"}
        ]);
        let cues = inline_cues_to_runtime(raw.as_array().unwrap(), 30.0);
        assert!((cues[0].end - 3.0).abs() < 1e-9); // default 2s
        assert!((cues[1].end - 6.5).abs() < 1e-9);
        assert!((cues[2].end - 8.0).abs() < 1e-9);
        // Empty text cues are dropped.
        let raw2 = serde_json::json!([{"start": "0s", "text": ""}]);
        assert!(inline_cues_to_runtime(raw2.as_array().unwrap(), 30.0).is_empty());
    }

    #[test]
    fn test_active_cues_window_and_max_lines() {
        let cues = inline_cues_to_runtime(
            serde_json::json!([
                {"start": 0.0, "end": 5.0, "text": "A"},
                {"start": 1.0, "end": 5.0, "text": "B"},
                {"start": 2.0, "end": 5.0, "text": "C"}
            ])
            .as_array()
            .unwrap(),
            30.0,
        );
        // End-exclusive, start-inclusive.
        assert!(active_cues(&cues, 0.0, 2).iter().any(|c| c.lines == vec!["A"]));
        assert!(active_cues(&cues, 5.0, 2).is_empty());
        // Overlaps stack, capped to the last maxLines.
        let act = active_cues(&cues, 3.0, 2);
        assert_eq!(act.len(), 2);
        assert_eq!(act[1].lines, vec!["C"]);
        assert_eq!(active_cues(&cues, 3.0, 10).len(), 3);
    }

    #[test]
    fn test_cues_draw_and_change_over_time() {
        let a = demo_attrs();
        let blank = render_pixels(800, 220, &a, 0.1);
        assert!(blank.iter().all(|&v| v == 0), "no cue before 0.5s");
        let first = render_pixels(800, 220, &a, 1.0);
        assert!(first.iter().any(|&v| v > 0), "first cue draws");
        let second = render_pixels(800, 220, &a, 3.0);
        assert!(second.iter().any(|&v| v > 0));
        assert_ne!(first, second, "cue text must change");
        assert_eq!(second, render_pixels(800, 220, &a, 3.0), "deterministic");
        let gone = render_pixels(800, 220, &a, 7.0);
        assert!(gone.iter().all(|&v| v == 0), "no cue after last end");
    }

    #[test]
    fn test_karaoke_and_multiline_draw() {
        let mut a = demo_attrs();
        a.insert("wordHighlight".to_string(), serde_json::json!(true));
        a.insert("highlightColor".to_string(), serde_json::json!("#f59e0b"));
        let px = render_pixels(800, 220, &a, 1.5);
        assert!(px.iter().any(|&v| v > 0), "karaoke draws");
        // Multi-line cue with <br>.
        let b = attrs(&[(
            "cues",
            serde_json::json!([{"start": 0.0, "end": 4.0, "text": "Top line<br>Bottom line"}]),
        )]);
        let px2 = render_pixels(800, 220, &b, 1.0);
        assert!(px2.iter().any(|&v| v > 0));
    }

    #[test]
    fn test_single_line_cue_never_wraps_from_rounding() {
        // Regression: laying out at exactly the intrinsic width spilled the
        // last word ("demo") onto a second line outside the pill.
        let b = attrs(&[(
            "cues",
            serde_json::json!([{"start": 0.0, "end": 4.0, "text": "Welcome to the demo"}]),
        )]);
        let px = render_pixels(800, 220, &b, 1.0);
        let (mut y0, mut y1) = (220, 0);
        for y in 0..220 {
            for x in 0..800 {
                if px[((y * 800 + x) * 4 + 3) as usize] > 16 {
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        assert!(y1 > y0, "cue must draw");
        // One 30px line (~39px) + 16px pill padding ≈ 55px; two lines ≈ 94px.
        assert!((y1 - y0) < 70, "single-line cue must not wrap, span={}..{y1}", y0);
    }

    #[test]
    fn test_missing_source_and_empty_rect_are_noop() {
        let px = render_pixels(800, 220, &attrs(&[]), 1.0);
        assert!(px.iter().all(|&v| v == 0));
        // Remote src unsupported → nothing.
        let px2 = render_pixels(
            800,
            220,
            &attrs(&[("src", serde_json::json!("https://x/y.vtt"))]),
            1.0,
        );
        assert!(px2.iter().all(|&v| v == 0));
        // Empty rect: no panic.
        let mut surface = surfaces::raster_n32_premul((64, 64)).unwrap();
        let fonts = FontRegistry::new();
        let resolved = resolved_node();
        let st = ActiveNodeState {
            node: &resolved,
            local_time: 1.0,
            progress: 0.0,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        render_captions_node(
            surface.canvas(),
            Rect::from_xywh(0.0, 0.0, 0.0, 10.0),
            &demo_attrs(),
            None,
            &st,
            &fonts,
            None,
            None,
            &[],
        );
    }

    struct TempDir(PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_load_file_cues_with_base_dir() {
        let unique_dir = std::env::temp_dir().join(format!(
            "j2v_captions_test_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&unique_dir).unwrap();
        let _guard = TempDir(unique_dir.clone());

        let srt_content = "1\n00:00:01,000 --> 00:00:03,000\nHello from relative srt!\n";
        let file_path = unique_dir.join("subtitles.srt");
        std::fs::write(&file_path, srt_content).unwrap();

        // 1. Without base_dir, relative path fails
        let without_base = load_file_cues("subtitles.srt", None);
        assert!(without_base.is_none());

        // 2. With base_dir, relative path resolves correctly
        let with_base = load_file_cues("subtitles.srt", Some(&unique_dir));
        assert!(with_base.is_some());
        let cues = with_base.unwrap();
        assert_eq!(cues.len(), 1);
        assert_eq!(cues[0].lines, vec!["Hello from relative srt!"]);
        assert_eq!(cues[0].start, 1.0);
        assert_eq!(cues[0].end, 3.0);
    }
}
