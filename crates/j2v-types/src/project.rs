use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::node::{Node, TemplateSource};
use crate::scene::{Scene, SceneItem, SceneTransition};
use crate::values::Color;

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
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
    /// Project-level overlay nodes (logos, watermarks, speaker badges)
    /// that persist across scenes and float on top of transitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<Node>,
    /// Reusable node template registrations (`tag -> file path`).
    /// Templates are expanded at load time into primitive nodes.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub templates: HashMap<String, TemplateSource>,
    /// Project-level stylesheets. Each entry is a full CSS stylesheet source
    /// (e.g. `".card { color: red; }"`). Rules are compiled once at load time
    /// via `j2v-css` and cascaded into node styles before timeline evaluation.
    /// Never evaluated per-frame.
    #[serde(
        default,
        deserialize_with = "deserialize_styles",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub styles: Vec<String>,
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<Node>,
    /// Reusable node template registrations (`tag -> file path`).
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub templates: HashMap<String, TemplateSource>,
    #[serde(
        default,
        deserialize_with = "deserialize_styles",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub styles: Vec<String>,
}

fn default_version() -> String {
    "1.0".to_string()
}

fn deserialize_styles<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(Vec::new()),
        Some(serde_json::Value::String(s)) => Ok(vec![s]),
        Some(serde_json::Value::Array(items)) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    serde_json::Value::String(s) => out.push(s),
                    other => {
                        return Err(D::Error::custom(format!(
                            "project.styles must be strings, got {}",
                            other
                        )))
                    }
                }
            }
            Ok(out)
        }
        Some(other) => Err(D::Error::custom(format!(
            "project.styles must be a string or array of strings, got {}",
            other
        ))),
    }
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
    /// Base font size used to resolve `rem` (and the root `em` context).
    /// Accepts a number or a pixel string such as `"18px"`; defaults to 16px.
    #[serde(
        default,
        deserialize_with = "deserialize_root_font_size_opt",
        skip_serializing_if = "Option::is_none"
    )]
    pub root_font_size: Option<f32>,
    /// Root computed text color. Inherited by every text node that does not set
    /// its own `color`. Defaults to white (the video-first engine default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<TtsConfig>,
    /// Optional author or artist metadata for the rendered video container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Optional description or comment metadata for the rendered video container.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

fn deserialize_root_font_size_opt<'de, D>(deserializer: D) -> Result<Option<f32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => {
            let value = n
                .as_f64()
                .ok_or_else(|| D::Error::custom("Invalid rootFontSize number"))?
                as f32;
            if value.is_finite() && value > 0.0 {
                Ok(Some(value))
            } else {
                Err(D::Error::custom("rootFontSize must be a positive number"))
            }
        }
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            let lower = trimmed.to_ascii_lowercase();
            let number = lower.strip_suffix("px").map(str::trim).unwrap_or(&lower);
            let value = number.parse::<f32>().map_err(|_| {
                D::Error::custom(format!(
                    "Invalid rootFontSize '{}' — use a number or a pixel value such as \"16px\"",
                    s
                ))
            })?;
            if value.is_finite() && value > 0.0 {
                Ok(Some(value))
            } else {
                Err(D::Error::custom(
                    "rootFontSize must be a positive number",
                ))
            }
        }
        _ => Err(D::Error::custom(
            "expected number or pixel string for rootFontSize",
        )),
    }
}

impl Default for ProjectMeta {
    fn default() -> Self {
        Self {
            title: default_title(),
            width: default_width(),
            height: default_height(),
            fps: default_fps(),
            background: default_background(),
            root_font_size: None,
            root_color: None,
            tts: None,
            author: None,
            description: None,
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
    /// Sidechain ducking under narration: `true` (defaults) or
    /// `{"depth": 0.2, "attack": 0.4, "release": 0.9}`. While any narrator
    /// segment is active the track gain eases toward `depth` (target
    /// multiplier) with `attack` seconds fade-down and `release` seconds
    /// fade-up. Absent/false = no ducking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ducking: Option<DuckingSetting>,
}

fn default_volume() -> f32 {
    1.0
}

/// JSON surface for sidechain ducking (`project.audio[]` tracks and `audio`
/// node `attrs.ducking`). All fields optional; see `j2v_audio::DuckConfig`
/// for the resolved defaults and clamping.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DuckingSetting {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attack: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<f32>,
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
    /// Word-level narrator timing config (`meta.tts.align` or top-level
    /// `tts.align`). `None` == auto-detect defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<AlignConfig>,
}

/// Word-level timing (forced alignment) configuration.
///
/// Default mode is `auto`: J2V scans the expanded project for `@word:`
/// references and only does alignment work when at least one exists.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AlignConfig {
    /// `"auto" | "none" | "forced"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    /// `"auto" | "http"` (`"local"` reserved for a future ONNX provider).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Forced-alignment HTTP endpoint (`POST {endpoint}`).
    /// Also `J2V_ALIGN_ENDPOINT`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Bearer token / API key for the align endpoint. Also `J2V_ALIGN_API_KEY`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Reserved: path to a user-downloaded ONNX aligner model for a future
    /// local provider. Also `J2V_ALIGNER_MODEL`. Currently unused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_path: Option<String>,
    /// Model id string recorded in sidecars (e.g.
    /// `"mms-300m-1130-forced-aligner-ONNX-int8"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// HTTP timeout in seconds (default 60).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_secs: Option<u64>,
}

/// Resolved alignment mode after applying defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignMode {
    /// Scan for `@word:` refs; align when found. If aligner is not enabled or offline, fails with an error.
    #[default]
    Auto,
    /// Never call the aligner: synthesize word spans from the transcript and the
    /// narrator's estimated duration. Deterministic and offline — ideal for
    /// previews, CI, and agent iteration loops.
    Estimate,
    /// Never align (error if word refs exist).
    None,
    /// Force alignment via forced aligner service; fail loudly when the aligner is unreachable.
    Forced,
}

impl AlignMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "off" => AlignMode::None,
            "forced" | "required" => AlignMode::Forced,
            "estimate" | "estimated" | "estimator" | "heuristic" | "offline" => AlignMode::Estimate,
            _ => AlignMode::Auto,
        }
    }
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


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_font_size_accepts_number_and_px_string() {
        let meta: ProjectMeta = serde_json::from_value(serde_json::json!({ "rootFontSize": 18 }))
            .expect("number should parse");
        assert_eq!(meta.root_font_size, Some(18.0));

        let meta: ProjectMeta =
            serde_json::from_value(serde_json::json!({ "rootFontSize": "18px" }))
                .expect("pixel string should parse");
        assert_eq!(meta.root_font_size, Some(18.0));

        let meta: ProjectMeta =
            serde_json::from_value(serde_json::json!({ "rootFontSize": "18PX" }))
                .expect("pixel unit should be case-insensitive");
        assert_eq!(meta.root_font_size, Some(18.0));
    }

    #[test]
    fn root_font_size_rejects_invalid_values() {
        for value in [
            serde_json::json!("1rem"),
            serde_json::json!("50%"),
            serde_json::json!("0"),
            serde_json::json!("-2px"),
            serde_json::json!(0),
            serde_json::json!(-1),
        ] {
            let result = serde_json::from_value::<ProjectMeta>(
                serde_json::json!({ "rootFontSize": value }),
            );
            assert!(result.is_err(), "rootFontSize {value} should be rejected");
        }
    }

    #[test]
    fn root_color_parses_and_defaults_to_none() {
        let meta: ProjectMeta = serde_json::from_value(serde_json::json!({
            "rootColor": "#ff0000"
        }))
        .expect("rootColor should parse");
        let color = meta.root_color.expect("rootColor should be set");
        assert_eq!((color.r, color.g, color.b, color.a), (1.0, 0.0, 0.0, 1.0));

        let meta: ProjectMeta =
            serde_json::from_value(serde_json::json!({})).expect("empty meta should parse");
        assert_eq!(meta.root_color, None);
        assert_eq!(ProjectMeta::default().root_color, None);
    }
}
