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
    #[serde(default)]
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
    pub stops: Vec<KeyframeStop>,
}

impl KeyframesRule {
    pub fn new(name: impl Into<String>, mut stops: Vec<KeyframeStop>) -> Self {
        stops.sort_by(|a, b| a.offset.partial_cmp(&b.offset).unwrap_or(std::cmp::Ordering::Equal));
        Self {
            name: name.into(),
            stops,
        }
    }
}
