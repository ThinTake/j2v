use serde::{Deserialize, Serialize};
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
    pub nodes: Vec<Node>,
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
    /// Deterministic seed for procedural masks/noise. Defaults to a hash of
    /// the scene id so renders are reproducible frame-to-frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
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
            seed: None,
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
    /// RGB-split slice displacement, ends with a punch.
    Glitch,
    /// Same as glitch but resolves to a clean frame.
    GlitchReveal,
    /// Corner-curl page turn (2D approximation with shadow + backface).
    PageTurn,
}

impl TransitionKind {
    /// Default easing when the transition JSON omits `easing`.
    pub fn default_easing(&self) -> &'static str {
        match self {
            TransitionKind::Cut => "linear",
            TransitionKind::Glitch | TransitionKind::GlitchReveal => "linear",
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
    fn test_param_clamping() {
        let t = SceneTransition { count: Some(1000), feather: Some(5.0), intensity: Some(-1.0), ..Default::default() };
        assert_eq!(t.slats(), 64);
        assert_eq!(t.feather01(), 1.0);
        assert_eq!(t.intensity01(), 0.0);
    }
}
