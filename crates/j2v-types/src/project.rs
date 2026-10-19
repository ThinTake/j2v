use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::scene::{Scene, SceneItem, SceneTransition};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub meta: ProjectMeta,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<FontDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioTracks>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro: Option<SceneTransition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<TtsConfig>,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

impl Project {
    pub fn get_tts_config(&self) -> Option<&TtsConfig> {
        self.tts.as_ref().or(self.meta.tts.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawProject {
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub meta: ProjectMeta,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub variables: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<FontDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioTracks>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro: Option<SceneTransition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<TtsConfig>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<TtsConfig>,
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self {
            title: default_title(),
            width: default_width(),
            height: default_height(),
            fps: default_fps(),
            background: default_background(),
            tts: None,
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
#[serde(rename_all = "camelCase")]
pub struct ProjectAudioTrack {
    #[serde(default)]
    pub id: Option<String>,
    pub src: String,
    /// Global start time: number (seconds) or TimeValue string. Relative
    /// references are meaningless at project scope; only the offset applies.
    #[serde(default)]
    pub start: Option<serde_json::Value>,
    /// Playback window length: number (seconds) or TimeValue string.
    #[serde(default)]
    pub duration: Option<serde_json::Value>,
    #[serde(default = "default_volume")]
    pub volume: f32,
    #[serde(default, rename = "loop")]
    pub loop_: bool,
    #[serde(default)]
    pub offset: f64,
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub muted: bool,
}

fn default_volume() -> f32 {
    1.0
}

impl ProjectAudioTrack {
    pub fn effective_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.volume.clamp(0.0, 1.0)
        }
    }

    pub fn effective_pan(&self) -> f32 {
        self.pan.clamp(-1.0, 1.0)
    }
}

/// `audio` accepts either a single track object or an array of tracks,
/// mirroring `ProjectAudioTrackSchema` in packages/core/src/schema/project.ts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum AudioTracks {
    Single(ProjectAudioTrack),
    Multiple(Vec<ProjectAudioTrack>),
}

impl AudioTracks {
    pub fn iter(&self) -> Vec<&ProjectAudioTrack> {
        match self {
            AudioTracks::Single(t) => vec![t],
            AudioTracks::Multiple(v) => v.iter().collect(),
        }
    }

    pub fn len(&self) -> usize {
        match self {
            AudioTracks::Single(_) => 1,
            AudioTracks::Multiple(v) => v.len(),
        }
    }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TtsConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_service: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub languages: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sarvam: Option<SarvamConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supertonic: Option<SupertonicConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_dir: Option<String>,
    #[serde(default)]
    pub no_cache: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SarvamConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pace: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_audio_codec: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SupertonicConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<u64>,
}

