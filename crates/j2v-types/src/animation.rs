use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationIn {
    pub preset: String, // "fadeIn", "fadeInUp", "slideInLeft", "zoomIn", "scaleIn", etc.
    #[serde(default = "default_animation_duration")]
    pub duration: String, // e.g. "0.6s", "30f"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typing: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caret: Option<bool>,
}

fn default_animation_duration() -> String {
    "0.6s".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationOut {
    pub preset: String, // "fadeOut", "fadeOutDown", "slideOutRight", "zoomOut", etc.
    #[serde(default = "default_animation_duration")]
    pub duration: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PropertyAnimation {
    /// Optional reference expression; when set it wins over `trigger`, matching
    /// the TS resolver. Can be a single string or an array of strings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_by: Option<crate::node::TriggerBy>,
    /// Node-local trigger (e.g. `"1.5s"`) or a reference expression (the TS
    /// engine accepts both here). Empty means "auto-sequence after the
    /// previous animation".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub trigger: String, // e.g. "1.5s", "step1@end + 0.2s"
    #[serde(default = "default_animation_duration")]
    pub duration: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<String>,
    /// Perceptual color interpolation space for color properties in this
    /// animation (`"oklab"` default, `"oklch"`, `"hsl"`). Only affects color
    /// values; numeric strings use the generic token lerp.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_space: Option<String>,
    /// Hue interpolation mode for cylindrical spaces (`"shorter"` default,
    /// `"longer"`, `"increasing"`, `"decreasing"`). Maps to
    /// `linebender/color` `HueDirection`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<String>,
    pub properties: HashMap<String, KeyframeProperty>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyframeProperty {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<serde_json::Value>,
    pub to: serde_json::Value,
}

/// One keyframe stop inside a CSS `@keyframes` animation rule (e.g. 0%, 50%, 100%, from, to).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyframeStop {
    /// Offset between 0.0 and 1.0 (e.g. `0%` -> 0.0, `50%` -> 0.5, `100%` -> 1.0).
    pub offset: f32,
    /// Styles declared at this keyframe stop.
    #[serde(default, deserialize_with = "deserialize_keyframe_style")]
    pub style: crate::style::Style,
    /// Optional segment easing (`animation-timing-function`) applied between this stop and the next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<String>,
}

/// A parsed CSS `@keyframes` animation definition.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyframesRule {
    pub name: String,
    /// Stops are normalized (sorted by offset, offsets clamped to 0.0..=1.0)
    /// when deserialized and when built with [`KeyframesRule::new`].
    #[serde(default, deserialize_with = "deserialize_normalized_stops")]
    pub stops: Vec<KeyframeStop>,
}

impl KeyframesRule {
    pub fn new(name: impl Into<String>, mut stops: Vec<KeyframeStop>) -> Self {
        normalize_stops(&mut stops);
        Self {
            name: name.into(),
            stops,
        }
    }
}

fn deserialize_keyframe_style<'de, D>(deserializer: D) -> Result<crate::style::Style, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(crate::style_string::deserialize_style_opt(deserializer)?.unwrap_or_default())
}

fn normalize_stops(stops: &mut Vec<KeyframeStop>) {
    for stop in stops.iter_mut() {
        if stop.offset.is_nan() {
            stop.offset = 0.0;
        } else {
            stop.offset = stop.offset.clamp(0.0, 1.0);
        }
    }
    stops.sort_by(|a, b| {
        a.offset
            .partial_cmp(&b.offset)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // CSS permits several keyframe blocks at the same offset (e.g.
    // `50% { color: red } 50% { opacity: 0.5 }`). Merge them into one stop
    // with later declarations winning, instead of leaving a zero-length
    // segment for the sampler to guess at.
    let mut merged: Vec<KeyframeStop> = Vec::with_capacity(stops.len());
    for stop in stops.drain(..) {
        if let Some(previous) = merged.last_mut() {
            if (previous.offset - stop.offset).abs() <= 1e-6 {
                let mut value =
                    serde_json::to_value(&previous.style).unwrap_or_default();
                if let (Some(map), Ok(serde_json::Value::Object(overlay))) =
                    (value.as_object_mut(), serde_json::to_value(&stop.style))
                {
                    for (key, property) in overlay {
                        map.insert(key, property);
                    }
                }
                if let Ok(style) = serde_json::from_value::<crate::style::Style>(value) {
                    previous.style = style;
                }
                if stop.easing.is_some() {
                    previous.easing = stop.easing;
                }
                continue;
            }
        }
        merged.push(stop);
    }
    *stops = merged;
}

fn deserialize_normalized_stops<'de, D>(deserializer: D) -> Result<Vec<KeyframeStop>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let mut stops = Vec::<KeyframeStop>::deserialize(deserializer)?;
    normalize_stops(&mut stops);
    Ok(stops)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_from_json_are_sorted_and_clamped() {
        let rule: KeyframesRule = serde_json::from_value(serde_json::json!({
            "name": "out-of-order",
            "stops": [
                { "offset": 1.5, "style": { "opacity": 1.0 } },
                { "offset": 0.5, "style": { "opacity": 0.5 } },
                { "offset": -0.2, "style": { "opacity": 0.0 } }
            ]
        }))
        .expect("keyframes should deserialize");

        let offsets: Vec<f32> = rule.stops.iter().map(|s| s.offset).collect();
        assert_eq!(offsets, vec![0.0, 0.5, 1.0]);
    }

    #[test]
    fn keyframes_with_duplicate_offsets_are_merged() {
        let rule = KeyframesRule::new(
            "duplicates",
            vec![
                KeyframeStop {
                    offset: 0.5,
                    style: crate::style::Style {
                        opacity: Some(0.25),
                        ..Default::default()
                    },
                    easing: None,
                },
                KeyframeStop {
                    offset: 0.5,
                    style: crate::style::Style {
                        opacity: Some(0.75),
                        ..Default::default()
                    },
                    easing: Some("linear".to_string()),
                },
            ],
        );
        assert_eq!(rule.stops.len(), 1);
        assert_eq!(rule.stops[0].style.opacity, Some(0.75));
        assert_eq!(rule.stops[0].easing.as_deref(), Some("linear"));
    }

    #[test]
    fn keyframes_new_normalizes_stops() {
        let rule = KeyframesRule::new(
            "normalized",
            vec![
                KeyframeStop {
                    offset: 0.9,
                    ..Default::default()
                },
                KeyframeStop {
                    offset: 0.1,
                    ..Default::default()
                },
            ],
        );
        let offsets: Vec<f32> = rule.stops.iter().map(|s| s.offset).collect();
        assert_eq!(offsets, vec![0.1, 0.9]);
    }
}
