use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::node::Node;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<SceneTransition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats: Vec<SceneBeat>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Node>,
}

/// One progressive reveal step in a scene-level `beats` choreography.
///
/// `at` is a full J2V timeline expression (`"0s"`, `"vo@word:pipeline"`,
/// `"vo@word:pipeline + 0.2s"`). `show`/`dim`/`hide` list target node ids
/// with optional `#` prefix (`"#card-1"` and `"card-1"` are equivalent).
/// Targets are resolved recursively into `node.children`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneBeat {
    pub at: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub show: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dim: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hide: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stagger: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum SceneItem {
    Reference(SceneReference),
    Inline(Scene),
}

impl<'de> Deserialize<'de> for SceneItem {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let val = serde_json::Value::deserialize(deserializer)?;
        if let Some(obj) = val.as_object() {
            if obj.contains_key("$ref") || obj.contains_key("src") {
                return SceneReference::deserialize(val)
                    .map(SceneItem::Reference)
                    .map_err(serde::de::Error::custom);
            }
        }
        Scene::deserialize(val)
            .map(SceneItem::Inline)
            .map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneReference {
    #[serde(rename = "$ref", alias = "src")]
    pub ref_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<SceneTransition>,
}

/// How a scene arrives: governs the cut from the previous scene into this
/// scene. The first scene's transition plays from the project background.
/// The end-of-video fade is `Project::outro`. One cut, one effect — there is
/// intentionally no separate `in`/`out` pair.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneTransition {
    #[serde(default)]
    pub preset: TransitionKind,
    #[serde(default = "default_transition_duration")]
    pub duration: String,
    /// Easing applied to the 0..1 cut progress. Each preset has a default
    /// (`easeInOut` for wipes/masks, `linear` for glitch); explicit values
    /// are `linear | ease | easeIn | easeOut | easeInOut | cubic-bezier(...)`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub easing: Option<String>,
    /// Blinds slat count / liquid drop count / glitch slice count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
    /// Diagonal wipe angle in degrees (direction of travel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub angle: Option<f32>,
    /// Soft-edge width of wipe/brush masks, 0 (hard) .. 1 (very soft).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feather: Option<f32>,
    /// `horizontal` | `vertical` (blinds, glitch slices).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    /// Effect strength 0..1 (glitch, liquid turbulence).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intensity: Option<f32>,
    /// Solid paint color for `inkDrop` and `blockReveal` (`#rrggbb`).
    /// When set, the travelling drop/block is painted in this color (with a
    /// thin rim where it meets the incoming scene); when absent, `inkDrop`
    /// reveals the incoming scene directly through a clean bubble mask and
    /// `blockReveal` falls back to `#111111`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Deterministic seed for procedural masks/noise. Defaults to a hash of
    /// the scene id so renders are reproducible frame-to-frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// Path to a custom .glsl transition file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
    /// Inline GLSL source code for the transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub glsl: Option<String>,
    /// Named built-in GL-Transition (e.g. "ripple", "crosszoom", "burn", "dreamy").
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "glTransition")]
    pub gl_transition: Option<String>,
    /// Custom uniform parameters passed into the shader (numbers, colors, vectors).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uniforms: Option<HashMap<String, serde_json::Value>>,
}

impl Default for SceneTransition {
    fn default() -> Self {
        Self {
            preset: TransitionKind::default(),
            duration: default_transition_duration(),
            easing: None,
            count: None,
            angle: None,
            feather: None,
            direction: None,
            intensity: None,
            color: None,
            seed: None,
            src: None,
            glsl: None,
            gl_transition: None,
            uniforms: None,
        }
    }
}

impl SceneTransition {
    pub fn slats(&self) -> u32 {
        self.count.unwrap_or(8).clamp(2, 64)
    }

    pub fn slices(&self) -> u32 {
        self.count.unwrap_or(24).clamp(4, 128)
    }

    pub fn drops(&self) -> u32 {
        self.count.unwrap_or(7).clamp(1, 64)
    }

    /// Paint color for `inkDrop` / `blockReveal`. Falls back to near-black
    /// for the block wipe; `inkDrop` without a color renders a clean
    /// incoming-scene bubble instead (handled by the renderer).
    pub fn paint_color(&self) -> &str {
        self.color.as_deref().unwrap_or("#111111")
    }

    pub fn angle_deg(&self) -> f32 {
        self.angle.unwrap_or(45.0)
    }

    pub fn feather01(&self) -> f32 {
        self.feather.unwrap_or(0.15).clamp(0.0, 1.0)
    }

    pub fn is_vertical(&self) -> bool {
        matches!(self.direction.as_deref(), Some("vertical"))
    }

    pub fn intensity01(&self) -> f32 {
        self.intensity.unwrap_or(0.7).clamp(0.0, 1.0)
    }
}

/// Every supported cut preset. Serialized camelCase (`slideLeft`,
/// `diagonalWipe`, `paintBrush`, `glitchReveal`, ...). Unknown names are a
/// hard deserialization error — use `cut` for a hard cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TransitionKind {
    /// Hard cut, no overlap blending.
    Cut,
    /// Crossfade (default).
    #[default]
    #[serde(alias = "crossfade")]
    Fade,
    Dissolve,
    FadeToBlack,
    SlideLeft,
    SlideRight,
    SlideUp,
    SlideDown,
    WipeLeft,
    WipeRight,
    WipeUp,
    WipeDown,
    /// Soft-edged diagonal wipe at `angle` degrees.
    #[serde(alias = "wipeDiagonal")]
    DiagonalWipe,
    ZoomIn,
    ZoomOut,
    /// Venetian-blind slats (`count`, `direction`).
    Blinds,
    /// Block-mosaic dissolve.
    Pixelate,
    /// Procedural brush-stroke reveal.
    PaintBrush,
    /// Vertical streak distortion settle.
    LiquidStreaks,
    /// Expanding droplet reveals.
    LiquidDrops,
    /// Single hero drop falls from above (gravity ease) then splashes into
    /// an expanding circle that reveals the incoming scene. Optional `color`
    /// paints the falling drop and a thin rim; without it the bubble shows
    /// the incoming scene directly. Choreographed on raw cut progress
    /// (`easing` is ignored).
    InkDrop,
    /// Solid `color` band sweeps in from the left at heading height, expands
    /// vertically to a full-screen cover, then slides off to the right
    /// revealing the incoming scene. Defaults to `#111111` without `color`.
    /// Choreographed on raw cut progress (`easing` is ignored).
    BlockReveal,
    /// RGB-split slice displacement, ends with a punch.
    Glitch,
    /// Same as glitch but resolves to a clean frame.
    GlitchReveal,
    /// Corner-curl page turn (2D approximation with shadow + backface).
    PageTurn,
    /// Shared-element Magic Move: interpolate nodes sharing `morphId`
    /// across the cut (bounding box + radius + background, crossfaded
    /// content on top). Base layers blend as a crossfade.
    Morph,
    /// Custom GLSL fragment shader or built-in GL-Transition.
    Shader,
}

impl TransitionKind {
    /// Default easing when the transition JSON omits `easing`.
    pub fn default_easing(&self) -> &'static str {
        match self {
            TransitionKind::Cut => "linear",
            TransitionKind::Shader => "linear",
            TransitionKind::Glitch | TransitionKind::GlitchReveal => "linear",
            // Choreographed on raw cut progress; easing would only warp the
            // fixed beats, so these default to linear (and ignore the value).
            TransitionKind::InkDrop | TransitionKind::BlockReveal => "linear",
            // Magic Move runs its own fixed cubic-bezier(0.22, 1.0, 0.36, 1.0)
            // easing internally; the outer cut easing is ignored.
            TransitionKind::Morph => "linear",
            TransitionKind::Pixelate | TransitionKind::Dissolve => "easeOut",
            _ => "easeInOut",
        }
    }

    /// True for effects that composite A-over-B with full-scene transforms
    /// rather than a reveal mask (used by the renderer fast paths).
    pub fn is_transform_blend(&self) -> bool {
        matches!(
            self,
            TransitionKind::SlideLeft
                | TransitionKind::SlideRight
                | TransitionKind::SlideUp
                | TransitionKind::SlideDown
                | TransitionKind::ZoomIn
                | TransitionKind::ZoomOut
        )
    }
}

fn default_transition_duration() -> String {
    "0.5s".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_single_transition_shape_parses() {
        let t: SceneTransition =
            serde_json::from_str(r#"{"preset": "blinds", "duration": "0.8s", "count": 12}"#)
                .unwrap();
        assert_eq!(t.preset, TransitionKind::Blinds);
        assert_eq!(t.slats(), 12);
    }

    #[test]
    fn test_transition_defaults_to_fade() {
        let t: SceneTransition = serde_json::from_str(r#"{}"#).unwrap();
        assert_eq!(t.preset, TransitionKind::Fade);
        assert_eq!(t.duration, "0.5s");
        assert_eq!(t.easing, None);
    }

    #[test]
    fn test_unknown_preset_is_hard_error() {
        let r: Result<SceneTransition, _> = serde_json::from_str(r#"{"preset": "swirl"}"#);
        assert!(r.is_err());
    }

    #[test]
    fn test_all_requested_presets_parse() {
        for name in [
            "paintBrush",
            "diagonalWipe",
            "blinds",
            "pixelate",
            "pageTurn",
            "liquidStreaks",
            "liquidDrops",
            "glitch",
            "glitchReveal",
            "inkDrop",
            "blockReveal",
            "shader",
        ] {
            let json = format!(r#"{{"preset": "{}"}}"#, name);
            let t: SceneTransition = serde_json::from_str(&json)
                .unwrap_or_else(|e| panic!("preset {} failed: {}", name, e));
            assert_eq!(
                serde_json::to_value(&t).unwrap()["preset"],
                serde_json::Value::String(name.to_string())
            );
        }
    }

    #[test]
    fn test_shader_transition_parses_with_custom_uniforms() {
        let json = r#"{
            "preset": "shader",
            "glTransition": "ripple",
            "src": "shaders/ripple.glsl",
            "uniforms": {
                "amplitude": 30.0,
                "speed": 2.0
            }
        }"#;
        let t: SceneTransition = serde_json::from_str(json).unwrap();
        assert_eq!(t.preset, TransitionKind::Shader);
        assert_eq!(t.gl_transition.as_deref(), Some("ripple"));
        assert_eq!(t.src.as_deref(), Some("shaders/ripple.glsl"));
        let uniforms = t.uniforms.unwrap();
        assert_eq!(uniforms.get("amplitude").unwrap(), &serde_json::json!(30.0));
    }

    #[test]
    fn test_param_clamping() {
        let t = SceneTransition { count: Some(1000), feather: Some(5.0), intensity: Some(-1.0), ..Default::default() };
        assert_eq!(t.slats(), 64);
        assert_eq!(t.feather01(), 1.0);
        assert_eq!(t.intensity01(), 0.0);
    }

    #[test]
    fn test_cover_presets_parse_with_color() {
        for name in ["inkDrop", "blockReveal"] {
            let json = format!(r##"{{"preset": "{}", "duration": "0.8s", "color": "#C8102E"}}"##, name);
            let t: SceneTransition = serde_json::from_str(&json)
                .unwrap_or_else(|e| panic!("preset {} failed: {}", name, e));
            assert_eq!(t.paint_color(), "#C8102E");
        }
        let plain: SceneTransition = serde_json::from_str(r#"{"preset": "inkDrop"}"#).unwrap();
        assert_eq!(plain.paint_color(), "#111111");
        assert_eq!(plain.color, None);
    }
}
