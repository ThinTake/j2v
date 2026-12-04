use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeUnit {
    Seconds,
    Minutes,
    Frames,
    Milliseconds,
}

impl TimeUnit {
    pub fn to_seconds(self, value: f64, fps: u32) -> f64 {
        match self {
            TimeUnit::Seconds => value,
            TimeUnit::Minutes => value * 60.0,
            TimeUnit::Frames => value / (fps as f64),
            TimeUnit::Milliseconds => value / 1000.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeAnchor {
    Start,
    End,
    Percent(f64), // 0.0 to 1.0 (e.g. 0.5 for 50%)
    /// End of the node's entrance animation:
    /// `card@in:end` == `card@start + animationIn.delay + animationIn.duration`.
    /// Falls back to `Start` (with a validation warning) when the node has no
    /// `animationIn`.
    AnimationInEnd,
    /// Start of the node's exit animation:
    /// `card@out:start` == `card@end - animationOut.duration`.
    /// Falls back to `End` (with a validation warning) when the node has no
    /// `animationOut`.
    AnimationOutStart,
    /// Word-level anchor inside a `<narrator>` node:
    /// `vo@word:hello#2~end +0.2s`.
    Word {
        selector: WordSelector,
        sub: WordSubAnchor,
    },
    /// Word-level anchor occurring after another node:
    /// `vo@after:staging@word:frames`.
    WordAfter {
        after_node: String,
        selector: WordSelector,
        sub: WordSubAnchor,
    },
}

/// Selects one word (or phrase span) from a narrator's [`WordTiming`] table.
/// Matching is case-insensitive on the alphanumeric core of each token
/// (`"Hello,"` matches `hello`); the original token text is preserved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WordSelector {
    /// First occurrence of `word` (e.g. `word:hello`).
    First(String),
    /// Nth occurrence, 1-based (e.g. `word:hello#2`).
    Nth(String, usize),
    /// Final occurrence (e.g. `word:hello#last`).
    Last(String),
    /// Nth whitespace token, 1-based (e.g. `word:12`).
    Index(usize),
    /// Contiguous token run (e.g. `word:"new engine"`).
    Phrase(Vec<String>),
    /// Nth occurrence of a phrase (e.g. `word:"new engine"#2`).
    PhraseNth(Vec<String>, usize),
    /// Final occurrence of a phrase (e.g. `word:"new engine"#last`).
    PhraseLast(Vec<String>),
}

/// Sub-position inside the selected word/phrase span. Default is `Start`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum WordSubAnchor {
    Start,
    End,
    /// Interpolated fraction of the span, 0.0..1.0 (e.g. `~50%`).
    Frac(f64),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TimeValue {
    Absolute {
        value: f64,
        unit: TimeUnit,
    },
    Relative {
        reference_id: String,
        anchor: TimeAnchor,
        offset: f64,
        offset_unit: TimeUnit,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DurationValue {
    Value(TimeValue),
    Until {
        target_id: String,
        target_anchor: TimeAnchor,
        offset: f64,
        offset_unit: TimeUnit,
        min_duration: Option<TimeValue>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedNode {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub tag: String,
    pub resolved_start: f64, // In seconds relative to scene start
    pub resolved_end: f64,   // In seconds relative to scene start
    pub node: j2v_types::Node,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ResolvedNode>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub resolved_attr_times: HashMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedTransition {
    pub preset: j2v_types::TransitionKind,
    /// Overlap window in seconds after clamping.
    pub duration: f64,
    pub easing: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feather: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intensity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub seed: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glsl: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "glTransition")]
    pub gl_transition: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uniforms: Option<HashMap<String, serde_json::Value>>,
}

impl ResolvedTransition {
    pub fn from_spec(
        spec: &j2v_types::SceneTransition,
        duration: f64,
        fallback_seed: u64,
    ) -> Self {
        Self {
            preset: spec.preset,
            duration,
            easing: spec
                .easing
                .clone()
                .unwrap_or_else(|| spec.preset.default_easing().to_string()),
            count: spec.count,
            angle: spec.angle,
            feather: spec.feather,
            direction: spec.direction.clone(),
            intensity: spec.intensity,
            color: spec.color.clone(),
            seed: spec.seed.unwrap_or(fallback_seed),
            src: spec.src.clone(),
            glsl: spec.glsl.clone(),
            gl_transition: spec.gl_transition.clone(),
            uniforms: spec.uniforms.clone(),
        }
    }

    pub fn as_spec(&self) -> j2v_types::SceneTransition {
        j2v_types::SceneTransition {
            preset: self.preset,
            duration: format!("{}s", self.duration),
            easing: Some(self.easing.clone()),
            count: self.count,
            angle: self.angle,
            feather: self.feather,
            direction: self.direction.clone(),
            intensity: self.intensity,
            color: self.color.clone(),
            seed: Some(self.seed),
            src: self.src.clone(),
            glsl: self.glsl.clone(),
            gl_transition: self.gl_transition.clone(),
            uniforms: self.uniforms.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedScene {
    pub id: String,
    pub start_time: f64, // Global seconds from video start
    pub duration: f64,   // Scene duration in seconds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Entrance transition: governs the cut from the previous scene into
    /// this one. `None` on scene 0 means a hard cut from the start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<ResolvedTransition>,
    pub nodes: Vec<ResolvedNode>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResolvedProject {
    pub total_duration: f64, // Total video duration in seconds
    pub fps: u32,
    pub width: u32,
    pub height: u32,
    /// Project background (edge base for entrances/outros).
    pub background: String,
    /// End-of-video fade, shared with the last scene's tail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro: Option<ResolvedTransition>,
    pub scenes: Vec<ResolvedScene>,
    /// Project-level overlay nodes active across scenes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overlays: Vec<ResolvedNode>,
    /// Pre-flight warnings detected during timeline resolution (e.g. overlapping narrators, nodes after scene end).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<TimelineWarning>,
    /// CSS Keyframes rules compiled from stylesheets or project definition.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub keyframes: BTreeMap<String, j2v_types::animation::KeyframesRule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineWarning {
    pub code: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}
