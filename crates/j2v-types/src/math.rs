use std::collections::HashMap;

use serde_json::Value;

/// Static formula source used by `<math>` nodes.
///
/// `content` keeps the historical priority over attribute aliases. When
/// `mathStates` is present it is authoritative and this function is not used.
pub fn static_formula<'a>(
    content: Option<&'a str>,
    attrs: &'a HashMap<String, Value>,
) -> Option<&'a str> {
    content
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| {
            attrs
                .get("math")
                .or_else(|| attrs.get("formula"))
                .or_else(|| attrs.get("code"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        })
}

/// Discrete LaTeX formulas supplied through `attrs.mathStates`.
///
/// Invalid entries are ignored here so rendering remains robust; validation
/// reports them with precise JSON pointers.
pub fn state_formulas<'a>(attrs: &'a HashMap<String, Value>) -> Vec<&'a str> {
    attrs
        .get("mathStates")
        .and_then(Value::as_array)
        .map(|states| {
            states
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Fractional zero-based equation selector.
pub fn state_value(attrs: &HashMap<String, Value>) -> f64 {
    attrs
        .get("mathState")
        .and_then(|value| match value {
            Value::Number(number) => number.as_f64(),
            Value::String(text) => text.trim().parse::<f64>().ok(),
            _ => None,
        })
        .filter(|value| value.is_finite())
        .unwrap_or(0.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MathStateSample {
    pub from: usize,
    pub to: usize,
    pub progress: f32,
}

/// Clamp and split a fractional equation selector into adjacent discrete states.
pub fn sample_math_state(mut value: f64, count: usize) -> Option<MathStateSample> {
    if count == 0 {
        return None;
    }
    if !value.is_finite() {
        value = 0.0;
    }
    let max = (count - 1) as f64;
    let value = value.clamp(0.0, max);
    let from = value.floor() as usize;
    let to = value.ceil() as usize;
    Some(MathStateSample {
        from,
        to,
        progress: (value - from as f64) as f32,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MathTransitionKind {
    /// Match and interpolate glyphs, lines, rectangles, and compatible paths.
    #[default]
    Morph,
    Crossfade,
    Slide,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MathDirection {
    #[default]
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MathTransition {
    pub kind: MathTransitionKind,
    pub direction: MathDirection,
    pub distance: f32,
}

impl Default for MathTransition {
    fn default() -> Self {
        Self {
            kind: MathTransitionKind::Morph,
            direction: MathDirection::Left,
            distance: 24.0,
        }
    }
}

/// Parse the optional `mathTransition` shorthand/object. Invalid values fall
/// back to the default morph policy; validation reports authoring mistakes.
pub fn parse_math_transition(value: Option<&Value>) -> MathTransition {
    let mut transition = MathTransition::default();
    let Some(value) = value else {
        return transition;
    };

    if let Some(kind) = value.as_str() {
        transition.kind = parse_transition_kind(kind).unwrap_or(transition.kind);
        return transition;
    }

    let Some(object) = value.as_object() else {
        return transition;
    };
    if let Some(kind) = object
        .get("type")
        .or_else(|| object.get("preset"))
        .and_then(Value::as_str)
    {
        if let Some(parsed) = parse_transition_kind(kind) {
            transition.kind = parsed;
        }
    }
    if let Some(direction) = object.get("direction").and_then(Value::as_str) {
        transition.direction = match direction.to_ascii_lowercase().as_str() {
            "right" => MathDirection::Right,
            "up" => MathDirection::Up,
            "down" => MathDirection::Down,
            _ => MathDirection::Left,
        };
    }
    if let Some(distance) = object.get("distance").and_then(|value| match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        _ => None,
    }) {
        if distance.is_finite() {
            transition.distance = (distance as f32).clamp(0.0, 1000.0);
        }
    }
    transition
}

fn parse_transition_kind(value: &str) -> Option<MathTransitionKind> {
    match value.to_ascii_lowercase().as_str() {
        "morph" | "glyph" | "path" => Some(MathTransitionKind::Morph),
        "crossfade" | "fade" => Some(MathTransitionKind::Crossfade),
        "slide" | "fade-slide" | "fadeslide" => Some(MathTransitionKind::Slide),
        "none" | "snap" | "step" => Some(MathTransitionKind::None),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn samples_fractional_states_and_clamps() {
        assert_eq!(
            sample_math_state(1.25, 3),
            Some(MathStateSample {
                from: 1,
                to: 2,
                progress: 0.25
            })
        );
        assert_eq!(
            sample_math_state(-4.0, 2),
            Some(MathStateSample {
                from: 0,
                to: 0,
                progress: 0.0
            })
        );
        assert_eq!(
            sample_math_state(99.0, 2),
            Some(MathStateSample {
                from: 1,
                to: 1,
                progress: 0.0
            })
        );
        assert!(sample_math_state(0.0, 0).is_none());
    }

    #[test]
    fn parses_transition_shorthand_and_object() {
        assert_eq!(
            parse_math_transition(Some(&json!("crossfade"))).kind,
            MathTransitionKind::Crossfade
        );
        let parsed = parse_math_transition(Some(&json!({
            "type": "slide",
            "direction": "up",
            "distance": 48
        })));
        assert_eq!(parsed.kind, MathTransitionKind::Slide);
        assert_eq!(parsed.direction, MathDirection::Up);
        assert_eq!(parsed.distance, 48.0);
    }
}
