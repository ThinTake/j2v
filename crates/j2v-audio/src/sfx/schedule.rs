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
//!
//! Also hosts Phase 12 auto-foley: [`collect_auto_sfx_events`] schedules
//! subtle procedural cues (`soft_pop`, `soft_click`, `pen_scratch`,
//! `subtle_whoosh`) from visual events, with debounce + deterministic pitch
//! jitter. Mixing (gain + voice ducking) lives in `crate::mix`.

use std::collections::HashMap;

use serde_json::Value;

use j2v_timeline::{ResolvedNode, ResolvedProject};
use j2v_types::AutoSfxConfig;

/// One scheduled auto-foley cue (global seconds on the project timeline).
#[derive(Debug, Clone, PartialEq)]
pub struct SfxEvent {
    /// Global start time in seconds.
    pub time: f64,
    /// Procedural preset name (`soft_pop`, `soft_click`, `pen_scratch`,
    /// `subtle_whoosh`).
    pub preset: String,
    /// Clip length override in seconds (`pen_scratch` stretches to
    /// `min(action.duration, 0.5)`; `None` = catalog default).
    pub duration: Option<f32>,
    /// Frequency multiplier (style mult × deterministic ±4% jitter).
    pub pitch: f32,
}

/// Collects auto-foley cues from a resolved project.
///
/// Event extraction rules (Phase 12):
/// - Node with `animationIn` (`popIn`, `scaleIn`, `fadeInUp`) at global
///   start `> 0.05s` → `soft_pop` at `global_start`.
/// - `cursor` waypoint with `click`/`doubleClick`/`tap` action, or
///   `presenter` action with `tap`/`click` verb → `soft_click` at the
///   action time.
/// - `presenter` `circle`/`underline`/`box`/`bracket`/`cross`/`connect` or
///   `trace` (`ink: "underline" | "highlight"`) action, or any node carrying
///   `<mark annotate>` (`attrs.annotate*` or `annotate` in content) →
///   `pen_scratch` stretched to `min(action.duration, 0.5s)`.
/// - `camera` node whose animated `zoom` delta exceeds `0.12`, or any scene
///   with a non-`cut` transition of `duration > 0` → `subtle_whoosh`.
///
/// Post-pass: events sort chronologically; any event within `minGapMs` of
/// the previous event of the same type is dropped; each surviving event gets
/// a deterministic ±4% pitch jitter (seeded by its sorted index) multiplied
/// by the style pitch mult. `enabled: false` emits zero cues.
pub fn collect_auto_sfx_events(
    project: &ResolvedProject,
    cfg: &AutoSfxConfig,
) -> Vec<SfxEvent> {
    if !cfg.enabled {
        return Vec::new();
    }
    let fps = project.fps.max(1);
    let mut out: Vec<SfxEvent> = Vec::new();

    for scene in &project.scenes {
        // Scene entrance: non-cut transitions whoosh at the cut.
        if let Some(tr) = &scene.transition {
            if tr.duration > 0.0 && tr.preset != j2v_types::TransitionKind::Cut {
                out.push(SfxEvent {
                    time: scene.start_time.max(0.0),
                    preset: "subtle_whoosh".to_string(),
                    duration: None,
                    pitch: 1.0,
                });
            }
        }
        for n in &scene.nodes {
            collect_node_events(n, scene.start_time, fps, &mut out);
        }
    }
    for n in &project.overlays {
        collect_node_events(n, 0.0, fps, &mut out);
    }

    // Chronological order; ties broken by preset for determinism.
    out.sort_by(|a, b| {
        a.time
            .partial_cmp(&b.time)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.preset.cmp(&b.preset))
    });

    // Debounce per preset type.
    let min_gap = cfg.min_gap_secs();
    let mut kept: Vec<SfxEvent> = Vec::with_capacity(out.len());
    let mut last_by_preset: HashMap<String, f64> = HashMap::new();
    for ev in out {
        if let Some(prev) = last_by_preset.get(&ev.preset).copied() {
            if ev.time - prev < min_gap {
                continue;
            }
        }
        last_by_preset.insert(ev.preset.clone(), ev.time);
        kept.push(ev);
    }

    // Deterministic ±4% pitch jitter seeded by sorted index, times style mult.
    let pitch_mult = cfg.style_pitch_mult();
    for (i, ev) in kept.iter_mut().enumerate() {
        let h = (i as u64)
            .wrapping_mul(0x9E3779B1)
            .wrapping_add(0x85EBCA6B);
        let unit = ((h >> 16) % 1000) as f32 / 1000.0; // 0.0..1.0
        let jitter = unit * 0.08 - 0.04;
        ev.pitch = (pitch_mult * (1.0 + jitter)).clamp(0.25, 4.0);
    }
    kept
}

fn collect_node_events(
    node: &ResolvedNode,
    scene_start: f64,
    fps: u32,
    out: &mut Vec<SfxEvent>,
) {
    let global_start = scene_start + node.resolved_start;

    // 1. Entrance mounts.
    if let Some(ai) = &node.node.animation_in {
        let preset = ai.preset.trim().to_ascii_lowercase();
        if matches!(preset.as_str(), "popin" | "scalein" | "fadeinup") && global_start > 0.05 {
            out.push(SfxEvent {
                time: global_start,
                preset: "soft_pop".to_string(),
                duration: None,
                pitch: 1.0,
            });
        }
    }

    // 2. Cursor clicks / taps.
    if node.tag == "cursor" {
        if let Some(arr) = node.node.attrs.get("waypoints").and_then(|v| v.as_array()) {
            for (i, wp) in arr.iter().enumerate() {
                let action = wp
                    .get("action")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let is_click = matches!(
                    action.as_str(),
                    "click" | "doubleclick" | "double-click" | "tap"
                );
                if !is_click {
                    continue;
                }
                let t = waypoint_global_time(node, scene_start, i, wp, fps, global_start);
                out.push(SfxEvent {
                    time: t,
                    preset: "soft_click".to_string(),
                    duration: None,
                    pitch: 1.0,
                });
            }
        }
    }

    // 3. Presenter taps + ink strokes.
    if node.tag == "presenter" {
        if let Some(arr) = node.node.attrs.get("actions").and_then(|v| v.as_array()) {
            for (i, act) in arr.iter().enumerate() {
                let verb = act
                    .get("do")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let t = presenter_action_global_time(node, scene_start, i, act, fps, global_start);
                if verb == "tap" || verb == "click" {
                    out.push(SfxEvent {
                        time: t,
                        preset: "soft_click".to_string(),
                        duration: None,
                        pitch: 1.0,
                    });
                } else if matches!(
                    verb.as_str(),
                    "circle" | "underline" | "box" | "bracket" | "cross" | "connect"
                ) || (verb == "trace"
                    && matches!(
                        act.get("ink")
                            .and_then(|v| v.as_str())
                            .map(|s| s.trim().to_ascii_lowercase())
                            .as_deref(),
                        Some("underline" | "highlight")
                    ))
                {
                    let dur = presenter_action_duration(act, fps).clamp(0.05, 0.5);
                    out.push(SfxEvent {
                        time: t,
                        preset: "pen_scratch".to_string(),
                        duration: Some(dur as f32),
                        pitch: 1.0,
                    });
                }
            }
        }
    }

    // 4. `<mark annotate>` strokes (node-level attrs or inline content).
    if is_annotate_node(node) {
        let dur = annotate_duration(node, fps).clamp(0.05, 0.5);
        out.push(SfxEvent {
            time: global_start,
            preset: "pen_scratch".to_string(),
            duration: Some(dur as f32),
            pitch: 1.0,
        });
    }

    // 5. Camera push-ins / pull-outs: animated zoom delta > 0.12.
    if node.tag == "camera" {
        let base_zoom = node
            .node
            .attrs
            .get("zoom")
            .or_else(|| node.node.attrs.get("scale"))
            .and_then(value_f64)
            .unwrap_or(1.0);
        let mut ordered: Vec<(f64, &j2v_types::PropertyAnimation)> = node
            .node
            .animations
            .iter()
            .map(|anim| (parse_trigger_secs(anim.trigger.trim(), fps), anim))
            .collect();
        ordered.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut current_zoom = base_zoom;
        for (trigger_secs, anim) in ordered {
            if let Some((from, to)) = zoom_delta(anim, current_zoom) {
                current_zoom = to;
                if (to - from).abs() > 0.12 {
                    let t = global_start + trigger_secs;
                    out.push(SfxEvent {
                        time: t.max(global_start),
                        preset: "subtle_whoosh".to_string(),
                        duration: None,
                        pitch: 1.0,
                    });
                }
            }
        }
    }

    for child in &node.children {
        collect_node_events(child, scene_start, fps, out);
    }
}

/// Cursor waypoint time → global seconds. Prefers the Phase-1 resolved
/// `waypoints.{i}.time` (scene-relative); falls back to node-local parsing.
fn waypoint_global_time(
    node: &ResolvedNode,
    scene_start: f64,
    i: usize,
    wp: &Value,
    fps: u32,
    node_global_start: f64,
) -> f64 {
    if let Some(&scene_secs) = node
        .resolved_attr_times
        .get(&format!("waypoints.{i}.time"))
    {
        return scene_start + scene_secs;
    }
    node_global_start + parse_value_secs(wp.get("time"), fps)
}

/// Presenter action `at` → global seconds (same resolved-first rule).
fn presenter_action_global_time(
    node: &ResolvedNode,
    scene_start: f64,
    i: usize,
    act: &Value,
    fps: u32,
    node_global_start: f64,
) -> f64 {
    if let Some(&scene_secs) = node
        .resolved_attr_times
        .get(&format!("actions.{i}.at"))
    {
        return scene_start + scene_secs;
    }
    node_global_start + parse_value_secs(act.get("at"), fps)
}

/// Presenter action duration: explicit `duration`, else `until - at`, else
/// the verb default (ink verbs ~0.7s). Mirrors the renderer's fallback
/// durations closely enough for SFX stretching.
fn presenter_action_duration(act: &Value, fps: u32) -> f64 {
    if let Some(d) = act.get("duration") {
        let s = parse_value_secs(Some(d), fps);
        if s > 0.0 {
            return s;
        }
    }
    if let (Some(at), Some(until)) = (act.get("at"), act.get("until")) {
        let a = parse_value_secs(Some(at), fps);
        let u = parse_value_secs(Some(until), fps);
        if u > a {
            return u - a;
        }
    }
    0.7
}

fn parse_value_secs(v: Option<&Value>, fps: u32) -> f64 {
    match v {
        None => 0.0,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0).max(0.0),
        Some(Value::String(s)) => parse_trigger_secs(s.trim(), fps),
        _ => 0.0,
    }
}

fn parse_trigger_secs(s: &str, fps: u32) -> f64 {
    if s.is_empty() {
        return 0.0;
    }
    if let Ok(n) = s.parse::<f64>() {
        return n.max(0.0);
    }
    j2v_animation::parse_time_secs(s, fps as f32) as f64
}

/// `(from, to)` zoom values when the animation tweens `zoom` (or `scale`).
/// Missing `from` defaults to `default_from` (1.0 or the camera's current zoom).
fn zoom_delta(anim: &j2v_types::PropertyAnimation, default_from: f64) -> Option<(f64, f64)> {
    for key in ["zoom", "scale", "attrs.zoom", "attr.zoom", "attrs.scale", "attr.scale"] {
        if let Some(prop) = anim.properties.get(key) {
            let to = value_f64(&prop.to)?;
            let from = prop
                .from
                .as_ref()
                .and_then(value_f64)
                .unwrap_or(default_from);
            return Some((from, to));
        }
    }
    None
}

fn value_f64(v: &Value) -> Option<f64> {
    if let Some(n) = v.as_f64() {
        return Some(n);
    }
    if let Some(s) = v.as_str() {
        let t = s.trim().trim_end_matches("px").trim();
        if let Ok(n) = t.parse::<f64>() {
            return Some(n);
        }
    }
    None
}

/// True when the node carries an annotate stroke: `tag == "mark"` with
/// annotate attrs, node-level `annotate`/`annotateType` attrs, or inline
/// `<mark ... annotate ...>` markup in `content`.
fn is_annotate_node(node: &ResolvedNode) -> bool {
    // Presenter ink is handled by its own action rule; a presenter node's
    // own annotate attrs (if any) should not double-fire.
    if node.tag == "presenter" {
        return false;
    }
    let attrs = &node.node.attrs;
    if attrs.contains_key("annotate") || attrs.contains_key("annotateType") {
        return true;
    }
    if node.tag == "mark" {
        return attrs.keys().any(|k| k.to_ascii_lowercase().contains("annotate"));
    }
    if let Some(content) = node.node.content.as_deref() {
        return content.to_ascii_lowercase().contains("annotate");
    }
    false
}

/// Annotate stroke length: `annotateDuration`/`annotateSpan`/`duration`
/// attrs (seconds or TimeValue), else `0.5s`.
fn annotate_duration(node: &ResolvedNode, fps: u32) -> f64 {
    for key in ["annotateDuration", "annotateSpan", "annotate-duration", "duration"] {
        if let Some(v) = node.node.attrs.get(key) {
            let s = parse_value_secs(Some(v), fps);
            if s > 0.0 {
                return s;
            }
        }
    }
    0.5
}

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

    // -- Phase 12 auto-foley tests -------------------------------------------

    fn pop_card(id: &str, start: f64) -> ResolvedNode {
        ResolvedNode {
            id: Some(id.to_string()),
            tag: "div".to_string(),
            resolved_start: start,
            resolved_end: start + 1.0,
            node: j2v_types::Node {
                tag: "div".to_string(),
                id: Some(id.to_string()),
                role: None,
                surface: None,
                morph_id: None,
                start: None,
                duration: None,
                end: None,
                trigger_by: None,
                content: None,
                attrs: HashMap::new(),
                style: None,
                animation_in: Some(j2v_types::AnimationIn {
                    preset: "popIn".to_string(),
                    duration: "0.45s".to_string(),
                    delay: None,
                    easing: None,
                    distance: None,
                    speed: None,
                    typing: None,
                    caret: None,
                }),
                animation_out: None,
                animations: vec![],
                children: vec![],
                slot: None,
                allow_overflow: None,
                on_frame: None,
                frame_exprs: Default::default(),
                script: None,
                baked_frames: None,
                words: Default::default(),
                raw: None,
                unprocessed: None,
            },
            children: vec![],
            resolved_attr_times: HashMap::new(),
        }
    }

    fn auto_project(nodes: Vec<ResolvedNode>) -> ResolvedProject {
        ResolvedProject {
            total_duration: 10.0,
            fps: 30,
            width: 1280,
            height: 720,
            background: "#000000".to_string(),
            outro: None,
            scenes: vec![j2v_timeline::ResolvedScene {
                id: "s".to_string(),
                start_time: 0.0,
                duration: 10.0,
                background: None,
                transition: None,
                nodes,
            }],
            overlays: vec![],
            warnings: vec![],
            keyframes: Default::default(),
        }
    }

    fn subtle_cfg() -> j2v_types::AutoSfxConfig {
        j2v_types::AutoSfxConfig {
            enabled: true,
            style: j2v_types::AutoSfxStyle::SubtleEditorial,
            gain_db: -18.0,
            min_gap_ms: 180.0,
        }
    }

    #[test]
    fn auto_sfx_staggered_cards_debounce_to_two_cues() {
        // 5 cards 60ms apart with minGapMs 180: keep t=0.5 and t=0.68 only.
        let nodes = vec![
            pop_card("c0", 0.50),
            pop_card("c1", 0.56),
            pop_card("c2", 0.62),
            pop_card("c3", 0.68),
            pop_card("c4", 0.74),
        ];
        let project = auto_project(nodes);
        let events = collect_auto_sfx_events(&project, &subtle_cfg());
        assert_eq!(events.len(), 2, "{events:?}");
        assert!((events[0].time - 0.50).abs() < 1e-9, "{events:?}");
        assert!((events[1].time - 0.68).abs() < 1e-9, "{events:?}");
        assert!(events.iter().all(|e| e.preset == "soft_pop"), "{events:?}");
    }

    #[test]
    fn auto_sfx_disabled_emits_zero_cues() {
        let nodes = vec![pop_card("c0", 0.5), pop_card("c1", 1.0)];
        let project = auto_project(nodes);
        let cfg = j2v_types::AutoSfxConfig {
            enabled: false,
            ..subtle_cfg()
        };
        assert!(collect_auto_sfx_events(&project, &cfg).is_empty());
    }

    #[test]
    fn auto_sfx_mount_at_zero_is_ignored() {
        // `t > 0.05s` rule: a card mounting at frame 0 must not pop.
        let project = auto_project(vec![pop_card("c0", 0.0)]);
        assert!(collect_auto_sfx_events(&project, &subtle_cfg()).is_empty());
    }

    #[test]
    fn auto_sfx_cursor_click_emits_soft_click() {
        let mut attrs = HashMap::new();
        attrs.insert(
            "waypoints".to_string(),
            serde_json::json!([{ "time": "1s", "action": "click", "x": 100, "y": 100 }]),
        );
        let node = ResolvedNode {
            id: Some("cur".to_string()),
            tag: "cursor".to_string(),
            resolved_start: 0.5,
            resolved_end: 2.0,
            node: j2v_types::Node {
                tag: "cursor".to_string(),
                id: Some("cur".to_string()),
                role: None,
                surface: None,
                morph_id: None,
                start: None,
                duration: None,
                end: None,
                trigger_by: None,
                content: None,
                attrs,
                style: None,
                animation_in: None,
                animation_out: None,
                animations: vec![],
                children: vec![],
                slot: None,
                allow_overflow: None,
                on_frame: None,
                frame_exprs: Default::default(),
                script: None,
                baked_frames: None,
                words: Default::default(),
                raw: None,
                unprocessed: None,
            },
            children: vec![],
            resolved_attr_times: HashMap::new(),
        };
        let events = collect_auto_sfx_events(&auto_project(vec![node]), &subtle_cfg());
        assert_eq!(events.len(), 1, "{events:?}");
        assert_eq!(events[0].preset, "soft_click");
        assert!((events[0].time - 1.5).abs() < 1e-9, "{events:?}");
    }

    #[test]
    fn auto_sfx_pitch_jitter_is_deterministic_and_bounded() {
        let nodes = vec![pop_card("c0", 0.5), pop_card("c1", 2.0)];
        let project = auto_project(nodes);
        let a = collect_auto_sfx_events(&project, &subtle_cfg());
        let b = collect_auto_sfx_events(&project, &subtle_cfg());
        assert_eq!(a, b);
        for e in &a {
            assert!((e.pitch - 1.0).abs() <= 0.041, "{}", e.pitch);
        }
    }

    #[test]
    fn auto_sfx_camera_multiple_whooshes_and_implicit_from() {
        let mut cam_node: j2v_types::Node = serde_json::from_str(
            r#"{
                "tag": "camera",
                "animations": [
                    {
                        "trigger": "0.5s",
                        "duration": "0.6s",
                        "properties": { "zoom": { "to": 1.35 } }
                    },
                    {
                        "trigger": "2.5s",
                        "duration": "0.6s",
                        "properties": { "zoom": { "to": 1.0 } }
                    }
                ]
            }"#,
        )
        .unwrap();
        cam_node.id = Some("cam".to_string());
        let resolved = ResolvedNode {
            id: Some("cam".to_string()),
            tag: "camera".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: cam_node,
            children: vec![],
            resolved_attr_times: HashMap::new(),
        };
        let events = collect_auto_sfx_events(&auto_project(vec![resolved]), &subtle_cfg());
        assert_eq!(events.len(), 2, "{events:?}");
        assert!(events.iter().all(|e| e.preset == "subtle_whoosh"));
        assert!((events[0].time - 0.5).abs() < 1e-9);
        assert!((events[1].time - 2.5).abs() < 1e-9);
    }

    #[test]
    fn auto_sfx_presenter_ink_verbs_and_60fps_duration() {
        let mut attrs = HashMap::new();
        attrs.insert(
            "actions".to_string(),
            serde_json::json!([
                {"do": "bracket", "at": "0.5s", "duration": "12f", "target": "#a"},
                {"do": "cross", "at": "1.5s", "duration": "0.3s", "target": "#a"},
                {"do": "trace", "at": "2.5s", "duration": "0.4s", "target": "#a", "ink": "highlight"},
                {"do": "trace", "at": "3.5s", "duration": "0.4s", "target": "#a", "ink": "underline"},
                {"do": "trace", "at": "4.5s", "duration": "0.4s", "target": "#a", "ink": "none"}
            ]),
        );
        let pres = ResolvedNode {
            id: Some("p".to_string()),
            tag: "presenter".to_string(),
            resolved_start: 0.0,
            resolved_end: 6.0,
            node: j2v_types::Node {
                tag: "presenter".to_string(),
                id: Some("p".to_string()),
                role: None,
                surface: None,
                morph_id: None,
                start: None,
                duration: None,
                end: None,
                trigger_by: None,
                content: None,
                attrs,
                style: None,
                animation_in: None,
                animation_out: None,
                animations: vec![],
                children: vec![],
                slot: None,
                allow_overflow: None,
                on_frame: None,
                frame_exprs: Default::default(),
                script: None,
                baked_frames: None,
                words: Default::default(),
                raw: None,
                unprocessed: None,
            },
            children: vec![],
            resolved_attr_times: HashMap::new(),
        };
        let mut proj = auto_project(vec![pres]);
        proj.fps = 60;
        let events = collect_auto_sfx_events(&proj, &subtle_cfg());
        assert_eq!(events.len(), 4, "{events:?}");
        assert!(events.iter().all(|e| e.preset == "pen_scratch"));
        // 12f at 60 fps = 0.2s (not 0.4s at hardcoded 30 fps).
        assert!(
            (events[0].duration.unwrap() - 0.2).abs() < 1e-4,
            "dur={:?}",
            events[0].duration
        );
    }
}
