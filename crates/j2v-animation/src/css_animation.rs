//! CSS Animations Level 1 specification engine.
//!
//! Evaluates `@keyframes` animations against a deterministic timeline clock
//! (`ActiveNodeState.local_time`). Fully supports:
//! - Multi-stop keyframes (`0%`, `25%`, `50%`, `100%`, `from`, `to`)
//! - Timing functions (named, cubic-bezier, steps, springs)
//! - Iteration counts (`infinite`, finite integers and fractions)
//! - Directions (`normal`, `reverse`, `alternate`, `alternate-reverse`)
//! - Fill modes (`none`, `forwards`, `backwards`, `both`)
//! - Delay (positive and negative)
//! - Multiple comma-separated animations
//! - Zero-allocation fast path for transform and opacity channels

use std::collections::BTreeMap;

use j2v_types::animation::{KeyframeStop, KeyframesRule};
use j2v_types::style::Style;
use j2v_types::values::LengthPercentage;

use crate::color::lerp_color_oklab;
use crate::easing::Easing;
use crate::interpolate::{lerp_box_shadow, parse_time_secs};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationIteration {
    Infinite,
    Count(f32),
}

impl Default for AnimationIteration {
    fn default() -> Self {
        Self::Count(1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationDirection {
    Normal,
    Reverse,
    Alternate,
    AlternateReverse,
}

impl Default for AnimationDirection {
    fn default() -> Self {
        Self::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationFillMode {
    None,
    Forwards,
    Backwards,
    Both,
}

impl Default for AnimationFillMode {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationPlayState {
    Running,
    Paused,
}

impl Default for AnimationPlayState {
    fn default() -> Self {
        Self::Running
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationComposition {
    Add,
    Replace,
}

impl Default for AnimationComposition {
    fn default() -> Self {
        // Keep `Add` as default to preserve existing J2V layered animation behavior
        // (e.g. `animation: float 3s infinite, wiggle 1s infinite` composes both).
        // Authors can specify `animation-composition: replace` when later layers
        // should override earlier transform/opacity layers.
        Self::Add
    }
}

fn parse_animation_composition(s: &str) -> AnimationComposition {
    match s.trim().to_ascii_lowercase().as_str() {
        "replace" => AnimationComposition::Replace,
        // "add" / "accumulate" / unknown keep the historical default.
        _ => AnimationComposition::Add,
    }
}

/// Returns true if `st` declares any paint-channel property interpolated by
/// [`evaluate_css_animation`] (excludes `transform` and `opacity`, which run
/// on the zero-allocation fast path).
pub fn style_has_animatable_paint_props(st: &Style) -> bool {
    st.color.is_some()
        || st.background_color.is_some()
        || st.box_shadow.is_some()
        || st.filter.is_some()
        || st.backdrop_filter.is_some()
        || st.clip_path.is_some()
        || st.border_color.is_some()
        || st.border_top_color.is_some()
        || st.border_right_color.is_some()
        || st.border_bottom_color.is_some()
        || st.border_left_color.is_some()
        || st.border_width.is_some()
        || st.border_top_width.is_some()
        || st.border_right_width.is_some()
        || st.border_bottom_width.is_some()
        || st.border_left_width.is_some()
        || st.border_radius.is_some()
        || st.border_top_left_radius.is_some()
        || st.border_top_right_radius.is_some()
        || st.border_bottom_left_radius.is_some()
        || st.border_bottom_right_radius.is_some()
        || st.border_style.is_some()
        || st.outline_color.is_some()
        || st.outline_width.is_some()
        || st.outline_offset.is_some()
        || st.letter_spacing.is_some()
        || st.word_spacing.is_some()
        || st.text_shadow.is_some()
        || st.text_stroke_color.is_some()
        || st.text_stroke_width.is_some()
        || st.text_decoration_color.is_some()
        || st.text_decoration_thickness.is_some()
        || st.background_position.is_some()
        || st.background_position_x.is_some()
        || st.background_position_y.is_some()
        || st.border_image_slice.is_some()
        || st.border_image_width.is_some()
        || st.border_image_outset.is_some()
        || st.background_size.is_some()
        || st.mask_position.is_some()
        || st.mask_size.is_some()
        || st.visibility.is_some()
        || st.mix_blend_mode.is_some()
        || st.font_stretch.is_some()
        || st.text_indent.is_some()
        || st.text_underline_offset.is_some()
        || st.tab_size.is_some()
        || st.text_decoration_line.is_some()
        || st.webkit_text_fill_color.is_some()
        || st.translate.is_some()
        || st.scale.is_some()
        || st.rotate.is_some()
        || st.offset.is_some()
        || st.offset_path.is_some()
        || st.offset_distance.is_some()
        || st.offset_rotate.is_some()
        || st.offset_anchor.is_some()
        || st.offset_position.is_some()
        || st.column_count.is_some()
        || st.column_width.is_some()
        || st.column_rule_width.is_some()
        || st.column_rule_color.is_some()
}

/// A parsed animation specification for a single animation layer.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedAnimationSpec {
    pub name: String,
    pub duration: f32,
    pub timing_function: Easing,
    pub delay: f32,
    pub iteration_count: AnimationIteration,
    pub direction: AnimationDirection,
    pub fill_mode: AnimationFillMode,
    pub play_state: AnimationPlayState,
    pub composition: AnimationComposition,
}

impl Default for ParsedAnimationSpec {
    fn default() -> Self {
        Self {
            name: String::new(),
            duration: 0.0,
            timing_function: Easing::Ease,
            delay: 0.0,
            iteration_count: AnimationIteration::Count(1.0),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::None,
            play_state: AnimationPlayState::Running,
            composition: AnimationComposition::Add,
        }
    }
}

/// Parses an `animation` shorthand string or longhand properties into a list of animation specs.
/// Comma-separated values represent layered animations.
pub fn parse_animation_specs(style: &Style, fps: f32) -> Vec<ParsedAnimationSpec> {
    if let Some(ref sh) = style.animation {
        let mut specs = parse_animation_shorthand_list(sh, fps);
        if !specs.is_empty() {
            let comps = style
                .animation_composition
                .as_deref()
                .map(split_comma_list)
                .unwrap_or_default();
            if !comps.is_empty() {
                for (i, spec) in specs.iter_mut().enumerate() {
                    if let Some(raw) = get_repeated_item(&comps, i) {
                        spec.composition = parse_animation_composition(raw);
                    }
                }
            }
            return specs;
        }
    }

    if let Some(ref name_raw) = style.animation_name {
        let names = split_comma_list(name_raw);
        let durations = style
            .animation_duration
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let easings = style
            .animation_timing_function
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let delays = style
            .animation_delay
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let counts = style
            .animation_iteration_count
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let directions = style
            .animation_direction
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let fill_modes = style
            .animation_fill_mode
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let play_states = style
            .animation_play_state
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();
        let compositions = style
            .animation_composition
            .as_deref()
            .map(split_comma_list)
            .unwrap_or_default();

        let mut specs = Vec::with_capacity(names.len());
        for (i, name) in names.into_iter().enumerate() {
            let name = name.trim().trim_matches(|c| c == '\'' || c == '"').to_string();
            if name.is_empty() || name.eq_ignore_ascii_case("none") {
                continue;
            }
            let duration = get_repeated_item(&durations, i)
                .map(|s| parse_time_secs(s, fps))
                .unwrap_or(0.0);
            let timing_function = get_repeated_item(&easings, i)
                .map(Easing::parse)
                .unwrap_or(Easing::Ease);
            let delay = get_repeated_item(&delays, i)
                .map(|s| parse_time_secs(s, fps))
                .unwrap_or(0.0);
            let iteration_count = get_repeated_item(&counts, i)
                .map(parse_iteration_count)
                .unwrap_or(AnimationIteration::Count(1.0));
            let direction = get_repeated_item(&directions, i)
                .map(parse_direction)
                .unwrap_or(AnimationDirection::Normal);
            let fill_mode = get_repeated_item(&fill_modes, i)
                .map(parse_fill_mode)
                .unwrap_or(AnimationFillMode::None);
            let play_state = get_repeated_item(&play_states, i)
                .map(parse_play_state)
                .unwrap_or(AnimationPlayState::Running);
            let composition = get_repeated_item(&compositions, i)
                .map(parse_animation_composition)
                .unwrap_or_default();

            specs.push(ParsedAnimationSpec {
                name,
                duration,
                timing_function,
                delay,
                iteration_count,
                direction,
                fill_mode,
                play_state,
                composition,
            });
        }
        return specs;
    }

    Vec::new()
}

fn get_repeated_item<'a>(list: &'a [String], index: usize) -> Option<&'a str> {
    if list.is_empty() {
        None
    } else {
        Some(&list[index % list.len()])
    }
}

pub fn split_comma_list(s: &str) -> Vec<String> {
    let mut items = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut in_s = false;
    let mut in_d = false;

    for c in s.chars() {
        if c == '\'' && !in_d {
            in_s = !in_s;
            current.push(c);
        } else if c == '"' && !in_s {
            in_d = !in_d;
            current.push(c);
        } else if !in_s && !in_d {
            if c == '(' {
                depth += 1;
                current.push(c);
            } else if c == ')' && depth > 0 {
                depth -= 1;
                current.push(c);
            } else if c == ',' && depth == 0 {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    items.push(trimmed.to_string());
                }
                current.clear();
            } else {
                current.push(c);
            }
        } else {
            current.push(c);
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        items.push(trimmed.to_string());
    }
    items
}

/// Parses a list of comma-separated animation shorthands.
pub fn parse_animation_shorthand_list(s: &str, fps: f32) -> Vec<ParsedAnimationSpec> {
    split_comma_list(s)
        .into_iter()
        .filter_map(|single| parse_single_animation_shorthand(&single, fps))
        .collect()
}

/// Parses a single animation shorthand (e.g. `spin 2s linear 0.5s infinite alternate forwards`).
pub fn parse_single_animation_shorthand(s: &str, fps: f32) -> Option<ParsedAnimationSpec> {
    let tokens = tokenize_shorthand(s);
    if tokens.is_empty() {
        return None;
    }

    let mut spec = ParsedAnimationSpec::default();
    let mut time_count = 0;
    let mut name_cand = None;

    for tok in tokens {
        let lower = tok.to_ascii_lowercase();

        // 1. Time values (first is duration, second is delay)
        if is_time_token(&lower) {
            let secs = parse_time_secs(&tok, fps);
            if time_count == 0 {
                spec.duration = secs;
                time_count += 1;
            } else if time_count == 1 {
                spec.delay = secs;
                time_count += 1;
            }
            continue;
        }

        // 2. Iteration count keyword or float
        if lower == "infinite" {
            spec.iteration_count = AnimationIteration::Infinite;
            continue;
        }
        if let Ok(num) = tok.parse::<f32>() {
            if num >= 0.0 {
                spec.iteration_count = AnimationIteration::Count(num);
                continue;
            }
        }

        // 3. Directions
        match lower.as_str() {
            "normal" => {
                spec.direction = AnimationDirection::Normal;
                continue;
            }
            "reverse" => {
                spec.direction = AnimationDirection::Reverse;
                continue;
            }
            "alternate" => {
                spec.direction = AnimationDirection::Alternate;
                continue;
            }
            "alternate-reverse" => {
                spec.direction = AnimationDirection::AlternateReverse;
                continue;
            }
            _ => {}
        }

        // 4. Fill modes
        match lower.as_str() {
            "none" => {
                spec.fill_mode = AnimationFillMode::None;
                continue;
            }
            "forwards" => {
                spec.fill_mode = AnimationFillMode::Forwards;
                continue;
            }
            "backwards" => {
                spec.fill_mode = AnimationFillMode::Backwards;
                continue;
            }
            "both" => {
                spec.fill_mode = AnimationFillMode::Both;
                continue;
            }
            _ => {}
        }

        // 5. Play states
        match lower.as_str() {
            "running" => {
                spec.play_state = AnimationPlayState::Running;
                continue;
            }
            "paused" => {
                spec.play_state = AnimationPlayState::Paused;
                continue;
            }
            _ => {}
        }

        // 6. Timing functions
        if is_easing_token(&lower) {
            spec.timing_function = Easing::parse(&tok);
            continue;
        }

        // 7. Otherwise, candidate for animation-name
        if name_cand.is_none() {
            let clean = tok.trim_matches(|c| c == '\'' || c == '"').to_string();
            if !clean.is_empty() && !clean.eq_ignore_ascii_case("none") {
                name_cand = Some(clean);
            }
        }
    }

    spec.name = name_cand?;
    Some(spec)
}

fn is_time_token(s: &str) -> bool {
    (s.ends_with('s') || s.ends_with("ms") || s.ends_with('f'))
        && s.trim_end_matches(|c: char| c.is_alphabetic()).parse::<f32>().is_ok()
}

fn is_easing_token(s: &str) -> bool {
    matches!(
        s,
        "linear"
            | "ease"
            | "ease-in"
            | "ease-out"
            | "ease-in-out"
            | "step-start"
            | "step-end"
    ) || s.starts_with("cubic-bezier(")
        || s.starts_with("steps(")
        || s.starts_with("spring(")
}

fn parse_iteration_count(s: &str) -> AnimationIteration {
    let t = s.trim();
    if t.eq_ignore_ascii_case("infinite") {
        AnimationIteration::Infinite
    } else if let Ok(val) = t.parse::<f32>() {
        AnimationIteration::Count(val.max(0.0))
    } else {
        AnimationIteration::Count(1.0)
    }
}

fn parse_direction(s: &str) -> AnimationDirection {
    match s.trim().to_ascii_lowercase().as_str() {
        "reverse" => AnimationDirection::Reverse,
        "alternate" => AnimationDirection::Alternate,
        "alternate-reverse" => AnimationDirection::AlternateReverse,
        _ => AnimationDirection::Normal,
    }
}

fn parse_fill_mode(s: &str) -> AnimationFillMode {
    match s.trim().to_ascii_lowercase().as_str() {
        "forwards" => AnimationFillMode::Forwards,
        "backwards" => AnimationFillMode::Backwards,
        "both" => AnimationFillMode::Both,
        _ => AnimationFillMode::None,
    }
}

fn parse_play_state(s: &str) -> AnimationPlayState {
    match s.trim().to_ascii_lowercase().as_str() {
        "paused" => AnimationPlayState::Paused,
        _ => AnimationPlayState::Running,
    }
}

fn tokenize_shorthand(s: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut depth = 0i32;
    let mut in_s = false;
    let mut in_d = false;

    for c in s.chars() {
        if c == '\'' && !in_d {
            in_s = !in_s;
            current.push(c);
        } else if c == '"' && !in_s {
            in_d = !in_d;
            current.push(c);
        } else if !in_s && !in_d {
            if c == '(' {
                depth += 1;
                current.push(c);
            } else if c == ')' && depth > 0 {
                depth -= 1;
                current.push(c);
            } else if c.is_whitespace() && depth == 0 {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    tokens.push(trimmed.to_string());
                }
                current.clear();
            } else {
                current.push(c);
            }
        } else {
            current.push(c);
        }
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        tokens.push(trimmed.to_string());
    }
    tokens
}

/// Evaluates progress for an animation spec at a given node local time.
/// Returns `Some(progress)` in `0.0..=1.0` if the animation is currently active, or `None` if inactive.
pub fn calculate_animation_progress(spec: &ParsedAnimationSpec, local_time: f64) -> Option<f32> {
    if spec.play_state == AnimationPlayState::Paused {
        return None;
    }

    let delay = spec.delay as f64;
    let elapsed = local_time - delay;
    let reverse_start = matches!(
        spec.direction,
        AnimationDirection::Reverse | AnimationDirection::AlternateReverse
    );
    let backwards_fill = matches!(
        spec.fill_mode,
        AnimationFillMode::Backwards | AnimationFillMode::Both
    );
    let forwards_fill = matches!(
        spec.fill_mode,
        AnimationFillMode::Forwards | AnimationFillMode::Both
    );

    // A zero-duration animation has no active phase, but fill modes still
    // apply the first/last keyframe values (CSS Animations 1 §4.5).
    if spec.duration <= 0.0001 {
        if elapsed < 0.0 {
            return if backwards_fill {
                Some(if reverse_start { 1.0 } else { 0.0 })
            } else {
                None
            };
        }
        if !forwards_fill {
            return None;
        }
        return match spec.iteration_count {
            // An infinite zero-duration animation never advances.
            AnimationIteration::Infinite => None,
            AnimationIteration::Count(count) => {
                Some(fill_end_progress(spec, count as f64))
            }
        };
    }

    let dur = spec.duration as f64;
    let total_active_dur = match spec.iteration_count {
        AnimationIteration::Infinite => f64::INFINITY,
        AnimationIteration::Count(c) => dur * (c as f64),
    };

    // 1. Before start (in delay phase)
    if elapsed < 0.0 {
        if backwards_fill {
            return Some(if reverse_start { 1.0 } else { 0.0 });
        }
        return None;
    }

    // 2. After animation has completed
    if elapsed >= total_active_dur {
        if forwards_fill {
            let total_cycles = match spec.iteration_count {
                AnimationIteration::Infinite => 0.0,
                AnimationIteration::Count(c) => c as f64,
            };
            return Some(fill_end_progress(spec, total_cycles));
        }
        return None;
    }

    // 3. Active execution phase
    let cycle_idx = (elapsed / dur).floor() as i64;
    let cycle_t = ((elapsed % dur) / dur) as f32;

    let is_reversed = match spec.direction {
        AnimationDirection::Normal => false,
        AnimationDirection::Reverse => true,
        AnimationDirection::Alternate => cycle_idx % 2 == 1,
        AnimationDirection::AlternateReverse => cycle_idx % 2 == 0,
    };

    let p = if is_reversed { 1.0 - cycle_t } else { cycle_t };
    Some(p.clamp(0.0, 1.0))
}

/// Progress held after the final iteration for `forwards`/`both` fill.
fn fill_end_progress(spec: &ParsedAnimationSpec, total_cycles: f64) -> f32 {
    let last_cycle_idx = (total_cycles - 1e-6).floor() as i64;
    let is_reversed = match spec.direction {
        AnimationDirection::Normal => false,
        AnimationDirection::Reverse => true,
        AnimationDirection::Alternate => last_cycle_idx % 2 == 1,
        AnimationDirection::AlternateReverse => last_cycle_idx % 2 == 0,
    };
    let frac = total_cycles.fract();
    let final_pos = if frac > 0.0001 { frac as f32 } else { 1.0 };
    let p = if is_reversed { 1.0 - final_pos } else { final_pos };
    p.clamp(0.0, 1.0)
}

/// Evaluates transform and opacity for all active CSS animations.
///
/// This is the **single authority** for these two channels. The styling
/// evaluator ([`evaluate_css_animation`]) deliberately never writes them, so a
/// keyframe that animates both `color` and `opacity` applies opacity once.
///
/// `base` supplies the underlying (computed) style used to synthesize the
/// implicit `0%`/`100%` keyframes required by CSS when a property is omitted
/// from the first or last stop.
pub fn evaluate_css_transform_opacity_with_base(
    specs: &[ParsedAnimationSpec],
    keyframes_map: &BTreeMap<String, KeyframesRule>,
    base: &Style,
    local_time: f64,
) -> (Option<f32>, Option<String>) {
    let mut out_opacity: Option<f32> = None;
    let mut out_transform: Option<String> = None;

    for spec in specs {
        let Some(rule) = keyframes_map.get(&spec.name) else {
            continue;
        };
        let Some(progress) = calculate_animation_progress(spec, local_time) else {
            continue;
        };
        if rule.stops.is_empty() {
            continue;
        }
        let easings = parse_stop_easings(&rule.stops);

        if let Some(op) = sample_property(
            Some(base.opacity.unwrap_or(1.0)),
            &rule.stops,
            &easings,
            progress,
            spec.timing_function,
            |style| style.opacity,
            |a, b, t| a + (b - a) * t,
        ) {
            let op = op.clamp(0.0, 1.0);
            out_opacity = Some(match (spec.composition, out_opacity) {
                (AnimationComposition::Replace, _) => op,
                (AnimationComposition::Add, Some(prev)) => prev * op,
                (AnimationComposition::Add, None) => op,
            });
        }

        if let Some(transform) = sample_property(
            Some(
                base.transform
                    .clone()
                    .unwrap_or_else(|| "none".to_string()),
            ),
            &rule.stops,
            &easings,
            progress,
            spec.timing_function,
            |style| style.transform.clone(),
            lerp_transform_string,
        ) {
            out_transform = Some(match (spec.composition, out_transform.take()) {
                (AnimationComposition::Replace, _) => transform,
                (AnimationComposition::Add, Some(mut previous)) => {
                    previous.push(' ');
                    previous.push_str(&transform);
                    previous
                }
                (AnimationComposition::Add, None) => transform,
            });
        }
    }

    (out_opacity, out_transform)
}

/// Backwards-compatible wrapper for callers without an underlying style.
pub fn evaluate_css_transform_opacity(
    specs: &[ParsedAnimationSpec],
    keyframes_map: &BTreeMap<String, KeyframesRule>,
    local_time: f64,
) -> (Option<f32>, Option<String>) {
    evaluate_css_transform_opacity_with_base(
        specs,
        keyframes_map,
        &Style::default(),
        local_time,
    )
}

/// Evaluates all non-transform/opacity CSS animation channels and writes them
/// into `style` in place. Transform and opacity are intentionally excluded;
/// see [`evaluate_css_transform_opacity_with_base`].
pub fn evaluate_css_animation(
    specs: &[ParsedAnimationSpec],
    keyframes_map: &BTreeMap<String, KeyframesRule>,
    style: &mut Style,
    local_time: f64,
) {
    for spec in specs {
        let Some(rule) = keyframes_map.get(&spec.name) else {
            continue;
        };
        let Some(progress) = calculate_animation_progress(spec, local_time) else {
            continue;
        };
        if rule.stops.is_empty() {
            continue;
        }

        let easings = parse_stop_easings(&rule.stops);
        apply_styling_tracks(
            style,
            &rule.stops,
            &easings,
            progress,
            spec.timing_function,
        );
    }
}

#[derive(Clone)]
struct TrackPoint<T> {
    offset: f32,
    value: T,
    easing: Option<Easing>,
}

fn parse_stop_easings(stops: &[KeyframeStop]) -> Vec<Option<Easing>> {
    stops
        .iter()
        .map(|stop| stop.easing.as_deref().map(Easing::parse))
        .collect()
}

/// Samples one property across a keyframe stop list, synthesizing implicit
/// `0%`/`100%` stops from `base` when the property is omitted at an endpoint.
///
/// This also handles intermediate stops that omit a property correctly: they
/// simply do not participate in that property's track, so interpolation runs
/// between the nearest stops that actually declare it.
fn sample_property<T: Clone>(
    base: Option<T>,
    stops: &[KeyframeStop],
    easings: &[Option<Easing>],
    progress: f32,
    fallback_easing: Easing,
    get: impl Fn(&Style) -> Option<T>,
    lerp: impl Fn(T, T, f32) -> T,
) -> Option<T> {
    let progress = progress.clamp(0.0, 1.0);
    let mut track: Vec<TrackPoint<T>> = stops
        .iter()
        .enumerate()
        .filter_map(|(index, stop)| {
            get(&stop.style).map(|value| TrackPoint {
                offset: stop.offset.clamp(0.0, 1.0),
                value,
                easing: easings.get(index).copied().flatten(),
            })
        })
        .collect();

    if track.is_empty() {
        return None;
    }

    track.sort_by(|a, b| {
        a.offset
            .partial_cmp(&b.offset)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    if let Some(base) = base {
        if track[0].offset > 1e-4 {
            track.insert(
                0,
                TrackPoint {
                    offset: 0.0,
                    value: base.clone(),
                    easing: None,
                },
            );
        }
        let last = track.len() - 1;
        if track[last].offset < 1.0 - 1e-4 {
            track.push(TrackPoint {
                offset: 1.0,
                value: base,
                easing: None,
            });
        }
    }

    if track.len() == 1 {
        return Some(track[0].value.clone());
    }
    // Endpoints still pass through the lerp: when the two endpoint types
    // differ (length vs percentage, keyword vs length positions), the
    // interpolated value at progress 0/1 serializes as a calc() rather
    // than the verbatim specified value.
    if progress <= track[0].offset {
        let (a, b) = (track[0].value.clone(), track[1].value.clone());
        return Some(lerp(a, b, 0.0));
    }

    let last_idx = track.len() - 1;
    if progress >= track[last_idx].offset {
        let (a, b) = (
            track[last_idx - 1].value.clone(),
            track[last_idx].value.clone(),
        );
        return Some(lerp(a, b, 1.0));
    }

    for i in 0..last_idx {
        let lo = &track[i];
        let hi = &track[i + 1];
        if progress >= lo.offset && progress <= hi.offset {
            let span = hi.offset - lo.offset;
            if span <= 1e-6 {
                return Some(hi.value.clone());
            }
            let segment_t = ((progress - lo.offset) / span).clamp(0.0, 1.0);
            let easing = lo.easing.unwrap_or(fallback_easing);
            return Some(lerp(
                lo.value.clone(),
                hi.value.clone(),
                easing.evaluate(segment_t),
            ));
        }
    }

    Some(track[last_idx].value.clone())
}

fn lerp_transform_string(a: String, b: String, t: f32) -> String {
    crate::interpolate::lerp_css_string(&a, &b, t)
}

fn lerp_style_string(a: String, b: String, t: f32) -> String {
    crate::interpolate::lerp_css_string(&a, &b, t)
}

/// Identity value for a Phase-5 property when a keyframe authored a
/// CSS-wide `initial`/`unset` keyword (stored in `css_keywords`, not the
/// typed field): interpolation treats it as the property's initial value.
fn css_keyword_identity(style: &Style, norm: &str, identity: &str) -> Option<String> {
    for (k, kw) in &style.css_keywords {
        let nk = k.trim().to_ascii_lowercase().replace(['-', '_'], "");
        if nk == norm
            && matches!(
                kw,
                j2v_types::style::CssWideKeyword::Initial
                    | j2v_types::style::CssWideKeyword::Unset
            )
        {
            return Some(identity.to_string());
        }
    }
    None
}

fn apply_styling_tracks(
    dst: &mut Style,
    stops: &[KeyframeStop],
    easings: &[Option<Easing>],
    progress: f32,
    fallback_easing: Easing,
) {
    macro_rules! apply {
        ($field:ident, $lerp:expr) => {{
            let base = dst.$field.clone();
            if let Some(value) = sample_property(
                base,
                stops,
                easings,
                progress,
                fallback_easing,
                |s| s.$field.clone(),
                $lerp,
            ) {
                dst.$field = Some(value);
            }
        }};
    }

    apply!(color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(background_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(box_shadow, |a, b, t| lerp_box_shadow(&a, &b, t));
    apply!(filter, lerp_style_string);
    apply!(border_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(clip_path, lerp_style_string);
    apply!(border_radius, lerp_length_percentage_val);
    apply!(border_top_left_radius, lerp_length_percentage_val);
    apply!(border_top_right_radius, lerp_length_percentage_val);
    apply!(border_bottom_left_radius, lerp_length_percentage_val);
    apply!(border_bottom_right_radius, lerp_length_percentage_val);
    apply!(border_width, lerp_length_percentage_val);
    apply!(letter_spacing, lerp_length_percentage_val);
    apply!(outline_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(outline_width, lerp_length_percentage_val);
    apply!(outline_offset, lerp_length_percentage_val);
    apply!(backdrop_filter, lerp_style_string);
    apply!(border_top_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(border_right_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(border_bottom_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(border_left_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(text_stroke_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(text_decoration_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply!(border_top_width, lerp_length_percentage_val);
    apply!(border_right_width, lerp_length_percentage_val);
    apply!(border_bottom_width, lerp_length_percentage_val);
    apply!(border_left_width, lerp_length_percentage_val);
    apply!(word_spacing, lerp_length_percentage_val);
    apply!(text_stroke_width, lerp_length_percentage_val);
    apply!(text_decoration_thickness, lerp_length_percentage_val);
    apply!(text_shadow, |a, b, t| lerp_box_shadow(&a, &b, t));
    apply!(background_position, lerp_style_string);
    apply!(background_size, lerp_style_string);
    apply!(mask_position, lerp_style_string);
    apply!(mask_size, lerp_style_string);
    apply!(display, |a: j2v_types::style::Display, b, t| {
        use j2v_types::style::Display;
        // CSS Display 4: `none` only appears at the exact endpoint it
        // belongs to; inside (0, 1) the non-`none` value holds.
        match (a, b) {
            (x, Display::None) if t < 1.0 => x,
            (Display::None, y) if t > 0.0 => y,
            _ if t < 0.5 => a,
            _ => b,
        }
    });
    apply!(visibility, |a, b, t| if t < 0.5 { a } else { b });
    apply!(mix_blend_mode, |a, b, t| if t < 0.5 { a } else { b });
    apply!(border_style, |a, b, t| if t < 0.5 { a } else { b });

    // Phase 5: individual transforms & motion path. The getter also maps
    // `initial`/`unset` keyword stops onto their identity values so e.g.
    // `translate: initial -> 20px` interpolates from zero.
    macro_rules! apply_id {
        ($field:ident, $norm:expr, $identity:expr, $lerp:expr) => {{
            let base = dst.$field.clone();
            if let Some(value) = sample_property(
                base,
                stops,
                easings,
                progress,
                fallback_easing,
                |s| {
                    s.$field
                        .clone()
                        .or_else(|| css_keyword_identity(s, $norm, $identity))
                },
                $lerp,
            ) {
                dst.$field = Some(value);
            }
        }};
    }
    apply_id!(translate, "translate", "none", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_translate_value(&a, &b, t)
    });
    apply_id!(scale, "scale", "none", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_scale_value(&a, &b, t)
    });
    apply_id!(rotate, "rotate", "none", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_rotate_value(&a, &b, t)
    });
    // Phase 7: background position axes + border-image tracks. Keyword
    // stops map onto their initial values (`0%`, `100%`, `1`, `0`).
    apply_id!(background_position_x, "backgroundpositionx", "0%", lerp_style_string);
    apply_id!(background_position_y, "backgroundpositiony", "0%", lerp_style_string);
    apply_id!(border_image_slice, "borderimageslice", "100%", lerp_style_string);
    apply_id!(border_image_width, "borderimagewidth", "1", lerp_style_string);
    apply_id!(border_image_outset, "borderimageoutset", "0", lerp_style_string);
    apply_id!(offset, "offset", "none", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_offset_shorthand_value(&a, &b, t)
    });
    apply_id!(offset_path, "offsetpath", "none", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_offset_path_value(&a, &b, t)
    });
    apply_id!(offset_distance, "offsetdistance", "0px", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_offset_distance_value(&a, &b, t)
    });
    apply_id!(offset_rotate, "offsetrotate", "auto", |a: String, b: String, t: f32| {
        crate::motion_lerp::lerp_offset_rotate_value(&a, &b, t)
    });
    apply_id!(offset_anchor, "offsetanchor", "auto", lerp_style_string);
    apply_id!(offset_position, "offsetposition", "normal", lerp_style_string);

    // Phase 8: multi-column tracks. `column-count` lerps as a rounded
    // integer >= 1; `column-rule-width` keywords map to their used px
    // (thin 1 / medium 3 / thick 5) before lerping.
    apply!(column_rule_color, |a, b, t| lerp_color_oklab(a, b, t));
    apply_id!(columns, "columns", "auto", lerp_style_string);
    apply_id!(list_style_image, "liststyleimage", "none", lerp_style_string);
    {
        let base = dst.column_count.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.column_count
                    .clone()
                    .or_else(|| css_keyword_identity(s, "columncount", "auto"))
            },
            |a: String, b: String, t: f32| {
                let num = |v: &str| -> f32 {
                    v.trim().parse::<f32>().unwrap_or(1.0)
                };
                let a_num = num(&a);
                let b_num = num(&b);
                let v = (a_num + (b_num - a_num) * t).round().max(1.0);
                if v == 1.0 && a.trim().eq_ignore_ascii_case("auto") && t < 0.5 {
                    "auto".to_string()
                } else {
                    format!("{}", v as i64)
                }
            },
        ) {
            dst.column_count = Some(value);
        }
    }
    {
        use j2v_types::values::LengthPercentageAuto as Lpa;
        let base = dst.column_width.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.column_width.clone().or_else(|| {
                    css_keyword_identity(s, "columnwidth", "auto").and_then(|v| {
                        j2v_types::style_string::parse_column_width_value(&v)
                    })
                })
            },
            |a: Lpa, b: Lpa, t: f32| {
                let to_lp = |v: &Lpa| match v {
                    Lpa::Points(p) => Some(LengthPercentage::Points(*p)),
                    Lpa::Percent(p) => Some(LengthPercentage::Percent(*p)),
                    Lpa::Relative(r) => Some(LengthPercentage::Relative(r.clone())),
                    Lpa::Calc(c) => Some(LengthPercentage::Calc(c.clone())),
                    Lpa::Auto => None,
                };
                match (to_lp(&a), to_lp(&b)) {
                    (Some(x), Some(y)) => match lerp_length_percentage_val(x, y, t) {
                        LengthPercentage::Points(p) => Lpa::Points(p),
                        LengthPercentage::Percent(p) => Lpa::Percent(p),
                        LengthPercentage::Relative(r) => Lpa::Relative(r),
                        LengthPercentage::Calc(c) => Lpa::Calc(c),
                    },
                    _ if t < 0.5 => a,
                    _ => b,
                }
            },
        ) {
            dst.column_width = Some(value);
        }
    }
    {
        let base = dst.column_rule_width.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.column_rule_width
                    .clone()
                    .or_else(|| css_keyword_identity(s, "columnrulewidth", "medium"))
            },
            |a: String, b: String, t: f32| {
                let px = |v: &str| -> f32 {
                    match v.trim().to_ascii_lowercase().as_str() {
                        "thin" => 1.0,
                        "medium" => 3.0,
                        "thick" => 5.0,
                        other => other
                            .trim_end_matches("px")
                            .trim()
                            .parse::<f32>()
                            .unwrap_or(3.0),
                    }
                };
                let (pa, pb) = (px(&a), px(&b));
                let v = pa + (pb - pa) * t;
                if (v * 10000.0).round() % 10000.0 == 0.0 {
                    format!("{}px", v.round() as i64)
                } else {
                    let s = format!("{v:.4}");
                    format!("{}px", s.trim_end_matches('0').trim_end_matches('.'))
                }
            },
        ) {
            dst.column_rule_width = Some(value);
        }
    }

    // Phase 6: typography tracks. Keyword stops map onto their identity
    // values (initial font-stretch is 100%, text-indent 0px, tab-size 8).
    {
        use j2v_types::style::FontStretch;
        let base = dst.font_stretch.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.font_stretch.clone().or_else(|| {
                    css_keyword_identity(s, "fontstretch", "100%")
                        .and_then(|v| FontStretch::from_css_str(&v))
                })
            },
            lerp_font_stretch_value,
        ) {
            dst.font_stretch = Some(value);
        }
    }
    {
        use j2v_types::style::TextIndent;
        let base = dst.text_indent.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.text_indent.clone().or_else(|| {
                    css_keyword_identity(s, "textindent", "0px")
                        .and_then(|v| TextIndent::from_css_str(&v))
                })
            },
            lerp_text_indent_value,
        ) {
            dst.text_indent = Some(value);
        }
    }
    {
        use j2v_types::style::TextUnderlineOffset;
        let base = dst.text_underline_offset.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.text_underline_offset.clone().or_else(|| {
                    css_keyword_identity(s, "textunderlineoffset", "auto")
                        .and_then(|v| TextUnderlineOffset::from_css_str(&v))
                })
            },
            lerp_text_underline_offset_value,
        ) {
            dst.text_underline_offset = Some(value);
        }
    }
    {
        use j2v_types::style::TabSize;
        let base = dst.tab_size.clone();
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| {
                s.tab_size.clone().or_else(|| {
                    css_keyword_identity(s, "tabsize", "8")
                        .and_then(|v| TabSize::from_css_str(&v))
                })
            },
            lerp_tab_size_value,
        ) {
            dst.tab_size = Some(value);
        }
    }
    {
        // `text-decoration-line` is discrete; sampled values also sync
        // the legacy single-line enum used by painters.
        let base = dst.text_decoration_line;
        if let Some(value) = sample_property(
            base,
            stops,
            easings,
            progress,
            fallback_easing,
            |s| s.text_decoration_line,
            |a, b, t| if t < 0.5 { a } else { b },
        ) {
            dst.text_decoration_line = Some(value);
            dst.text_decoration = Some(value.to_text_decoration());
        }
    }
    apply!(webkit_text_fill_color, |a, b, t| lerp_color_oklab(a, b, t));
}

fn lerp_font_stretch_value(
    a: j2v_types::style::FontStretch,
    b: j2v_types::style::FontStretch,
    t: f32,
) -> j2v_types::style::FontStretch {
    use j2v_types::style::FontStretch;
    match (a.percent_value(), b.percent_value()) {
        (Some(pa), Some(pb)) => FontStretch::Percent((pa + (pb - pa) * t).max(0.0)),
        _ => {
            if t < 0.5 {
                a
            } else {
                b
            }
        }
    }
}

fn lerp_text_indent_value(
    a: j2v_types::style::TextIndent,
    b: j2v_types::style::TextIndent,
    t: f32,
) -> j2v_types::style::TextIndent {
    use j2v_types::style::TextIndent;
    if a.hanging != b.hanging || a.each_line != b.each_line {
        return if t < 0.5 { a } else { b };
    }
    TextIndent {
        length: lerp_length_percentage_val(a.length, b.length, t),
        hanging: a.hanging,
        each_line: a.each_line,
    }
}

fn lerp_text_underline_offset_value(
    a: j2v_types::style::TextUnderlineOffset,
    b: j2v_types::style::TextUnderlineOffset,
    t: f32,
) -> j2v_types::style::TextUnderlineOffset {
    use j2v_types::style::TextUnderlineOffset;
    match (a, b) {
        (TextUnderlineOffset::Length(la), TextUnderlineOffset::Length(lb)) => {
            TextUnderlineOffset::Length(lerp_length_percentage_val(la, lb, t))
        }
        (x, y) => {
            if t < 0.5 {
                x
            } else {
                y
            }
        }
    }
}

fn lerp_tab_size_value(
    a: j2v_types::style::TabSize,
    b: j2v_types::style::TabSize,
    t: f32,
) -> j2v_types::style::TabSize {
    use j2v_types::style::TabSize;
    match (a, b) {
        (TabSize::Number(na), TabSize::Number(nb)) => {
            TabSize::Number((na + (nb - na) * t).max(0.0))
        }
        (TabSize::Length(la), TabSize::Length(lb)) => {
            let v = lerp_length_percentage_val(la, lb, t);
            TabSize::Length(match v {
                LengthPercentage::Points(p) => LengthPercentage::Points(p.max(0.0)),
                other => other,
            })
        }
        (x, y) => {
            if t < 0.5 {
                x
            } else {
                y
            }
        }
    }
}

fn lerp_length_percentage_val(a: LengthPercentage, b: LengthPercentage, t: f32) -> LengthPercentage {
    match (a.clone(), b.clone()) {
        (LengthPercentage::Points(pa), LengthPercentage::Points(pb)) => {
            LengthPercentage::Points(pa + (pb - pa) * t)
        }
        (LengthPercentage::Percent(pa), LengthPercentage::Percent(pb)) => {
            LengthPercentage::Percent(pa + (pb - pa) * t)
        }
        _ => {
            // Mixed length/percentage endpoints interpolate component-wise
            // into a calc() (`calc(60% + 11.2px)`), per CSS Values.
            let components = |lp: &LengthPercentage| -> Option<(f32, f32)> {
                match lp {
                    LengthPercentage::Points(px) => Some((0.0, *px)),
                    LengthPercentage::Percent(pct) => Some((*pct, 0.0)),
                    LengthPercentage::Calc(calc) if !calc.is_general() && calc.min_px.is_none() && calc.max_px.is_none() => {
                        Some((calc.pct, calc.px))
                    }
                    _ => None,
                }
            };
            match (components(&a), components(&b)) {
                (Some((pct_a, px_a)), Some((pct_b, px_b))) => {
                    let pct = pct_a + (pct_b - pct_a) * t;
                    let px = px_a + (px_b - px_a) * t;
                    // Percentage involvement is by endpoint type, not
                    // value: `0%` is still a percentage (`16px -> 0%`
                    // serializes `calc(0% + 16px)` at t=0, `0%` at t=1).
                    let endpoint_has_pct = |lp: &LengthPercentage| match lp {
                        LengthPercentage::Percent(_) => true,
                        LengthPercentage::Calc(c) => {
                            c.pct != 0.0
                                || c.expr
                                    .as_ref()
                                    .is_some_and(|e| e.contains_percent())
                        }
                        _ => false,
                    };
                    let either_pct = endpoint_has_pct(&a) || endpoint_has_pct(&b);
                    if !either_pct {
                        LengthPercentage::Points(px)
                    } else if px_a == 0.0 && px_b == 0.0 {
                        LengthPercentage::Percent(pct)
                    } else if pct == 0.0 && px != 0.0 {
                        // Preserve the `calc(0% + Xpx)` serialization the
                        // affine form would collapse to a bare length.
                        LengthPercentage::Calc(j2v_types::values::MixedLengthCalc::from_expr(
                            j2v_types::values::CalcExpr::Add(
                                Box::new(j2v_types::values::CalcExpr::Pct(pct)),
                                Box::new(j2v_types::values::CalcExpr::Px(px)),
                            ),
                        ))
                    } else if px == 0.0 {
                        LengthPercentage::Percent(pct)
                    } else {
                        LengthPercentage::Calc(j2v_types::values::MixedLengthCalc::new(pct, px))
                    }
                }
                _ => {
                    let px_a = a.to_px();
                    let px_b = b.to_px();
                    LengthPercentage::Points(px_a + (px_b - px_a) * t)
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::animation::KeyframeStop;

    #[test]
    fn test_parse_animation_shorthand() {
        let s = "spin 2s linear 0.5s infinite alternate forwards";
        let spec = parse_single_animation_shorthand(s, 30.0).expect("should parse");
        assert_eq!(spec.name, "spin");
        assert_eq!(spec.duration, 2.0);
        assert_eq!(spec.delay, 0.5);
        assert_eq!(spec.timing_function, Easing::Linear);
        assert_eq!(spec.iteration_count, AnimationIteration::Infinite);
        assert_eq!(spec.direction, AnimationDirection::Alternate);
        assert_eq!(spec.fill_mode, AnimationFillMode::Forwards);
    }

    #[test]
    fn test_parse_comma_separated_shorthands() {
        let s = "spin 3s linear infinite, pulse 1.5s ease-in-out infinite alternate";
        let specs = parse_animation_shorthand_list(s, 30.0);
        assert_eq!(specs.len(), 2);
        assert_eq!(specs[0].name, "spin");
        assert_eq!(specs[0].duration, 3.0);
        assert_eq!(specs[1].name, "pulse");
        assert_eq!(specs[1].duration, 1.5);
        assert_eq!(specs[1].direction, AnimationDirection::Alternate);
    }

    #[test]
    fn test_calculate_animation_progress_cycles() {
        let spec = ParsedAnimationSpec {
            name: "test".to_string(),
            duration: 2.0,
            delay: 1.0,
            iteration_count: AnimationIteration::Count(2.0),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::Both,
            ..Default::default()
        };

        // Before delay (backwards fill)
        assert_eq!(calculate_animation_progress(&spec, 0.5), Some(0.0));
        // Cycle 1 at 50%
        assert!((calculate_animation_progress(&spec, 2.0).unwrap() - 0.5).abs() < 1e-3);
        // Cycle 2 at start
        assert!((calculate_animation_progress(&spec, 3.0).unwrap() - 0.0).abs() < 1e-3);
        // Completed at 5.0s (forwards fill)
        assert_eq!(calculate_animation_progress(&spec, 6.0), Some(1.0));
    }

    #[test]
    fn test_calculate_animation_progress_alternate() {
        let spec = ParsedAnimationSpec {
            name: "pulse".to_string(),
            duration: 1.0,
            delay: 0.0,
            iteration_count: AnimationIteration::Infinite,
            direction: AnimationDirection::Alternate,
            ..Default::default()
        };

        // First cycle: 0 -> 1
        assert!((calculate_animation_progress(&spec, 0.5).unwrap() - 0.5).abs() < 1e-3);
        // Second cycle: 1 -> 0 (reversed)
        assert!((calculate_animation_progress(&spec, 1.25).unwrap() - 0.75).abs() < 1e-3);
        assert!((calculate_animation_progress(&spec, 1.5).unwrap() - 0.5).abs() < 1e-3);
    }

    #[test]
    fn test_evaluate_css_transform_opacity() {
        let mut keyframes = BTreeMap::new();
        let rule = KeyframesRule::new(
            "fade_scale",
            vec![
                KeyframeStop {
                    offset: 0.0,
                    style: Style {
                        opacity: Some(0.0),
                        transform: Some("scale(0.5)".to_string()),
                        ..Default::default()
                    },
                    easing: None,
                },
                KeyframeStop {
                    offset: 1.0,
                    style: Style {
                        opacity: Some(1.0),
                        transform: Some("scale(1.5)".to_string()),
                        ..Default::default()
                    },
                    easing: None,
                },
            ],
        );
        keyframes.insert("fade_scale".to_string(), rule);

        let spec = ParsedAnimationSpec {
            name: "fade_scale".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        };

        let (op, tf) = evaluate_css_transform_opacity(&[spec], &keyframes, 0.5);
        assert!((op.unwrap() - 0.5).abs() < 1e-3);
        assert_eq!(tf.unwrap(), "scale(1)");
    }

    #[test]
    fn test_negative_delay_starts_mid_cycle() {
        let spec = ParsedAnimationSpec {
            name: "spin".to_string(),
            duration: 2.0,
            delay: -0.5, // 0.5s into the 2.0s cycle
            iteration_count: AnimationIteration::Count(1.0),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::Forwards,
            ..Default::default()
        };

        // At local_time = 0.0, elapsed = 0.5s -> progress = 0.25
        let p0 = calculate_animation_progress(&spec, 0.0).expect("should be active");
        assert!((p0 - 0.25).abs() < 1e-3);

        // At local_time = 1.0, elapsed = 1.5s -> progress = 0.75
        let p1 = calculate_animation_progress(&spec, 1.0).expect("should be active");
        assert!((p1 - 0.75).abs() < 1e-3);

        // At local_time = 1.5, elapsed = 2.0s -> active duration reached, forwards holds at 1.0
        let p2 = calculate_animation_progress(&spec, 1.5).expect("should hold forwards");
        assert!((p2 - 1.0).abs() < 1e-3);
    }

    #[test]
    fn test_fractional_iteration_count_with_forwards() {
        let spec = ParsedAnimationSpec {
            name: "ping".to_string(),
            duration: 2.0,
            delay: 0.0,
            iteration_count: AnimationIteration::Count(2.5),
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::Forwards,
            ..Default::default()
        };

        // Total active duration = 2.0 * 2.5 = 5.0s
        // At t = 2.5s (cycle 1 at 0.5s -> 0.25 progress)
        let p = calculate_animation_progress(&spec, 2.5).unwrap();
        assert!((p - 0.25).abs() < 1e-3);

        // At t = 5.0s, completes at 2.5 cycles -> fraction is 0.5!
        let pend = calculate_animation_progress(&spec, 6.0).expect("forwards fill");
        assert!((pend - 0.5).abs() < 1e-3);
    }

    #[test]
    fn test_multistop_bounce_keyframes() {
        let mut keyframes = BTreeMap::new();
        let rule = KeyframesRule::new(
            "bounce-y",
            vec![
                KeyframeStop {
                    offset: 0.0,
                    style: Style {
                        transform: Some("translateY(0px)".to_string()),
                        ..Default::default()
                    },
                    easing: None,
                },
                KeyframeStop {
                    offset: 0.5,
                    style: Style {
                        transform: Some("translateY(-40px)".to_string()),
                        ..Default::default()
                    },
                    easing: None,
                },
                KeyframeStop {
                    offset: 1.0,
                    style: Style {
                        transform: Some("translateY(0px)".to_string()),
                        ..Default::default()
                    },
                    easing: None,
                },
            ],
        );
        keyframes.insert("bounce-y".to_string(), rule);

        let spec = ParsedAnimationSpec {
            name: "bounce-y".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        };

        // At t = 0.25, half-way between 0.0 and 0.5 -> translateY(-20px)
        let (_, tf1) = evaluate_css_transform_opacity(&[spec.clone()], &keyframes, 0.25);
        assert_eq!(tf1.unwrap(), "translateY(-20px)");

        // At t = 0.5, peak -> translateY(-40px)
        let (_, tf2) = evaluate_css_transform_opacity(&[spec.clone()], &keyframes, 0.5);
        assert_eq!(tf2.unwrap(), "translateY(-40px)");

        // At t = 0.75, half-way descending -> translateY(-20px)
        let (_, tf3) = evaluate_css_transform_opacity(&[spec], &keyframes, 0.75);
        assert_eq!(tf3.unwrap(), "translateY(-20px)");
    }

    #[test]
    fn test_per_keyframe_easing_override() {
        let mut keyframes = BTreeMap::new();
        let rule = KeyframesRule::new(
            "custom_easing",
            vec![
                KeyframeStop {
                    offset: 0.0,
                    style: Style {
                        opacity: Some(0.0),
                        ..Default::default()
                    },
                    easing: Some("ease-in".to_string()),
                },
                KeyframeStop {
                    offset: 1.0,
                    style: Style {
                        opacity: Some(1.0),
                        ..Default::default()
                    },
                    easing: None,
                },
            ],
        );
        keyframes.insert("custom_easing".to_string(), rule);

        let spec = ParsedAnimationSpec {
            name: "custom_easing".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear, // Overridden by ease-in in keyframe
            ..Default::default()
        };

        let (op, _) = evaluate_css_transform_opacity(&[spec], &keyframes, 0.5);
        // Linear at 0.5 would be 0.5; ease-in at 0.5 evaluates to ~0.315
        assert!(op.unwrap() < 0.45);
    }

    #[test]
    fn test_stacked_transform_animations() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "spin".to_string(),
            KeyframesRule::new(
                "spin",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            transform: Some("rotate(0deg)".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            transform: Some("rotate(360deg)".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        keyframes.insert(
            "float".to_string(),
            KeyframesRule::new(
                "float",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            transform: Some("translateY(0px)".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            transform: Some("translateY(-20px)".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );

        let specs = vec![
            ParsedAnimationSpec {
                name: "spin".to_string(),
                duration: 2.0,
                timing_function: Easing::Linear,
                ..Default::default()
            },
            ParsedAnimationSpec {
                name: "float".to_string(),
                duration: 1.0,
                timing_function: Easing::Linear,
                ..Default::default()
            },
        ];

        let (_, tf) = evaluate_css_transform_opacity(&specs, &keyframes, 0.5);
        let tf_str = tf.expect("should combine transforms");
        // At t=0.5: spin is at 0.25 (90deg), float is at 0.5 (-10px)
        assert!(tf_str.contains("rotate(90deg)"));
        assert!(tf_str.contains("translateY(-10px)"));
    }

    #[test]
    fn test_multiproperty_styling_interpolation() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "morph".to_string(),
            KeyframesRule::new(
                "morph",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            border_radius: Some(LengthPercentage::Points(10.0)),
                            letter_spacing: Some(LengthPercentage::Points(0.0)),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            border_radius: Some(LengthPercentage::Points(50.0)),
                            letter_spacing: Some(LengthPercentage::Points(4.0)),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );

        let specs = vec![ParsedAnimationSpec {
            name: "morph".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];

        let mut style = Style::default();
        evaluate_css_animation(&specs, &keyframes, &mut style, 0.5);

        match style.border_radius {
            Some(LengthPercentage::Points(p)) => assert!((p - 30.0).abs() < 1e-3),
            other => panic!("expected Points(30.0), got {:?}", other),
        }
        match style.letter_spacing {
            Some(LengthPercentage::Points(p)) => assert!((p - 2.0).abs() < 1e-3),
            other => panic!("expected Points(2.0), got {:?}", other),
        }
    }

    #[test]
    fn test_direction_and_fill_matrix() {
        let spec = |direction, fill_mode| ParsedAnimationSpec {
            name: "test".to_string(),
            duration: 1.0,
            delay: 0.0,
            iteration_count: AnimationIteration::Count(2.0),
            direction,
            fill_mode,
            ..Default::default()
        };

        for (direction, first, second) in [
            (AnimationDirection::Normal, 0.25, 0.25),
            (AnimationDirection::Reverse, 0.75, 0.75),
            (AnimationDirection::Alternate, 0.25, 0.75),
            (AnimationDirection::AlternateReverse, 0.75, 0.25),
        ] {
            let active = spec(direction, AnimationFillMode::None);
            assert!((calculate_animation_progress(&active, 0.25).unwrap() - first).abs() < 1e-3);
            assert!((calculate_animation_progress(&active, 1.25).unwrap() - second).abs() < 1e-3);
            assert_eq!(calculate_animation_progress(&active, 2.5), None);
        }

        // Forwards fill holds the final directed value.
        let forwards_normal = spec(AnimationDirection::Normal, AnimationFillMode::Forwards);
        assert_eq!(calculate_animation_progress(&forwards_normal, 2.5), Some(1.0));
        let forwards_reverse = spec(AnimationDirection::Reverse, AnimationFillMode::Forwards);
        assert_eq!(calculate_animation_progress(&forwards_reverse, 2.5), Some(0.0));
        let forwards_alternate = spec(AnimationDirection::Alternate, AnimationFillMode::Forwards);
        assert_eq!(calculate_animation_progress(&forwards_alternate, 2.5), Some(0.0));

        // Backwards fill before a positive delay uses the first directed value.
        for (direction, expected) in [
            (AnimationDirection::Normal, 0.0),
            (AnimationDirection::Reverse, 1.0),
            (AnimationDirection::Alternate, 0.0),
            (AnimationDirection::AlternateReverse, 1.0),
        ] {
            let mut delayed = spec(direction, AnimationFillMode::Backwards);
            delayed.delay = 1.0;
            assert_eq!(
                calculate_animation_progress(&delayed, 0.5),
                Some(expected)
            );
            assert!(calculate_animation_progress(&delayed, 1.5).is_some());
        }
    }

    #[test]
    fn test_zero_duration_fill_modes() {
        let mut spec = ParsedAnimationSpec {
            name: "instant".to_string(),
            duration: 0.0,
            direction: AnimationDirection::Normal,
            fill_mode: AnimationFillMode::Forwards,
            iteration_count: AnimationIteration::Count(1.0),
            ..Default::default()
        };
        assert_eq!(calculate_animation_progress(&spec, 0.0), Some(1.0));

        spec.fill_mode = AnimationFillMode::None;
        assert_eq!(calculate_animation_progress(&spec, 0.0), None);

        spec.fill_mode = AnimationFillMode::Backwards;
        spec.delay = 1.0;
        assert_eq!(calculate_animation_progress(&spec, 0.0), Some(0.0));
        assert_eq!(calculate_animation_progress(&spec, 1.0), None);

        spec.direction = AnimationDirection::Reverse;
        spec.fill_mode = AnimationFillMode::Forwards;
        spec.delay = 0.0;
        assert_eq!(calculate_animation_progress(&spec, 0.0), Some(0.0));

        spec.iteration_count = AnimationIteration::Infinite;
        assert_eq!(calculate_animation_progress(&spec, 0.0), None);
    }

    #[test]
    fn test_phase5_individual_and_offset_keyframe_tracks() {
        let stop = |offset: f32, translate: &str, scale: &str, rotate: &str, dist: &str| KeyframeStop {
            offset,
            style: Style {
                translate: Some(translate.to_string()),
                scale: Some(scale.to_string()),
                rotate: Some(rotate.to_string()),
                offset_distance: Some(dist.to_string()),
                offset_path: Some("path(\"M 0 0 L 200 0\")".to_string()),
                ..Default::default()
            },
            easing: None,
        };
        assert!(style_has_animatable_paint_props(&stop(0.0, "0px", "1", "0deg", "0%").style));
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "glide".to_string(),
            KeyframesRule::new(
                "glide",
                vec![
                    stop(0.0, "0px", "1", "0deg", "0%"),
                    stop(1.0, "100px 50px", "2", "90deg", "100%"),
                ],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "glide".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let mut style = Style {
            offset_path: Some("path(\"M 0 0 L 200 0\")".to_string()),
            ..Default::default()
        };
        evaluate_css_animation(&specs, &keyframes, &mut style, 0.5);
        assert_eq!(style.translate.as_deref(), Some("50px 25px"));
        assert_eq!(style.scale.as_deref(), Some("1.5"));
        assert_eq!(style.rotate.as_deref(), Some("45deg"));
        assert_eq!(style.offset_distance.as_deref(), Some("50%"));
        assert_eq!(
            style.offset_path.as_deref(),
            Some("path(\"M 0 0 L 200 0\")")
        );
    }

    #[test]
    fn test_implicit_end_stop_uses_base_opacity() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "fade-out".to_string(),
            KeyframesRule::new(
                "fade-out",
                vec![KeyframeStop {
                    offset: 1.0,
                    style: Style {
                        opacity: Some(0.0),
                        ..Default::default()
                    },
                    easing: None,
                }],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "fade-out".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let base = Style {
            opacity: Some(1.0),
            ..Default::default()
        };

        let (op, _) = evaluate_css_transform_opacity_with_base(&specs, &keyframes, &base, 0.5);
        assert!((op.expect("opacity should animate") - 0.5).abs() < 1e-3);
    }

    #[test]
    fn test_implicit_end_stop_uses_base_transform() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "slide-in".to_string(),
            KeyframesRule::new(
                "slide-in",
                vec![KeyframeStop {
                    offset: 1.0,
                    style: Style {
                        transform: Some("translateX(100px)".to_string()),
                        ..Default::default()
                    },
                    easing: None,
                }],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "slide-in".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let base = Style {
            transform: Some("translateX(0px)".to_string()),
            ..Default::default()
        };

        let (_, tf) = evaluate_css_transform_opacity_with_base(&specs, &keyframes, &base, 0.5);
        assert_eq!(tf.expect("transform should animate"), "translateX(50px)");
    }

    #[test]
    fn test_styling_evaluator_does_not_write_transform_or_opacity() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "mixed".to_string(),
            KeyframesRule::new(
                "mixed",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            color: Some(j2v_types::values::Color {
                                r: 1.0,
                                g: 0.0,
                                b: 0.0,
                                a: 1.0,
                            }),
                            opacity: Some(0.0),
                            transform: Some("translateX(0px)".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            color: Some(j2v_types::values::Color {
                                r: 0.0,
                                g: 0.0,
                                b: 1.0,
                                a: 1.0,
                            }),
                            opacity: Some(1.0),
                            transform: Some("translateX(100px)".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "mixed".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let base = Style {
            opacity: Some(1.0),
            transform: Some("translateX(0px)".to_string()),
            ..Default::default()
        };

        let mut styled = base.clone();
        evaluate_css_animation(&specs, &keyframes, &mut styled, 0.5);

        // Styling channels are applied once...
        let color = styled.color.expect("color should animate");
        // Oklab interpolation of red -> blue is neither endpoint at the midpoint.
        assert!(
            !((color.r > 0.99 && color.b < 0.01)
                || (color.b > 0.99 && color.r < 0.01)),
            "color should be interpolated, got {color:?}"
        );
        // ...but transform/opacity remain untouched for the fast path.
        assert_eq!(styled.opacity, Some(1.0));
        assert_eq!(styled.transform.as_deref(), Some("translateX(0px)"));

        let (op, tf) = evaluate_css_transform_opacity_with_base(&specs, &keyframes, &base, 0.5);
        assert!((op.expect("opacity") - 0.5).abs() < 1e-3);
        assert_eq!(tf.expect("transform"), "translateX(50px)");
    }

    #[test]
    fn test_intermediate_stop_without_property_uses_nearest_stops() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "fade".to_string(),
            KeyframesRule::new(
                "fade",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            opacity: Some(0.0),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 0.5,
                        style: Style::default(),
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            opacity: Some(1.0),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "fade".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let base = Style {
            opacity: Some(1.0),
            ..Default::default()
        };

        let (op, _) = evaluate_css_transform_opacity_with_base(&specs, &keyframes, &base, 0.25);
        assert!((op.expect("opacity") - 0.25).abs() < 1e-3);
    }

    fn red() -> j2v_types::values::Color {
        j2v_types::values::Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }
    }

    fn blue() -> j2v_types::values::Color {
        j2v_types::values::Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 }
    }

    #[test]
    fn directional_border_color_and_width_interpolate_midpoint() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "border".to_string(),
            KeyframesRule::new(
                "border",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            border_top_color: Some(red()),
                            border_right_color: Some(red()),
                            border_bottom_color: Some(red()),
                            border_left_color: Some(red()),
                            border_top_width: Some(LengthPercentage::Points(1.0)),
                            border_right_width: Some(LengthPercentage::Points(2.0)),
                            border_bottom_width: Some(LengthPercentage::Points(3.0)),
                            border_left_width: Some(LengthPercentage::Points(4.0)),
                            text_decoration_color: Some(red()),
                            text_decoration_thickness: Some(LengthPercentage::Points(0.0)),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            border_top_color: Some(blue()),
                            border_right_color: Some(blue()),
                            border_bottom_color: Some(blue()),
                            border_left_color: Some(blue()),
                            border_top_width: Some(LengthPercentage::Points(5.0)),
                            border_right_width: Some(LengthPercentage::Points(6.0)),
                            border_bottom_width: Some(LengthPercentage::Points(7.0)),
                            border_left_width: Some(LengthPercentage::Points(8.0)),
                            text_decoration_color: Some(blue()),
                            text_decoration_thickness: Some(LengthPercentage::Points(4.0)),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        assert!(style_has_animatable_paint_props(
            &keyframes["border"].stops[0].style
        ));
        let specs = vec![ParsedAnimationSpec {
            name: "border".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let mut style = Style::default();
        evaluate_css_animation(&specs, &keyframes, &mut style, 0.5);

        assert_eq!(style.border_top_width, Some(LengthPercentage::Points(3.0)));
        assert_eq!(style.border_right_width, Some(LengthPercentage::Points(4.0)));
        assert_eq!(style.border_bottom_width, Some(LengthPercentage::Points(5.0)));
        assert_eq!(style.border_left_width, Some(LengthPercentage::Points(6.0)));
        assert_eq!(
            style.text_decoration_thickness,
            Some(LengthPercentage::Points(2.0))
        );
        for color in [
            style.border_top_color,
            style.border_right_color,
            style.border_bottom_color,
            style.border_left_color,
            style.text_decoration_color,
        ] {
            let c = color.expect("directional color should animate");
            assert!(
                c.r > 0.05 && c.r < 0.95 && c.b > 0.05 && c.b < 0.95,
                "color should be interpolated at midpoint, got {c:?}"
            );
        }
    }

    #[test]
    fn html_phase1_multicol_fields_are_animatable_paint_props() {
        use j2v_types::values::{Color, LengthPercentageAuto};
        assert!(style_has_animatable_paint_props(&Style {
            column_count: Some("3".to_string()),
            ..Default::default()
        }));
        assert!(style_has_animatable_paint_props(&Style {
            column_width: Some(LengthPercentageAuto::Points(200.0)),
            ..Default::default()
        }));
        assert!(style_has_animatable_paint_props(&Style {
            column_rule_width: Some("2px".to_string()),
            ..Default::default()
        }));
        assert!(style_has_animatable_paint_props(&Style {
            column_rule_color: Some(Color::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        }));
        assert!(!style_has_animatable_paint_props(&Style::default()));
    }

    #[test]
    fn phase6_typography_tracks_interpolate() {
        use j2v_types::style::{
            FontStretch, TabSize, TextIndent, TextUnderlineOffset,
        };
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "typo".to_string(),
            KeyframesRule::new(
                "typo",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            font_stretch: Some(FontStretch::Percent(75.0)),
                            text_indent: Some(TextIndent {
                                length: LengthPercentage::Points(0.0),
                                hanging: true,
                                each_line: false,
                            }),
                            text_underline_offset: Some(TextUnderlineOffset::Length(
                                LengthPercentage::Points(0.0),
                            )),
                            tab_size: Some(TabSize::Number(4.0)),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            font_stretch: Some(FontStretch::Percent(125.0)),
                            text_indent: Some(TextIndent {
                                length: LengthPercentage::Points(50.0),
                                hanging: true,
                                each_line: false,
                            }),
                            text_underline_offset: Some(TextUnderlineOffset::Length(
                                LengthPercentage::Points(10.0),
                            )),
                            tab_size: Some(TabSize::Number(12.0)),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        assert!(style_has_animatable_paint_props(
            &keyframes["typo"].stops[0].style
        ));
        let specs = vec![ParsedAnimationSpec {
            name: "typo".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let mut style = Style::default();
        evaluate_css_animation(&specs, &keyframes, &mut style, 0.5);
        assert_eq!(
            style.font_stretch,
            Some(FontStretch::Percent(100.0))
        );
        assert_eq!(
            style.text_indent,
            Some(TextIndent {
                length: LengthPercentage::Points(25.0),
                hanging: true,
                each_line: false,
            })
        );
        assert_eq!(
            style.text_underline_offset,
            Some(TextUnderlineOffset::Length(LengthPercentage::Points(5.0)))
        );
        assert_eq!(style.tab_size, Some(TabSize::Number(8.0)));
    }

    #[test]
    fn text_stroke_and_text_shadow_interpolate() {
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "stroke".to_string(),
            KeyframesRule::new(
                "stroke",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            text_stroke_color: Some(red()),
                            text_stroke_width: Some(LengthPercentage::Points(0.0)),
                            text_shadow: Some("0px 0px 0px #000000".to_string()),
                            word_spacing: Some(LengthPercentage::Points(0.0)),
                            background_position: Some("0px 0px".to_string()),
                            background_size: Some("10px 10px".to_string()),
                            mask_position: Some("0% 0%".to_string()),
                            mask_size: Some("0px 0px".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            text_stroke_color: Some(blue()),
                            text_stroke_width: Some(LengthPercentage::Points(4.0)),
                            text_shadow: Some("0px 0px 10px #ffffff".to_string()),
                            word_spacing: Some(LengthPercentage::Points(6.0)),
                            background_position: Some("20px 0px".to_string()),
                            background_size: Some("30px 10px".to_string()),
                            mask_position: Some("100% 0%".to_string()),
                            mask_size: Some("20px 0px".to_string()),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "stroke".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];
        let mut style = Style::default();
        evaluate_css_animation(&specs, &keyframes, &mut style, 0.5);

        assert_eq!(style.text_stroke_width, Some(LengthPercentage::Points(2.0)));
        assert_eq!(style.word_spacing, Some(LengthPercentage::Points(3.0)));
        let c = style.text_stroke_color.expect("text stroke color should animate");
        assert!(c.r > 0.05 && c.r < 0.95 && c.b > 0.05 && c.b < 0.95, "got {c:?}");
        let shadow = style.text_shadow.expect("text shadow should animate");
        assert!(shadow.contains("5px"), "shadow blur should halve, got {shadow}");
        assert_eq!(
            style.background_position.as_deref(),
            Some("10px 0px")
        );
        assert_eq!(style.background_size.as_deref(), Some("20px 10px"));
        assert_eq!(style.mask_size.as_deref(), Some("10px 0px"));
    }

    #[test]
    fn discrete_visibility_and_mix_blend_mode_flip_at_half() {
        use j2v_types::style::{BorderStyle, MixBlendMode, Visibility};
        let mut keyframes = BTreeMap::new();
        keyframes.insert(
            "flip".to_string(),
            KeyframesRule::new(
                "flip",
                vec![
                    KeyframeStop {
                        offset: 0.0,
                        style: Style {
                            visibility: Some(Visibility::Visible),
                            mix_blend_mode: Some(MixBlendMode::Normal),
                            border_style: Some(BorderStyle::Solid),
                            ..Default::default()
                        },
                        easing: None,
                    },
                    KeyframeStop {
                        offset: 1.0,
                        style: Style {
                            visibility: Some(Visibility::Hidden),
                            mix_blend_mode: Some(MixBlendMode::Multiply),
                            border_style: Some(BorderStyle::Dashed),
                            ..Default::default()
                        },
                        easing: None,
                    },
                ],
            ),
        );
        let specs = vec![ParsedAnimationSpec {
            name: "flip".to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            ..Default::default()
        }];

        let mut before = Style::default();
        evaluate_css_animation(&specs, &keyframes, &mut before, 0.4);
        assert_eq!(before.visibility, Some(Visibility::Visible));
        assert_eq!(before.mix_blend_mode, Some(MixBlendMode::Normal));
        assert_eq!(before.border_style, Some(BorderStyle::Solid));

        let mut after = Style::default();
        evaluate_css_animation(&specs, &keyframes, &mut after, 0.6);
        assert_eq!(after.visibility, Some(Visibility::Hidden));
        assert_eq!(after.mix_blend_mode, Some(MixBlendMode::Multiply));
        assert_eq!(after.border_style, Some(BorderStyle::Dashed));
    }

    #[test]
    fn animation_composition_replace_vs_add_for_transform_and_opacity() {
        // Two layered animations contributing transform + opacity.
        let mut keyframes = BTreeMap::new();
        for (name, second) in [("a", false), ("b", true)] {
            let (op0, tf0, op1, tf1) = if second {
                (0.5, "translateX(10px)", 0.5, "translateX(20px)")
            } else {
                (0.5, "translateX(0px)", 0.5, "translateX(10px)")
            };
            keyframes.insert(
                name.to_string(),
                KeyframesRule::new(
                    name,
                    vec![
                        KeyframeStop {
                            offset: 0.0,
                            style: Style {
                                opacity: Some(op0),
                                transform: Some(tf0.to_string()),
                                ..Default::default()
                            },
                            easing: None,
                        },
                        KeyframeStop {
                            offset: 1.0,
                            style: Style {
                                opacity: Some(op1),
                                transform: Some(tf1.to_string()),
                                ..Default::default()
                            },
                            easing: None,
                        },
                    ],
                ),
            );
        }
        let mk = |name: &str, composition: AnimationComposition| ParsedAnimationSpec {
            name: name.to_string(),
            duration: 1.0,
            timing_function: Easing::Linear,
            composition,
            ..Default::default()
        };

        // Default (Add): opacity multiplies, transforms concatenate.
        let add_specs = vec![mk("a", AnimationComposition::Add), mk("b", AnimationComposition::Add)];
        let (op, tf) = evaluate_css_transform_opacity(&add_specs, &keyframes, 0.5);
        assert!((op.unwrap() - 0.25).abs() < 1e-3);
        let tf = tf.expect("transform");
        assert!(tf.contains("translateX(5px)") && tf.contains("translateX(15px)"), "got {tf}");

        // Replace on the second layer: it overrides the first entirely.
        let replace_specs = vec![
            mk("a", AnimationComposition::Add),
            mk("b", AnimationComposition::Replace),
        ];
        let (op, tf) = evaluate_css_transform_opacity(&replace_specs, &keyframes, 0.5);
        assert!((op.unwrap() - 0.5).abs() < 1e-3);
        assert_eq!(tf.expect("transform"), "translateX(15px)");

        // Parsing: both shorthand and longhand paths honour composition.
        let style = Style {
            animation: Some("a 1s linear, b 1s linear".to_string()),
            animation_composition: Some("add, replace".to_string()),
            ..Default::default()
        };
        let specs = parse_animation_specs(&style, 30.0);
        assert_eq!(specs[0].composition, AnimationComposition::Add);
        assert_eq!(specs[1].composition, AnimationComposition::Replace);

        let style = Style {
            animation_name: Some("a, b".to_string()),
            animation_duration: Some("1s, 1s".to_string()),
            animation_composition: Some("accumulate, replace".to_string()),
            ..Default::default()
        };
        let specs = parse_animation_specs(&style, 30.0);
        assert_eq!(specs[0].composition, AnimationComposition::Add);
        assert_eq!(specs[1].composition, AnimationComposition::Replace);

        // No composition declared: historical Add default is preserved.
        let style = Style {
            animation: Some("a 1s linear, b 1s linear".to_string()),
            ..Default::default()
        };
        let specs = parse_animation_specs(&style, 30.0);
        assert!(specs.iter().all(|s| s.composition == AnimationComposition::Add));
    }
}
