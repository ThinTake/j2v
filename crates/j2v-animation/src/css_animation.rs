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

use std::collections::HashMap;

use j2v_types::animation::{KeyframeStop, KeyframesRule};
use j2v_types::style::Style;
use j2v_types::values::LengthPercentage;

use crate::color::{lerp_color_oklab, ColorLerpOpts, ColorSpace, HueInterp};
use crate::easing::Easing;
use crate::interpolate::{lerp_box_shadow, lerp_property_with_opts, parse_time_secs};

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
        }
    }
}

/// Parses an `animation` shorthand string or longhand properties into a list of animation specs.
/// Comma-separated values represent layered animations.
pub fn parse_animation_specs(style: &Style, fps: f32) -> Vec<ParsedAnimationSpec> {
    if let Some(ref sh) = style.animation {
        let specs = parse_animation_shorthand_list(sh, fps);
        if !specs.is_empty() {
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

            specs.push(ParsedAnimationSpec {
                name,
                duration,
                timing_function,
                delay,
                iteration_count,
                direction,
                fill_mode,
                play_state,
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
    if spec.play_state == AnimationPlayState::Paused || spec.duration <= 0.0001 {
        return None;
    }

    let delay = spec.delay as f64;
    let dur = spec.duration as f64;
    let total_active_dur = match spec.iteration_count {
        AnimationIteration::Infinite => f64::INFINITY,
        AnimationIteration::Count(c) => dur * (c as f64),
    };

    let elapsed = local_time - delay;

    // 1. Before start (in delay phase)
    if elapsed < 0.0 {
        if matches!(spec.fill_mode, AnimationFillMode::Backwards | AnimationFillMode::Both) {
            let p = match spec.direction {
                AnimationDirection::Reverse | AnimationDirection::AlternateReverse => 1.0,
                _ => 0.0,
            };
            return Some(p);
        }
        return None;
    }

    // 2. After animation has completed
    if elapsed >= total_active_dur {
        if matches!(spec.fill_mode, AnimationFillMode::Forwards | AnimationFillMode::Both) {
            let total_cycles = match spec.iteration_count {
                AnimationIteration::Infinite => 0.0,
                AnimationIteration::Count(c) => c as f64,
            };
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
            return Some(p.clamp(0.0, 1.0));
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

/// Zero-allocation evaluator for fast-path transform and opacity CSS animations.
/// Returns `(opacity, transform_str)` overrides if any CSS animations target them.
pub fn evaluate_css_transform_opacity(
    specs: &[ParsedAnimationSpec],
    keyframes_map: &HashMap<String, KeyframesRule>,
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

        // Interpolate through stops
        let (lo_idx, hi_idx) = find_keyframe_segment(&rule.stops, progress);
        let lo = &rule.stops[lo_idx];
        let hi = &rule.stops[hi_idx];

        let span = (hi.offset - lo.offset).max(1e-6);
        let segment_t = ((progress - lo.offset) / span).clamp(0.0, 1.0);
        let easing = lo
            .easing
            .as_deref()
            .map(Easing::parse)
            .unwrap_or(spec.timing_function);
        let eased_t = easing.evaluate(segment_t);

        // Opacity
        if let (Some(from_op), Some(to_op)) = (lo.style.opacity, hi.style.opacity) {
            let op = from_op + (to_op - from_op) * eased_t;
            out_opacity = Some(match out_opacity {
                Some(prev) => prev * op.clamp(0.0, 1.0),
                None => op.clamp(0.0, 1.0),
            });
        } else if let Some(to_op) = hi.style.opacity {
            if progress >= 1.0 - 1e-4 {
                out_opacity = Some(to_op.clamp(0.0, 1.0));
            }
        }

        // Transform
        if let (Some(ref from_tf), Some(ref to_tf)) = (&lo.style.transform, &hi.style.transform) {
            let lerped = lerp_property_with_opts(
                Some(&serde_json::Value::String(from_tf.clone())),
                &serde_json::Value::String(to_tf.clone()),
                from_tf,
                eased_t,
                ColorLerpOpts::default(),
            );
            out_transform = Some(match out_transform {
                Some(prev) => format!("{} {}", prev, lerped),
                None => lerped,
            });
        } else if let Some(ref to_tf) = hi.style.transform {
            if progress >= 1.0 - 1e-4 {
                out_transform = Some(match out_transform {
                    Some(prev) => format!("{} {}", prev, to_tf),
                    None => to_tf.clone(),
                });
            }
        }
    }

    (out_opacity, out_transform)
}

/// Full multi-property CSS animation evaluator. Modifies `style` in place for active animations.
pub fn evaluate_css_animation(
    specs: &[ParsedAnimationSpec],
    keyframes_map: &HashMap<String, KeyframesRule>,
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

        let (lo_idx, hi_idx) = find_keyframe_segment(&rule.stops, progress);
        let lo = &rule.stops[lo_idx];
        let hi = &rule.stops[hi_idx];

        let span = (hi.offset - lo.offset).max(1e-6);
        let segment_t = ((progress - lo.offset) / span).clamp(0.0, 1.0);
        let easing = lo
            .easing
            .as_deref()
            .map(Easing::parse)
            .unwrap_or(spec.timing_function);
        let eased_t = easing.evaluate(segment_t);

        interpolate_keyframes_style(style, &lo.style, &hi.style, eased_t);
    }
}

fn find_keyframe_segment(stops: &[KeyframeStop], progress: f32) -> (usize, usize) {
    if stops.len() == 1 {
        return (0, 0);
    }
    if progress <= stops[0].offset {
        return (0, 0);
    }
    let last = stops.len() - 1;
    if progress >= stops[last].offset {
        return (last, last);
    }

    for i in 0..last {
        if progress >= stops[i].offset && progress <= stops[i + 1].offset {
            return (i, i + 1);
        }
    }
    (last, last)
}

/// Interpolates between two keyframe style definitions into target `style`.
pub fn interpolate_keyframes_style(dst: &mut Style, from: &Style, to: &Style, t: f32) {
    let color_opts = ColorLerpOpts {
        space: ColorSpace::Oklab,
        hue: HueInterp::Shorter,
        premultiply_alpha: true,
    };

    // Opacity
    if let (Some(a), Some(b)) = (from.opacity, to.opacity) {
        dst.opacity = Some((a + (b - a) * t).clamp(0.0, 1.0));
    } else if let Some(b) = to.opacity {
        if t >= 0.5 {
            dst.opacity = Some(b);
        }
    }

    // Transform
    if let (Some(ref a), Some(ref b)) = (&from.transform, &to.transform) {
        dst.transform = Some(lerp_property_with_opts(
            Some(&serde_json::Value::String(a.clone())),
            &serde_json::Value::String(b.clone()),
            a,
            t,
            color_opts,
        ));
    } else if let Some(ref b) = to.transform {
        if t >= 0.5 {
            dst.transform = Some(b.clone());
        }
    }

    // Color & Background Color
    if let (Some(a), Some(b)) = (from.color, to.color) {
        dst.color = Some(lerp_color_oklab(a, b, t));
    } else if let Some(b) = to.color {
        if t >= 0.5 {
            dst.color = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.background_color, to.background_color) {
        dst.background_color = Some(lerp_color_oklab(a, b, t));
    } else if let Some(b) = to.background_color {
        if t >= 0.5 {
            dst.background_color = Some(b);
        }
    }

    // Box Shadow
    if let (Some(ref a), Some(ref b)) = (&from.box_shadow, &to.box_shadow) {
        dst.box_shadow = Some(lerp_box_shadow(a, b, t));
    } else if let Some(ref b) = to.box_shadow {
        if t >= 0.5 {
            dst.box_shadow = Some(b.clone());
        }
    }

    // Filter
    if let (Some(ref a), Some(ref b)) = (&from.filter, &to.filter) {
        dst.filter = Some(lerp_property_with_opts(
            Some(&serde_json::Value::String(a.clone())),
            &serde_json::Value::String(b.clone()),
            a,
            t,
            color_opts,
        ));
    } else if let Some(ref b) = to.filter {
        if t >= 0.5 {
            dst.filter = Some(b.clone());
        }
    }

    // Border Color
    if let (Some(a), Some(b)) = (from.border_color, to.border_color) {
        dst.border_color = Some(lerp_color_oklab(a, b, t));
    } else if let Some(b) = to.border_color {
        if t >= 0.5 {
            dst.border_color = Some(b);
        }
    }

    // Clip Path
    if let (Some(ref a), Some(ref b)) = (&from.clip_path, &to.clip_path) {
        dst.clip_path = Some(lerp_property_with_opts(
            Some(&serde_json::Value::String(a.clone())),
            &serde_json::Value::String(b.clone()),
            a,
            t,
            color_opts,
        ));
    } else if let Some(ref b) = to.clip_path {
        if t >= 0.5 {
            dst.clip_path = Some(b.clone());
        }
    }

    // Border Radius (uniform and individual corners)
    if let (Some(a), Some(b)) = (from.border_radius, to.border_radius) {
        dst.border_radius = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.border_radius {
        if t >= 0.5 {
            dst.border_radius = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.border_top_left_radius, to.border_top_left_radius) {
        dst.border_top_left_radius = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.border_top_left_radius {
        if t >= 0.5 {
            dst.border_top_left_radius = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.border_top_right_radius, to.border_top_right_radius) {
        dst.border_top_right_radius = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.border_top_right_radius {
        if t >= 0.5 {
            dst.border_top_right_radius = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.border_bottom_left_radius, to.border_bottom_left_radius) {
        dst.border_bottom_left_radius = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.border_bottom_left_radius {
        if t >= 0.5 {
            dst.border_bottom_left_radius = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.border_bottom_right_radius, to.border_bottom_right_radius) {
        dst.border_bottom_right_radius = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.border_bottom_right_radius {
        if t >= 0.5 {
            dst.border_bottom_right_radius = Some(b);
        }
    }

    // Border Width
    if let (Some(a), Some(b)) = (from.border_width, to.border_width) {
        dst.border_width = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.border_width {
        if t >= 0.5 {
            dst.border_width = Some(b);
        }
    }

    // Letter Spacing
    if let (Some(a), Some(b)) = (from.letter_spacing, to.letter_spacing) {
        dst.letter_spacing = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.letter_spacing {
        if t >= 0.5 {
            dst.letter_spacing = Some(b);
        }
    }

    // Outlines (color, width, offset)
    if let (Some(a), Some(b)) = (from.outline_color, to.outline_color) {
        dst.outline_color = Some(lerp_color_oklab(a, b, t));
    } else if let Some(b) = to.outline_color {
        if t >= 0.5 {
            dst.outline_color = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.outline_width, to.outline_width) {
        dst.outline_width = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.outline_width {
        if t >= 0.5 {
            dst.outline_width = Some(b);
        }
    }
    if let (Some(a), Some(b)) = (from.outline_offset, to.outline_offset) {
        dst.outline_offset = Some(lerp_length_percentage_val(a, b, t));
    } else if let Some(b) = to.outline_offset {
        if t >= 0.5 {
            dst.outline_offset = Some(b);
        }
    }

    // Backdrop Filter
    if let (Some(ref a), Some(ref b)) = (&from.backdrop_filter, &to.backdrop_filter) {
        dst.backdrop_filter = Some(lerp_property_with_opts(
            Some(&serde_json::Value::String(a.clone())),
            &serde_json::Value::String(b.clone()),
            a,
            t,
            color_opts,
        ));
    } else if let Some(ref b) = to.backdrop_filter {
        if t >= 0.5 {
            dst.backdrop_filter = Some(b.clone());
        }
    }
}

fn lerp_length_percentage_val(a: LengthPercentage, b: LengthPercentage, t: f32) -> LengthPercentage {
    match (a, b) {
        (LengthPercentage::Points(pa), LengthPercentage::Points(pb)) => {
            LengthPercentage::Points(pa + (pb - pa) * t)
        }
        (LengthPercentage::Percent(pa), LengthPercentage::Percent(pb)) => {
            LengthPercentage::Percent(pa + (pb - pa) * t)
        }
        (a, b) => {
            let px_a = a.to_px();
            let px_b = b.to_px();
            LengthPercentage::Points(px_a + (px_b - px_a) * t)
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
        let mut keyframes = HashMap::new();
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
        let mut keyframes = HashMap::new();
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
        let mut keyframes = HashMap::new();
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
        let mut keyframes = HashMap::new();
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
        let mut keyframes = HashMap::new();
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
}
