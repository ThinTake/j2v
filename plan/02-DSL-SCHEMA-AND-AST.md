# J2V Native DSL Schema & Abstract Syntax Tree (AST)

## 1. Overview

The DSL schema defines the JSON contract between the user/agent and `j2v-rs`. It is designed to be **100% compatible** with the web-based J2V schema, ensuring that models trained on CSS/HTML properties can generate valid video projects without learning a new vocabulary.

```
       JSON Input (project.json)
                  │
                  ▼
   Variable & Theme Substitution
   (${primary} -> "#38bdf8")
                  │
                  ▼
      serde_json Deserialization
                  │
                  ▼
  j2v_types::Project (Strongly Typed AST)
                  │
                  ▼
           Schema Validation
                  │
                  ▼
       Validated Project AST
```

---

## 2. Core Project AST Types (`j2v-types`)

```rust
// crates/j2v-types/src/project.rs

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::scene::Scene;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub version: String,
    pub meta: ProjectMeta,
    #[serde(default)]
    pub variables: HashMap<String, String>,
    #[serde(default)]
    pub fonts: Vec<FontDefinition>,
    #[serde(default)]
    pub audio: Option<AudioTracks>,
    /// End-of-video fade into the project background (see §3).
    #[serde(default)]
    pub outro: Option<SceneTransition>,
    pub scenes: Vec<Scene>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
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

fn default_title() -> String { "j2v_video".into() }
fn default_width() -> u32 { 1920 }
fn default_height() -> u32 { 1080 }
fn default_fps() -> u32 { 30 }
fn default_background() -> String { "#000000".into() }

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FontDefinition {
    Family(String),
    Custom {
        family: String,
        src: String,
        #[serde(default)]
        weight: Option<u16>,
        #[serde(default)]
        style: Option<String>,
    },
}
```

---

## 3. Scene & Transition Types

One cut, one effect: `Scene.transition` governs the cut **from the previous scene into this scene**. The first scene's transition plays from the project background; the end-of-video fade lives in `Project.outro`. Cut time is shared (overlap, see doc 01 §8), clamped to half of the shorter adjacent scene; `cut` is a hard cut with no overlap. Unknown preset names are a hard deserialization error.

```rust
// crates/j2v-types/src/scene.rs

use serde::{Deserialize, Serialize};
use crate::node::Node;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    pub id: String,
    /// Explicit duration (e.g. "5s", "150f") or omitted for auto-computed duration
    pub duration: Option<String>,
    #[serde(default)]
    pub background: Option<String>,
    #[serde(default)]
    pub transition: Option<SceneTransition>,
    pub nodes: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneTransition {
    #[serde(default)]
    pub preset: TransitionKind, // default: fade
    #[serde(default = "default_transition_duration")]
    pub duration: String, // e.g. "0.5s"
    /// Easing over the 0..1 cut progress. Defaults per preset
    /// (easeInOut for wipes/masks, linear for glitch, easeOut for pixelate).
    #[serde(default)]
    pub easing: Option<String>,
    // Per-preset parameters (all optional, all clamped):
    #[serde(default)]
    pub count: Option<u32>, // blinds slats / brush strokes / drops / glitch slices
    #[serde(default)]
    pub angle: Option<f32>, // diagonalWipe travel direction, degrees
    #[serde(default)]
    pub feather: Option<f32>, // soft-edge width of wipe masks, 0..1
    #[serde(default)]
    pub direction: Option<String>, // "horizontal" | "vertical" (blinds)
    #[serde(default)]
    pub intensity: Option<f32>, // effect strength 0..1 (glitch, liquid)
    #[serde(default)]
    pub seed: Option<u64>, // deterministic noise seed (default: hash of scene id)
}

/// Every supported cut preset, serialized camelCase.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TransitionKind {
    Cut,          // hard cut, no overlap
    #[default]
    Fade,         // crossfade (alias: "crossfade")
    Dissolve,     // film-style dissolve
    FadeToBlack,  // dip through black
    SlideLeft, SlideRight, SlideUp, SlideDown,
    WipeLeft, WipeRight, WipeUp, WipeDown, // hard-edge reveals
    DiagonalWipe, // soft-edged diagonal reveal (angle, feather)
    ZoomIn, ZoomOut,
    Blinds,       // venetian slats (count, direction)
    Pixelate,     // block-mosaic dissolve
    PaintBrush,   // procedural brush-stroke reveal (count)
    LiquidStreaks, // vertical streak distortion settle (intensity)
    LiquidDrops,  // expanding droplet reveals (count)
    Glitch,       // RGB-split slice displacement, ends with a punch (intensity)
    GlitchReveal, // peaks mid-cut, resolves clean (intensity)
    PageTurn,     // corner curl with shadow + backface (2D approximation)
}
```

---

## 4. Node Hierarchy & Attributes

```rust
// crates/j2v-types/src/node.rs

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use crate::style::Style;
use crate::animation::{AnimationIn, AnimationOut, PropertyAnimation};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub tag: String, // "div", "h1", "p", "span", "img", "svg", "shape", "lottie", "narrator"
    pub id: Option<String>,
    
    // Timing attributes
    pub start: Option<String>,
    pub duration: Option<String>,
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

    // Animation descriptors
    pub animation_in: Option<AnimationIn>,
    pub animation_out: Option<AnimationOut>,
    #[serde(default)]
    pub animations: Vec<PropertyAnimation>,

    // Children for container nodes
    #[serde(default)]
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TriggerBy {
    Single(String),
    Multiple(Vec<String>),
}
```

---

## 5. CSS Style Representation (`j2v-types::style`)

The `Style` struct mirrors camelCase CSS properties used in web browsers:

```rust
// crates/j2v-types/src/style.rs

use serde::{Deserialize, Serialize};
use crate::values::{Color, LengthPercentageAuto, LengthPercentage, Transform};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    // --- Layout & Flexbox ---
    pub display: Option<Display>,
    pub flex_direction: Option<FlexDirection>,
    pub flex_wrap: Option<FlexWrap>,
    pub justify_content: Option<JustifyContent>,
    pub align_items: Option<AlignItems>,
    pub align_self: Option<AlignSelf>,
    pub align_content: Option<AlignContent>,
    pub flex_grow: Option<f32>,
    pub flex_shrink: Option<f32>,
    pub flex_basis: Option<LengthPercentageAuto>,

    // --- Box Dimensions ---
    pub width: Option<LengthPercentageAuto>,
    pub height: Option<LengthPercentageAuto>,
    pub min_width: Option<LengthPercentageAuto>,
    pub min_height: Option<LengthPercentageAuto>,
    pub max_width: Option<LengthPercentageAuto>,
    pub max_height: Option<LengthPercentageAuto>,
    pub aspect_ratio: Option<f32>,

    // --- Spacing ---
    pub padding: Option<LengthPercentage>,
    pub padding_top: Option<LengthPercentage>,
    pub padding_right: Option<LengthPercentage>,
    pub padding_bottom: Option<LengthPercentage>,
    pub padding_left: Option<LengthPercentage>,
    pub margin: Option<LengthPercentageAuto>,
    pub margin_top: Option<LengthPercentageAuto>,
    pub margin_right: Option<LengthPercentageAuto>,
    pub margin_bottom: Option<LengthPercentageAuto>,
    pub margin_left: Option<LengthPercentageAuto>,
    pub gap: Option<LengthPercentage>,
    pub row_gap: Option<LengthPercentage>,
    pub column_gap: Option<LengthPercentage>,

    // --- Positioning ---
    pub position: Option<Position>,
    pub top: Option<LengthPercentageAuto>,
    pub right: Option<LengthPercentageAuto>,
    pub bottom: Option<LengthPercentageAuto>,
    pub left: Option<LengthPercentageAuto>,
    pub z_index: Option<i32>,

    // --- Typography ---
    pub color: Option<Color>,
    pub font_size: Option<LengthPercentage>,
    pub font_family: Option<String>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub line_height: Option<f32>, // Multiple of font size (e.g. 1.4) or px
    pub letter_spacing: Option<f32>,
    pub text_align: Option<TextAlign>,

    // --- Visual Decoration ---
    pub background_color: Option<Color>,
    pub border_radius: Option<LengthPercentage>,
    pub border_top_left_radius: Option<LengthPercentage>,
    pub border_top_right_radius: Option<LengthPercentage>,
    pub border_bottom_left_radius: Option<LengthPercentage>,
    pub border_bottom_right_radius: Option<LengthPercentage>,
    pub border_width: Option<f32>,
    pub border_color: Option<Color>,
    pub border_style: Option<BorderStyle>,
    pub box_shadow: Option<String>,
    pub opacity: Option<f32>,
    pub overflow: Option<Overflow>,

    // --- Transforms & Compositing ---
    pub transform: Option<Transform>,
    pub object_fit: Option<ObjectFit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Display {
    Flex,
    Grid,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FlexDirection {
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum JustifyContent {
    FlexStart,
    FlexEnd,
    Center,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AlignItems {
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Position {
    Relative,
    Absolute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectFit {
    Fill,
    Contain,
    Cover,
    None,
}
```

---

## 6. Flexible Length & Color Deserialization

LLMs produce lengths as either numbers (`64`) or strings (`"64px"`, `"50%"`, `"auto"`). A custom Serde deserializer handles all forms gracefully:

```rust
// crates/j2v-types/src/values.rs

use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub enum LengthPercentageAuto {
    Auto,
    Points(f32),
    Percent(f32), // 0.0 to 1.0
}

impl<'de> Deserialize<'de> for LengthPercentageAuto {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::Error;
        let v = serde_json::Value::deserialize(deserializer)?;
        match v {
            serde_json::Value::Number(num) => {
                Ok(LengthPercentageAuto::Points(num.as_f64().unwrap() as f32))
            }
            serde_json::Value::String(s) => {
                let trimmed = s.trim();
                if trimmed.eq_ignore_ascii_case("auto") {
                    Ok(LengthPercentageAuto::Auto)
                } else if trimmed.ends_with('%') {
                    let pct = trimmed[..trimmed.len() - 1].parse::<f32>()
                        .map_err(D::Error::custom)? / 100.0;
                    Ok(LengthPercentageAuto::Percent(pct))
                } else if trimmed.ends_with("px") {
                    let pts = trimmed[..trimmed.len() - 2].parse::<f32>()
                        .map_err(D::Error::custom)?;
                    Ok(LengthPercentageAuto::Points(pts))
                } else if let Ok(pts) = trimmed.parse::<f32>() {
                    Ok(LengthPercentageAuto::Points(pts))
                } else {
                    Err(D::Error::custom(format!("Invalid length: '{}'", s)))
                }
            }
            _ => Err(D::Error::custom("Expected number or string for length")),
        }
    }
}
```

---

## 7. Variable & Theme Pre-Processing

Before parsing JSON into typed structs, variables like `${primary}` or `$bg` are interpolated recursively across the raw JSON AST:

```rust
// crates/j2v-types/src/variables.rs

use std::collections::HashMap;
use serde_json::Value;

pub fn substitute_variables(value: &mut Value, variables: &HashMap<String, String>) {
    match value {
        Value::String(s) => {
            let mut resolved = s.clone();
            for (key, val) in variables {
                // Support ${key} and $key
                let curly_pattern = format!("${{{}}}", key);
                let bare_pattern = format!("${}", key);
                if resolved.contains(&curly_pattern) {
                    resolved = resolved.replace(&curly_pattern, val);
                }
                if resolved.contains(&bare_pattern) {
                    resolved = resolved.replace(&bare_pattern, val);
                }
            }
            *s = resolved;
        }
        Value::Array(arr) => {
            for item in arr {
                substitute_variables(item, variables);
            }
        }
        Value::Object(map) => {
            for (_, item) in map {
                substitute_variables(item, variables);
            }
        }
        _ => {}
    }
}
```

This guarantees that variables defined in `variables: { "bg": "#1e1e2e" }` propagate into styles, SVG markup, and content strings seamlessly.
