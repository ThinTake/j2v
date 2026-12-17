use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<crate::theme::ThemeSource>,
    /// Automatic motion-linked micro-SFX (Phase 12): procedural `soft_pop`,
    /// `soft_click`, `pen_scratch`, and `subtle_whoosh` cues scheduled from
    /// visual events and ducked beneath narration. Absent = disabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_sfx: Option<AutoSfxConfig>,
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
    /// Optional top-level keyframe definitions (`name -> KeyframesRule`).
    /// Stylesheet `@keyframes` and the built-in library are merged into
    /// `ResolvedProject.keyframes` during timeline resolution, not here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: BTreeMap<String, crate::animation::KeyframesRule>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<crate::theme::ThemeSource>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_sfx: Option<AutoSfxConfig>,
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
    /// Optional top-level keyframe definitions (`name -> KeyframesRule`).
    /// Stylesheet `@keyframes` and the built-in library are merged into
    /// `ResolvedProject.keyframes` during timeline resolution, not here.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: BTreeMap<String, crate::animation::KeyframesRule>,
}

fn default_version() -> String {
    "1.0".to_string()
}

pub(crate) fn deserialize_styles<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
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

pub(crate) fn deserialize_root_font_size_opt<'de, D>(deserializer: D) -> Result<Option<f32>, D::Error>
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

/// Motion-linked micro-SFX style preset (`autoSfx.style`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AutoSfxStyle {
    /// Soft, warm, editorial feel (default).
    #[default]
    SubtleEditorial,
    /// Brighter, snappier transients.
    CrispTech,
    /// Quieter and sparser (reduced gain).
    Minimal,
}

impl AutoSfxStyle {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "crisp-tech" | "crisp_tech" | "crisptech" | "crisp" | "tech" => {
                AutoSfxStyle::CrispTech
            }
            "minimal" | "min" | "quiet" => AutoSfxStyle::Minimal,
            _ => AutoSfxStyle::SubtleEditorial,
        }
    }
}

/// Automatic Foley / motion-linked micro-SFX config (`autoSfx`).
///
/// ```json
/// { "autoSfx": { "enabled": true, "style": "subtle-editorial",
///                "gainDb": -18.0, "minGapMs": 180 } }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoSfxConfig {
    /// Master switch. `false` emits zero cues.
    #[serde(default = "default_auto_sfx_enabled")]
    pub enabled: bool,
    /// `"subtle-editorial"` (default) | `"crisp-tech"` | `"minimal"`.
    #[serde(default)]
    pub style: AutoSfxStyle,
    /// Output gain in decibels (default `-18.0`, stays under narration).
    #[serde(default = "default_auto_sfx_gain_db")]
    pub gain_db: f32,
    /// Debounce window in milliseconds: events of the same type closer than
    /// this are dropped so rapid staggers never machine-gun (default `180`).
    #[serde(default = "default_auto_sfx_min_gap_ms")]
    pub min_gap_ms: f64,
}

impl Default for AutoSfxConfig {
    fn default() -> Self {
        Self {
            enabled: default_auto_sfx_enabled(),
            style: AutoSfxStyle::default(),
            gain_db: default_auto_sfx_gain_db(),
            min_gap_ms: default_auto_sfx_min_gap_ms(),
        }
    }
}

impl AutoSfxConfig {
    /// Linear gain multiplier from `gain_db`.
    pub fn gain_linear(&self) -> f32 {
        10f32.powf(self.gain_db / 20.0).clamp(0.0, 1.0)
    }

    /// Debounce window in seconds.
    pub fn min_gap_secs(&self) -> f64 {
        (self.min_gap_ms.max(0.0)) / 1000.0
    }

    /// Style pitch multiplier (crisp-tech runs slightly brighter).
    pub fn style_pitch_mult(&self) -> f32 {
        match self.style {
            AutoSfxStyle::CrispTech => 1.12,
            _ => 1.0,
        }
    }

    /// Style gain multiplier (minimal runs quieter).
    pub fn style_gain_mult(&self) -> f32 {
        match self.style {
            AutoSfxStyle::Minimal => 0.7,
            _ => 1.0,
        }
    }
}

fn default_auto_sfx_enabled() -> bool {
    true
}

fn default_auto_sfx_gain_db() -> f32 {
    -18.0
}

fn default_auto_sfx_min_gap_ms() -> f64 {
    180.0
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
    /// Strict "serviceId:modelName" fallback used when a narrator node has no
    /// `model` attr (e.g. "supertonic-local:supertonic-3").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// Global/project default voice id (resolved within the active model).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_voice: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub services: HashMap<String, TtsServiceDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_dir: Option<String>,
    #[serde(default)]
    pub no_cache: bool,
    /// Word-level narrator timing config (`meta.tts.align` or top-level
    /// `tts.align`). `None` == auto-detect defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<AlignConfig>,
}

fn default_enabled() -> bool {
    true
}

/// Protocol driver used for a configured TTS service.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TtsServiceKind {
    #[default]
    OpenaiCompatible,
    Sarvam,
    Elevenlabs,
}

impl TtsServiceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TtsServiceKind::OpenaiCompatible => "openaiCompatible",
            TtsServiceKind::Sarvam => "sarvam",
            TtsServiceKind::Elevenlabs => "elevenlabs",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "openaicompatible" | "openai-compatible" | "openai" | "openai_compatible" => {
                Some(TtsServiceKind::OpenaiCompatible)
            }
            "sarvam" => Some(TtsServiceKind::Sarvam),
            "elevenlabs" | "eleven" => Some(TtsServiceKind::Elevenlabs),
            _ => None,
        }
    }

    /// Infers the driver from a service id when `kind` is omitted:
    /// ids containing "sarvam" use Sarvam, ids starting with "eleven"
    /// use ElevenLabs, everything else is OpenAI-compatible.
    pub fn infer(service_id: &str) -> Self {
        let lower = service_id.trim().to_ascii_lowercase();
        if lower.contains("sarvam") {
            TtsServiceKind::Sarvam
        } else if lower.starts_with("eleven") {
            TtsServiceKind::Elevenlabs
        } else {
            TtsServiceKind::OpenaiCompatible
        }
    }
}

impl Serialize for TtsServiceKind {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for TtsServiceKind {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(d)?;
        TtsServiceKind::parse(&raw).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "unknown TTS service kind '{}'; expected 'openaiCompatible', 'sarvam', or 'elevenlabs'",
                raw
            ))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TtsLanguageDetail {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_name: Option<String>,
}

/// A language entry in a model catalog: either a bare code ("hi-IN") or a
/// detailed object with display names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TtsLanguageRef {
    Code(String),
    Detailed(TtsLanguageDetail),
}

impl TtsLanguageRef {
    pub fn code(&self) -> &str {
        match self {
            TtsLanguageRef::Code(c) => c.as_str(),
            TtsLanguageRef::Detailed(d) => d.code.as_str(),
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            TtsLanguageRef::Code(c) => c.clone(),
            TtsLanguageRef::Detailed(d) => d
                .name
                .clone()
                .unwrap_or_else(|| d.code.clone()),
        }
    }

    pub fn native_name(&self) -> Option<&str> {
        match self {
            TtsLanguageRef::Code(_) => None,
            TtsLanguageRef::Detailed(d) => d.native_name.as_deref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct TtsAudioTagDetail {
    pub tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<String>,
}

/// A speech audio tag entry in a model catalog: either a bare name (`"laugh"`
/// or `"[laugh]"`) or a detailed object with category, description, example,
/// and aliases.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TtsAudioTagRef {
    Name(String),
    Detailed(TtsAudioTagDetail),
}

impl TtsAudioTagRef {
    /// Canonical normalized tag name (lowercase, no surrounding brackets).
    pub fn tag_name(&self) -> String {
        match self {
            TtsAudioTagRef::Name(s) => crate::speech_tags::normalize_speech_tag(s),
            TtsAudioTagRef::Detailed(d) => crate::speech_tags::normalize_speech_tag(&d.tag),
        }
    }

    /// Bracketed syntax ready to paste into `narrator` `attrs.text`.
    pub fn syntax(&self) -> String {
        format!("[{}]", self.tag_name())
    }

    pub fn category(&self) -> Option<&str> {
        match self {
            TtsAudioTagRef::Name(_) => None,
            TtsAudioTagRef::Detailed(d) => d.category.as_deref(),
        }
    }

    pub fn description(&self) -> Option<&str> {
        match self {
            TtsAudioTagRef::Name(_) => None,
            TtsAudioTagRef::Detailed(d) => d.description.as_deref(),
        }
    }

    pub fn example(&self) -> Option<&str> {
        match self {
            TtsAudioTagRef::Name(_) => None,
            TtsAudioTagRef::Detailed(d) => d.example.as_deref(),
        }
    }

    pub fn aliases(&self) -> Vec<String> {
        match self {
            TtsAudioTagRef::Name(_) => Vec::new(),
            TtsAudioTagRef::Detailed(d) => d
                .aliases
                .iter()
                .map(|a| crate::speech_tags::normalize_speech_tag(a))
                .filter(|a| !a.is_empty())
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsModelDefinition {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_voice: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<TtsLanguageRef>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voices: Vec<crate::project::TtsVoiceDef>,
    /// Optional list of inline `[tag]` speech audio tags supported by this
    /// model (e.g. `["laugh", {"tag": "whisper", "category": "delivery"}]`).
    /// Empty means the model does not support speech audio tags.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_tags: Vec<TtsAudioTagRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsServiceDefinition {
    /// Protocol driver. When omitted, inferred from the service id
    /// ("sarvam" → sarvam, "eleven*" → elevenlabs, else openaiCompatible).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<TtsServiceKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// `openaiCompatible` audio response format: `"wav"` (default), `"mp3"`,
    /// or `"pcm"`. Headerless `pcm` (signed 16-bit little-endian) is wrapped
    /// into a WAV container by the driver so the rest of the audio pipeline
    /// stays on the WAV path. Some providers (e.g. HeyGen Voice) only support
    /// `"pcm"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_format: Option<String>,
    /// Sample rate of a headerless `pcm` response (default 44100).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pcm_sample_rate: Option<u32>,
    /// Channel count of a headerless `pcm` response (default 1 = mono).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pcm_channels: Option<u16>,
    /// Send the narrator `pace` as the OpenAI-compatible `speed` field
    /// (default true). Set false for providers with no speed control, which
    /// reject any `speed` other than 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_speed: Option<bool>,
    /// Send the narrator `lang` as the OpenAI-compatible `lang` field
    /// (default true). Set false for strict providers that reject unknown
    /// request fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_language: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<TtsModelDefinition>,
}

impl Default for TtsServiceDefinition {
    fn default() -> Self {
        Self {
            kind: None,
            display_name: None,
            enabled: true,
            base_url: None,
            api_key: None,
            api_key_env: None,
            timeout_ms: None,
            default_model: None,
            response_format: None,
            pcm_sample_rate: None,
            pcm_channels: None,
            send_speed: None,
            send_language: None,
            models: Vec::new(),
        }
    }
}

/// Authored voice entry inside a model catalog. `model`/`service` are stamped
/// by the registry at load time, so they default to empty in config files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsVoiceDef {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub gender: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub use_cases: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub model: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub service: String,
}

impl TtsServiceDefinition {
    /// Effective protocol driver: explicit `kind`, else inferred from id.
    pub fn effective_kind(&self, service_id: &str) -> TtsServiceKind {
        self.kind.unwrap_or_else(|| TtsServiceKind::infer(service_id))
    }
}

impl TtsConfig {
    /// Splits a strict "service:model" value on the first colon (model names
    /// may themselves contain colons, e.g. "bulbul:v4-flash").
    pub fn split_model_value(value: &str) -> Option<(String, String)> {
        let (svc, model) = value.split_once(':')?;
        let svc = svc.trim();
        let model = model.trim();
        if svc.is_empty() || model.is_empty() {
            return None;
        }
        if svc.contains(char::is_whitespace) {
            return None;
        }
        Some((svc.to_string(), model.to_string()))
    }

    /// Merges another config into self (per-service / per-model deep merge).
    /// Only populated fields in `other` overwrite; `None`/empty values and
    /// an omitted service `kind` never clobber existing settings.
    pub fn merge_from(&mut self, other: &TtsConfig) {
        let other = other.clone();
        if let Some(v) = other.default_model {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                if self.default_model.as_deref().map(str::trim) != Some(trimmed) {
                    // Inherited top-level defaultVoice belonged to the previous defaultModel.
                    self.default_voice = None;
                }
                self.default_model = Some(v);
            }
        }
        if let Some(v) = other.default_voice {
            if !v.trim().is_empty() {
                self.default_voice = Some(v);
            }
        }
        for (id, svc) in other.services {
            match self.services.get_mut(&id) {
                None => {
                    self.services.insert(id, svc);
                }
                Some(existing) => {
                    if svc.kind.is_some() {
                        existing.kind = svc.kind;
                    }
                    if svc.enabled != existing.enabled {
                        existing.enabled = svc.enabled;
                    }
                    if let Some(v) = svc.display_name {
                        existing.display_name = Some(v);
                    }
                    if let Some(v) = svc.base_url {
                        existing.base_url = Some(v);
                    }
                    if let Some(v) = svc.api_key {
                        existing.api_key = Some(v);
                    }
                    if let Some(v) = svc.api_key_env {
                        existing.api_key_env = Some(v);
                    }
                    if let Some(v) = svc.timeout_ms {
                        existing.timeout_ms = Some(v);
                    }
                    if let Some(v) = svc.default_model {
                        existing.default_model = Some(v);
                    }
                    if let Some(v) = svc.response_format {
                        existing.response_format = Some(v);
                    }
                    if let Some(v) = svc.pcm_sample_rate {
                        existing.pcm_sample_rate = Some(v);
                    }
                    if let Some(v) = svc.pcm_channels {
                        existing.pcm_channels = Some(v);
                    }
                    if let Some(v) = svc.send_speed {
                        existing.send_speed = Some(v);
                    }
                    if let Some(v) = svc.send_language {
                        existing.send_language = Some(v);
                    }
                    for m in svc.models {
                        match existing.models.iter_mut().find(|e| e.name == m.name) {
                            None => existing.models.push(m),
                            Some(e) => {
                                if let Some(v) = m.display_name {
                                    e.display_name = Some(v);
                                }
                                if let Some(v) = m.default_voice {
                                    e.default_voice = Some(v);
                                }
                                if !m.languages.is_empty() {
                                    e.languages = m.languages;
                                }
                                if !m.voices.is_empty() {
                                    e.voices = m.voices;
                                }
                                if !m.audio_tags.is_empty() {
                                    e.audio_tags = m.audio_tags;
                                }
                            }
                        }
                    }
                }
            }
        }
        if let Some(v) = other.cache_dir {
            self.cache_dir = Some(v);
        }
        if other.no_cache {
            self.no_cache = true;
        }
        if let Some(a) = other.align {
            self.align = Some(a);
        }
    }
}

/// Embedded built-in catalog used when no `tts.services` are configured.
pub static DEFAULT_TTS_JSON: &str = include_str!("../data/default-tts.json");

/// Parses the embedded default catalog into a `TtsConfig`.
pub fn default_tts_config() -> TtsConfig {
    serde_json::from_str(DEFAULT_TTS_JSON).expect("built-in default-tts.json must parse")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tts_language_ref_accepts_string_and_object_forms() {
        let langs: Vec<TtsLanguageRef> = serde_json::from_value(serde_json::json!([
            "hi-IN",
            { "code": "en-IN", "name": "English (India)", "nativeName": "English" }
        ]))
        .expect("untagged language forms parse");
        assert_eq!(langs[0].code(), "hi-IN");
        assert_eq!(langs[0].display_name(), "hi-IN");
        assert_eq!(langs[1].code(), "en-IN");
        assert_eq!(langs[1].display_name(), "English (India)");
        assert_eq!(langs[1].native_name(), Some("English"));
    }

    #[test]
    fn tts_service_kind_infers_from_service_id_when_omitted() {
        let def: TtsServiceDefinition = serde_json::from_value(serde_json::json!({}))
            .expect("empty service parses with kind omitted");
        assert!(def.kind.is_none());
        assert!(def.enabled, "enabled defaults to true");
        assert_eq!(def.effective_kind("sarvam"), TtsServiceKind::Sarvam);
        assert_eq!(def.effective_kind("eleven-prod"), TtsServiceKind::Elevenlabs);
        assert_eq!(
            def.effective_kind("supertonic-local"),
            TtsServiceKind::OpenaiCompatible
        );
        assert_eq!(def.effective_kind("openai"), TtsServiceKind::OpenaiCompatible);
    }

    #[test]
    fn tts_config_requires_no_services_for_defaults() {
        let cfg = default_tts_config();
        assert!(cfg.default_model.is_some());
        let sarvam = cfg.services.get("sarvam").expect("sarvam present");
        assert_eq!(sarvam.kind, Some(TtsServiceKind::Sarvam));
    }

    #[test]
    fn auto_sfx_config_defaults_and_camel_case() {
        let cfg: AutoSfxConfig = serde_json::from_value(serde_json::json!({}))
            .expect("empty autoSfx parses with defaults");
        assert!(cfg.enabled);
        assert_eq!(cfg.style, AutoSfxStyle::SubtleEditorial);
        assert!((cfg.gain_db - (-18.0)).abs() < 1e-6);
        assert!((cfg.min_gap_ms - 180.0).abs() < 1e-9);

        let cfg: AutoSfxConfig = serde_json::from_value(serde_json::json!({
            "enabled": true, "style": "crisp-tech",
            "gainDb": -12.0, "minGapMs": 90
        }))
        .expect("camelCase autoSfx parses");
        assert_eq!(cfg.style, AutoSfxStyle::CrispTech);
        assert!((cfg.gain_db - (-12.0)).abs() < 1e-6);
        assert!((cfg.min_gap_ms - 90.0).abs() < 1e-9);

        let project: Project = serde_json::from_value(serde_json::json!({
            "version": "1.0",
            "meta": {},
            "autoSfx": { "enabled": true, "style": "minimal" },
            "scenes": [{ "id": "s", "duration": "1s", "nodes": [] }]
        }))
        .expect("project autoSfx parses");
        let cfg = project.auto_sfx.expect("autoSfx present");
        assert_eq!(cfg.style, AutoSfxStyle::Minimal);
        assert!((cfg.gain_linear() - 10f32.powf(-18.0 / 20.0)).abs() < 1e-6);

        let bare: Project = serde_json::from_value(serde_json::json!({
            "version": "1.0", "meta": {},
            "scenes": [{ "id": "s", "duration": "1s", "nodes": [] }]
        }))
        .expect("project without autoSfx parses");
        assert!(bare.auto_sfx.is_none());
    }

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

    #[test]
    fn tts_audio_tag_ref_accepts_string_and_object_forms() {
        let model: TtsModelDefinition = serde_json::from_value(serde_json::json!({
            "name": "eleven_v3",
            "audioTags": [
                "[Laugh]",
                {
                    "tag": "Clears Throat",
                    "category": "sound",
                    "description": "Speaker clears their throat before continuing.",
                    "example": "[clears throat] Let us begin.",
                    "aliases": ["ahem", "[throat clear]"]
                }
            ]
        }))
        .expect("model with audioTags should parse");
        assert_eq!(model.audio_tags.len(), 2);
        assert_eq!(model.audio_tags[0].tag_name(), "laugh");
        assert_eq!(model.audio_tags[0].syntax(), "[laugh]");
        assert_eq!(model.audio_tags[1].tag_name(), "clears throat");
        assert_eq!(model.audio_tags[1].syntax(), "[clears throat]");
        assert_eq!(model.audio_tags[1].category(), Some("sound"));
        assert_eq!(
            model.audio_tags[1].aliases(),
            vec!["ahem".to_string(), "throat clear".to_string()]
        );
    }

    #[test]
    fn tts_config_merge_overrides_audio_tags_when_non_empty() {
        let mut base: TtsConfig = serde_json::from_value(serde_json::json!({
            "services": {
                "eleven": {
                    "models": [{ "name": "eleven_v3", "audioTags": ["laugh"] }]
                }
            }
        }))
        .unwrap();
        let overlay_empty: TtsConfig = serde_json::from_value(serde_json::json!({
            "services": {
                "eleven": {
                    "models": [{ "name": "eleven_v3" }]
                }
            }
        }))
        .unwrap();
        base.merge_from(&overlay_empty);
        assert_eq!(base.services["eleven"].models[0].audio_tags.len(), 1);

        let overlay_new: TtsConfig = serde_json::from_value(serde_json::json!({
            "services": {
                "eleven": {
                    "models": [{ "name": "eleven_v3", "audioTags": ["sigh", "whisper"] }]
                }
            }
        }))
        .unwrap();
        base.merge_from(&overlay_new);
        assert_eq!(base.services["eleven"].models[0].audio_tags.len(), 2);
        assert_eq!(base.services["eleven"].models[0].audio_tags[0].tag_name(), "sigh");
    }
}
