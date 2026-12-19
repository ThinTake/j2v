use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::animation::{AnimationIn, AnimationOut, PropertyAnimation};
use crate::style::Style;

/// Where a reusable node template definition comes from.
///
/// ```json
/// "templates": {
///   "ui-card": "components/ui-card.json",
///   "leaderboard": { "src": "components/leaderboard.json", "script": "components/leaderboard.rhai" }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TemplateSource {
    /// Shorthand path to a template JSON file (relative to the project file).
    /// A sibling `<stem>.rhai` file is auto-loaded when present.
    Path(String),
    /// Explicit template file + optional companion Rhai script.
    Detailed {
        #[serde(rename = "src")]
        src: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script: Option<String>,
    },
}

/// Per-frame pre-computed override for a node carrying `onFrame` or
/// `={{ ... }}` reactive expressions.
///
/// Produced once after timeline resolution (only for the frames the node is
/// active in) and consumed in O(1) by the parallel Skia render loop —
/// workers never touch the Rhai VM.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub style_patches: HashMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attr_patches: HashMap<String, serde_json::Value>,
}

/// Pre-baked frame overrides for one dynamic node instance.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BakedNodeFrames {
    /// Scene-frame index of `frames[0]` (i.e. `(resolved_start * fps).floor()`).
    pub start_frame: u64,
    /// One override per active frame (`frames.len() == active frame count`).
    #[serde(default)]
    pub frames: Vec<FrameOverride>,
    /// True when any baked patch touches a layout-affecting property
    /// (`width`, `height`, `top`, `left`, `padding`, `fontSize`, ...).
    /// Paint-only nodes keep the Taffy `SceneLayoutCache` fully cached.
    #[serde(default)]
    pub affects_layout: bool,
}

impl BakedNodeFrames {
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Override for `local_time` seconds into the node, clamped to the
    /// baked range. Returns `None` when nothing was baked.
    pub fn for_local_time(&self, local_time: f64, fps: u32) -> Option<&FrameOverride> {
        if self.frames.is_empty() || fps == 0 {
            return None;
        }
        let idx = (local_time * fps as f64).round() as usize;
        let idx = idx.min(self.frames.len().saturating_sub(1));
        self.frames.get(idx)
    }

    /// Override for normalized node `progress` (`0.0..1.0`), clamped.
    /// Fps-independent: the render loop derives progress from the active
    /// node state, so baked lookups stay in sync without threading fps
    /// through every paint call (frame-quantized at bake time, so lookups
    /// agree up to sub-frame rounding — deterministic either way).
    pub fn for_progress(&self, progress: f64) -> Option<&FrameOverride> {
        if self.frames.is_empty() {
            return None;
        }
        let len = self.frames.len();
        // Map `progress = frame_idx / len` onto `0..len` (with a small
        // tolerance for `f32` progress rounding so exact frame boundaries
        // don't floor one frame early).
        let idx = ((progress.clamp(0.0, 1.0) * len as f64) + 1e-3).floor() as usize;
        self.frames.get(idx.min(len.saturating_sub(1)))
    }
}

/// One word's timing inside a `narrator` node's local timeline (seconds
/// from the narrator's own start, after `offset`/`playbackRate` are applied).
///
/// `text` is always the **original whitespace token** from the narrator text
/// (including numbers/symbols the aligner drops). Dropped tokens get an
/// interpolated span and `estimated: true` so `word:3` / `word:"2024"`
/// selectors stay stable regardless of the timing source.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordTiming {
    pub text: String,
    pub start: f64,
    pub end: f64,
    /// Aligner confidence (0.0 for estimated spans).
    #[serde(default)]
    pub score: f32,
    /// True when interpolated by the proportional estimator (or between
    /// aligned neighbors), not measured by a forced aligner.
    #[serde(default)]
    pub estimated: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    #[serde(alias = "type")]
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
    /// Design-system role (e.g. `"headline"`, `"body"`) from `theme.roles`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    /// Design-system surface (e.g. `"dark"`, `"light"`) from `theme.surfaces`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<String>,
    /// Shared-element identifier for Magic Move transitions (`morphId`).
    /// Nodes with the same non-empty `morphId` in adjacent scenes are
    /// interpolated as one element during the cut. Must be unique within a
    /// single scene (duplicates emit a validation warning).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub morph_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unprocessed: Option<bool>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub attrs: HashMap<String, serde_json::Value>,
    #[serde(
        default,
        deserialize_with = "crate::style_string::deserialize_style_opt",
        skip_serializing_if = "is_none_or_empty_style"
    )]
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

    /// Targets a named `slot` inside a template (`"header"`, `"body"`).
    /// Equivalent to `"attrs": { "slot": "header" }`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,

    /// Whether video boundary overflow warnings should be silenced for this node
    /// and its descendants (e.g. intentional edge bleeds, background glows, ambient decorative shapes).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "allow_overflow")]
    pub allow_overflow: Option<bool>,

    /// Node-level Rhai frame hook (multi-property / stateful updates).
    /// Compiled at load time, pre-baked per active frame after timeline
    /// resolution. Never evaluated inside Skia draw calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_frame: Option<String>,

    /// Hoisted frame-time reactive expressions (`content`, `style.<prop>`,
    /// `attrs.<prop>` -> Rhai source). Populated by template expansion from
    /// inline `={{ ... }}` strings so typed style fields keep parsing;
    /// consumed by frame pre-baking.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub frame_exprs: HashMap<String, String>,

    /// Template helper script (functions) attached by template expansion,
    /// available during frame pre-baking.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,

    /// Pre-baked per-frame overrides (populated by `j2v-template`).
    /// Never serialized: derivable by re-baking, and huge for long nodes
    /// (keeps `j2v inspect --json` readable).
    #[serde(default, skip_serializing)]
    pub baked_frames: Option<BakedNodeFrames>,

    /// Word-level timings for `narrator` nodes (populated pre-resolve by
    /// the alignment pipeline: sidecar cache → aligner → estimator).
    /// Cloned onto referencing `captions` nodes at bake time. Skipped when
    /// empty so non-narrator JSON stays clean.
    #[serde(default, skip_serializing_if = "Vec::is_empty", rename = "_words")]
    pub words: Vec<WordTiming>,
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
