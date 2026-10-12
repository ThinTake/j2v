use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::animation::{AnimationIn, AnimationOut, PropertyAnimation};
use crate::style::Style;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub tag: String,
    #[serde(default)]
    pub id: Option<String>,

    // Timing
    #[serde(default)]
    pub start: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    #[serde(default)]
    pub end: Option<String>,
    #[serde(default)]
    pub trigger_by: Option<TriggerBy>,

    // Content and attributes
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub attrs: HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub style: Option<Style>,

    // Animations
    #[serde(default)]
    pub animation_in: Option<AnimationIn>,
    #[serde(default)]
    pub animation_out: Option<AnimationOut>,
    #[serde(default)]
    pub animations: Vec<PropertyAnimation>,

    // Child nodes
    #[serde(default)]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TriggerBy {
    Single(String),
    Multiple(Vec<String>),
}

impl TriggerBy {
    pub fn to_vec(&self) -> Vec<String> {
        match self {
            TriggerBy::Single(s) => vec![s.clone()],
            TriggerBy::Multiple(vec) => vec.clone(),
        }
    }
}
