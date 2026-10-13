use serde::{Deserialize, Serialize};
use crate::node::Node;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub transition: Option<SceneTransition>,
    #[serde(default)]
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum SceneItem {
    Reference(SceneReference),
    Inline(Scene),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneReference {
    #[serde(rename = "$ref", alias = "src")]
    pub ref_path: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub transition: Option<SceneTransition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneTransition {
    #[serde(default)]
    pub r#in: Option<TransitionPreset>,
    #[serde(default)]
    pub out: Option<TransitionPreset>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionPreset {
    #[serde(default = "default_transition_preset")]
    pub preset: String, // "fade", "crossfade", "slideLeft", "slideRight", "zoom", "wipe"
    #[serde(default = "default_transition_duration")]
    pub duration: String,
}

fn default_transition_preset() -> String {
    "fade".to_string()
}

fn default_transition_duration() -> String {
    "0.5s".to_string()
}

