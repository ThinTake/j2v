use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::scene::{Scene, SceneItem};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub meta: ProjectMeta,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub fonts: Vec<FontDefinition>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawProject {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub meta: ProjectMeta,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub fonts: Vec<FontDefinition>,
    #[serde(default)]
    pub scenes: Vec<SceneItem>,
}

fn default_version() -> String {
    "1.0".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMeta {
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default = "default_width")]
    pub width: u32,
    #[serde(default = "default_height")]
    pub height: u32,
    #[serde(default = "default_fps")]
    pub fps: u32,
    #[serde(default = "default_background")]
    pub background: String,
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self {
            title: default_title(),
            width: default_width(),
            height: default_height(),
            fps: default_fps(),
            background: default_background(),
        }
    }
}

fn default_title() -> String {
    "j2v_video".to_string()
}
fn default_width() -> u32 {
    1920
}
fn default_height() -> u32 {
    1080
}
fn default_fps() -> u32 {
    30
}
fn default_background() -> String {
    "#000000".to_string()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FontDefinition {
    Family(String),
    Custom {
        family: String,
        #[serde(default)]
        src: Option<String>,
        #[serde(default)]
        weights: Option<Vec<u16>>,
        #[serde(default)]
        weight: Option<u16>,
        #[serde(default)]
        styles: Option<Vec<String>>,
        #[serde(default)]
        style: Option<String>,
    },
}

