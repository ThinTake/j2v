use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::animation::{AnimationIn, AnimationOut, PropertyAnimation};
use crate::style::Style;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,

    // Timing
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger_by: Option<TriggerBy>,

    // Content and attributes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attrs: HashMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "is_none_or_empty_style")]
    pub style: Option<Style>,

    // Animations
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_in: Option<AnimationIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation_out: Option<AnimationOut>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub animations: Vec<PropertyAnimation>,

    // Child nodes
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

fn is_none_or_empty_style(style: &Option<Style>) -> bool {
    match style {
        None => true,
        Some(s) => s.is_empty(),
    }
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
