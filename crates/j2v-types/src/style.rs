use serde::{Deserialize, Serialize};
use crate::values::{BoxEdges, Color, LengthPercentage, LengthPercentageAuto};

/// Accepts either a string or a JSON number for properties such as
/// `animationIterationCount`, where CSS authors commonly write `3` but the
/// typed style field stores the raw or serialized token as a string.
fn deserialize_opt_string_or_number<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let value: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(s)) => Ok(Some(s)),
        Some(serde_json::Value::Number(n)) => Ok(Some(n.to_string())),
        Some(other) => Err(D::Error::custom(format!(
            "expected string or number, got {other}"
        ))),
    }
}

pub fn deserialize_f32_opt<'de, D>(deserializer: D) -> Result<Option<f32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => Ok(n.as_f64().map(|v| v as f32)),
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() || trimmed.starts_with("${") || (trimmed.starts_with('$') && trimmed.len() > 1) {
                Ok(None)
            } else {
                trimmed.parse::<f32>().map(Some).map_err(D::Error::custom)
            }
        }
        _ => Err(D::Error::custom("expected number or numeric string")),
    }
}

pub fn deserialize_aspect_ratio_opt<'de, D>(deserializer: D) -> Result<Option<f32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => Ok(n.as_f64().map(|v| v as f32)),
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if let Some((w, h)) = trimmed.split_once('/') {
                let w_val = w.trim().parse::<f32>().map_err(D::Error::custom)?;
                let h_val = h.trim().parse::<f32>().map_err(D::Error::custom)?;
                if h_val != 0.0 {
                    return Ok(Some(w_val / h_val));
                }
            } else if let Some((w, h)) = trimmed.split_once(':') {
                let w_val = w.trim().parse::<f32>().map_err(D::Error::custom)?;
                let h_val = h.trim().parse::<f32>().map_err(D::Error::custom)?;
                if h_val != 0.0 {
                    return Ok(Some(w_val / h_val));
                }
            }
            trimmed.parse::<f32>().map(Some).map_err(D::Error::custom)
        }
        _ => Err(D::Error::custom("expected number or aspect ratio string (e.g. 16/9)")),
    }
}

/// Root/body font size used when neither `meta.rootFontSize` nor an ancestor
/// declares a size. Matches the browser's default `16px`.
pub const DEFAULT_TEXT_FONT_SIZE: f32 = 16.0;

/// How a tag's UA stylesheet declares `font-size`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UaFontSize {
    /// No declaration: the computed font size is inherited from the parent.
    Inherit,
    /// Declared in `em`, relative to the parent's computed font size.
    Em(f32),
}

/// The UA-sheet text declarations for a tag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UaTextDefaults {
    pub font_size: UaFontSize,
    /// `None` = inherit the parent's weight.
    pub font_weight: Option<u16>,
    /// `None` = inherit the parent's style.
    pub font_style: Option<FontStyle>,
    /// `None` = inherit the parent's alignment.
    pub text_align: Option<TextAlign>,
}

/// Browser UA stylesheet for text tags, restricted to the properties j2v
/// supports. Heading sizes are parent-relative `em` values, exactly like the
/// HTML rendering spec; `p`/`div`/`span`/`text`/`li` inherit everything.
pub fn ua_text_defaults(tag: &str) -> UaTextDefaults {
    let (font_size, font_weight, font_style, text_align) = match tag.to_ascii_lowercase().as_str() {
        "h1" => (UaFontSize::Em(2.0), Some(700), None, None),
        "h2" => (UaFontSize::Em(1.5), Some(700), None, None),
        "h3" => (UaFontSize::Em(1.17), Some(700), None, None),
        "h4" => (UaFontSize::Em(1.0), Some(700), None, None),
        "h5" => (UaFontSize::Em(0.83), Some(700), None, None),
        "h6" => (UaFontSize::Em(0.67), Some(700), None, None),
        "th" => (UaFontSize::Inherit, Some(700), None, Some(TextAlign::Center)),
        "caption" => (UaFontSize::Inherit, None, None, Some(TextAlign::Center)),
        "strong" | "b" => (UaFontSize::Inherit, Some(700), None, None),
        "em" | "i" => (UaFontSize::Inherit, None, Some(FontStyle::Italic), None),
        _ => (UaFontSize::Inherit, None, None, None),
    };
    UaTextDefaults {
        font_size,
        font_weight,
        font_style,
        text_align,
    }
}

/// Resolves a tag's UA `font-size` against the parent size. `None` means the
/// tag inherits the parent's computed size.
pub fn ua_font_size_for_tag(tag: &str, parent_font_size: f32) -> Option<f32> {
    match ua_text_defaults(tag).font_size {
        UaFontSize::Inherit => None,
        UaFontSize::Em(ratio) => Some(parent_font_size * ratio),
    }
}

/// UA-sheet default font size for a tag evaluated at the root size. Used as a
/// defensive renderer fallback when a node tree did not go through the computed
/// pass; normal rendering reads the computed `fontSize` instead.
pub fn default_font_size_for_tag(tag: &str) -> f32 {
    ua_font_size_for_tag(tag, DEFAULT_TEXT_FONT_SIZE).unwrap_or(DEFAULT_TEXT_FONT_SIZE)
}

/// UA-sheet default font weight for a tag (h1–h6/th/strong are bold).
pub fn default_font_weight_for_tag(tag: &str) -> u16 {
    ua_text_defaults(tag).font_weight.unwrap_or(400)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Style {
    // --- Layout & Flexbox ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Display>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex_direction: Option<FlexDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex_wrap: Option<FlexWrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify_content: Option<JustifyContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_items: Option<AlignItems>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_self: Option<AlignSelf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_content: Option<AlignContent>,
    #[serde(default, deserialize_with = "deserialize_f32_opt", skip_serializing_if = "Option::is_none")]
    pub flex_grow: Option<f32>,
    #[serde(default, deserialize_with = "deserialize_f32_opt", skip_serializing_if = "Option::is_none")]
    pub flex_shrink: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex_basis: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flex: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<i32>,

    // --- Grid Layout ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_template_columns: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_template_rows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_row: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-column-start")]
    pub grid_column_start: Option<GridPlacementValue>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-column-end")]
    pub grid_column_end: Option<GridPlacementValue>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-row-start")]
    pub grid_row_start: Option<GridPlacementValue>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-row-end")]
    pub grid_row_end: Option<GridPlacementValue>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-auto-columns")]
    pub grid_auto_columns: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-auto-rows")]
    pub grid_auto_rows: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-auto-flow")]
    pub grid_auto_flow: Option<GridAutoFlow>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "justify-items")]
    pub justify_items: Option<AlignItems>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "justify-self")]
    pub justify_self: Option<AlignSelf>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-template-areas")]
    pub grid_template_areas: Option<GridTemplateAreasValue>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-area")]
    pub grid_area: Option<String>,

    // --- Box Dimensions ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height: Option<LengthPercentageAuto>,
    #[serde(default, deserialize_with = "deserialize_aspect_ratio_opt", skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "box-sizing")]
    pub box_sizing: Option<BoxSizing>,

    // --- Spacing ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding: Option<BoxEdges>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding_top: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding_right: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding_bottom: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub padding_left: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_top: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_right: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_bottom: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_left: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gap: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_gap: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column_gap: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-gap")]
    pub grid_gap: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-row-gap")]
    pub grid_row_gap: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "grid-column-gap")]
    pub grid_column_gap: Option<LengthPercentage>,

    // --- Positioning ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<LengthPercentageAuto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z_index: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visibility: Option<Visibility>,

    // --- Typography ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<FontWeight>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_style: Option<FontStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter_spacing: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align: Option<TextAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_decoration: Option<TextDecoration>,

    // --- Visual Decoration ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_radius: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_left_radius: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_right_radius: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_left_radius: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_right_radius: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub box_shadow: Option<String>,
    #[serde(default, deserialize_with = "deserialize_f32_opt", skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overflow: Option<Overflow>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "overflow-x")]
    pub overflow_x: Option<Overflow>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "overflow-y")]
    pub overflow_y: Option<Overflow>,

    // --- Phase 5: Borders & Blueprint Strokes ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_right: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_left: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_right_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_left_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_right_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_left_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_right_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_left_style: Option<BorderStyle>,

    // --- Phase 5: Outlines ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outline_offset: Option<LengthPercentage>,

    // --- Transforms & Asset Display ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_fit: Option<ObjectFit>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "object-position")]
    pub object_position: Option<String>,

    // --- Phase 1: Cinematic Visual FX ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop_filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_clip: Option<BackgroundClip>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mix_blend_mode: Option<MixBlendMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isolation: Option<Isolation>,

    // --- Phase 2: Kinetic Typography & Subtitles ---
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "-webkit-text-stroke", alias = "webkitTextStroke")]
    pub text_stroke: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_stroke_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_stroke_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_shadow: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_variant_numeric: Option<FontVariantNumeric>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_feature_settings: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_transform: Option<TextTransform>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub white_space: Option<WhiteSpace>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_wrap: Option<TextWrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_overflow: Option<TextOverflow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_clamp: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_lines: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_spacing: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "word-break")]
    pub word_break: Option<WordBreak>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "overflow-wrap")]
    pub overflow_wrap: Option<OverflowWrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_decoration_style: Option<TextDecorationStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_decoration_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_decoration_thickness: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub baseline_shift: Option<LengthPercentage>,

    // --- Tables (HTML <table> presentation properties) ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vertical_align: Option<VerticalAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_collapse: Option<BorderCollapse>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_spacing: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table_layout: Option<TableLayout>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption_side: Option<CaptionSide>,

    // --- Phase 3: Transform Pivots & 3D Depth ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perspective: Option<Perspective>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub perspective_origin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backface_visibility: Option<BackfaceVisibility>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transform_style: Option<TransformStyle>,

    // --- Phase 4: Background Textures & Patterns ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_repeat: Option<BackgroundRepeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_blend_mode: Option<MixBlendMode>,

    // --- Phase 6: Vector Clipping & Advanced Masking ---
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "clip-path")]
    pub clip_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-image")]
    pub mask_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-size")]
    pub mask_size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-position")]
    pub mask_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-repeat")]
    pub mask_repeat: Option<BackgroundRepeat>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-type")]
    pub mask_type: Option<MaskType>,

    // --- CSS Animations ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-name")]
    pub animation_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-duration")]
    pub animation_duration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-timing-function")]
    pub animation_timing_function: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-delay")]
    pub animation_delay: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "animation-iteration-count",
        deserialize_with = "deserialize_opt_string_or_number"
    )]
    pub animation_iteration_count: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-direction")]
    pub animation_direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-fill-mode")]
    pub animation_fill_mode: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-play-state")]
    pub animation_play_state: Option<String>,
}

impl Style {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    #[inline]
    pub fn border_width_px(&self) -> Option<f32> {
        self.border_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn border_top_width_px(&self) -> Option<f32> {
        self.border_top_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn border_right_width_px(&self) -> Option<f32> {
        self.border_right_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn border_bottom_width_px(&self) -> Option<f32> {
        self.border_bottom_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn border_left_width_px(&self) -> Option<f32> {
        self.border_left_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn outline_width_px(&self) -> Option<f32> {
        self.outline_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn outline_offset_px(&self) -> Option<f32> {
        self.outline_offset.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn line_height_val(&self) -> Option<f32> {
        self.line_height.as_ref().map(|lh| lh.to_px())
    }

    #[inline]
    pub fn letter_spacing_px(&self) -> Option<f32> {
        self.letter_spacing.as_ref().map(|ls| ls.to_px())
    }

    #[inline]
    pub fn word_spacing_px(&self) -> Option<f32> {
        self.word_spacing.as_ref().map(|ws| ws.to_px())
    }

    #[inline]
    pub fn text_stroke_width_px(&self) -> Option<f32> {
        self.text_stroke_width.as_ref().map(|w| w.to_px())
    }

    #[inline]
    pub fn text_decoration_thickness_px(&self) -> Option<f32> {
        self.text_decoration_thickness.as_ref().map(|t| t.to_px())
    }

    #[inline]
    pub fn baseline_shift_px(&self) -> Option<f32> {
        self.baseline_shift.as_ref().map(|b| b.to_px())
    }
}

/// Normalizes a frame-override / animation style key to the camelCase form
/// used by [`Style`]'s serde schema (`background-color` → `backgroundColor`,
/// `style.color` → `color`). Kebab-case is the natural spelling in CSS
/// declaration strings, so patches must be normalized before the serde
/// round-trip in `apply_frame_override` — otherwise the unknown key
/// deserializes into an all-`None` `Style` and the patch is silently lost.
pub fn normalize_style_patch_key(key: &str) -> String {
    let stripped = key
        .strip_prefix("style.")
        .or_else(|| key.strip_prefix("attrs."))
        .or_else(|| key.strip_prefix("attr."))
        .unwrap_or(key);
    crate::validator::fuzzy::kebab_to_camel(stripped.trim())
}


#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Display {
    Flex,
    Grid,
    None,
    #[serde(alias = "inline", alias = "inline-block", alias = "contents")]
    Block,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlexDirection {
    #[serde(rename = "row")]
    Row,
    #[serde(rename = "column")]
    Column,
    #[serde(rename = "rowReverse", alias = "row-reverse")]
    RowReverse,
    #[serde(rename = "columnReverse", alias = "column-reverse")]
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FlexWrap {
    Nowrap,
    Wrap,
    #[serde(rename = "wrap-reverse", alias = "wrapReverse")]
    WrapReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JustifyContent {
    #[serde(rename = "flexStart", alias = "flex-start", alias = "start")]
    FlexStart,
    #[serde(rename = "flexEnd", alias = "flex-end", alias = "end")]
    FlexEnd,
    #[serde(rename = "center")]
    Center,
    #[serde(rename = "spaceBetween", alias = "space-between")]
    SpaceBetween,
    #[serde(rename = "spaceAround", alias = "space-around")]
    SpaceAround,
    #[serde(rename = "spaceEvenly", alias = "space-evenly")]
    SpaceEvenly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlignItems {
    #[serde(rename = "flexStart", alias = "flex-start", alias = "start")]
    FlexStart,
    #[serde(rename = "flexEnd", alias = "flex-end", alias = "end")]
    FlexEnd,
    #[serde(rename = "center")]
    Center,
    #[serde(rename = "baseline")]
    Baseline,
    #[serde(rename = "stretch")]
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlignSelf {
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "flexStart", alias = "flex-start", alias = "start")]
    FlexStart,
    #[serde(rename = "flexEnd", alias = "flex-end", alias = "end")]
    FlexEnd,
    #[serde(rename = "center")]
    Center,
    #[serde(rename = "baseline")]
    Baseline,
    #[serde(rename = "stretch")]
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlignContent {
    #[serde(rename = "flexStart", alias = "flex-start", alias = "start")]
    FlexStart,
    #[serde(rename = "flexEnd", alias = "flex-end", alias = "end")]
    FlexEnd,
    #[serde(rename = "center")]
    Center,
    #[serde(rename = "spaceBetween", alias = "space-between")]
    SpaceBetween,
    #[serde(rename = "spaceAround", alias = "space-around")]
    SpaceAround,
    #[serde(rename = "stretch")]
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Position {
    #[serde(rename = "relative")]
    Relative,
    #[serde(rename = "absolute")]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Overflow {
    Visible,
    Hidden,
    Clip,
    Scroll,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GridAutoFlow {
    Row,
    Column,
    #[serde(alias = "row dense", alias = "rowDense")]
    RowDense,
    #[serde(alias = "column dense", alias = "columnDense")]
    ColumnDense,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GridPlacementValue {
    Index(i16),
    Custom(String),
}

impl GridPlacementValue {
    pub fn as_str(&self) -> std::borrow::Cow<'_, str> {
        match self {
            GridPlacementValue::Index(i) => std::borrow::Cow::Owned(i.to_string()),
            GridPlacementValue::Custom(s) => std::borrow::Cow::Borrowed(s.as_str()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum GridTemplateAreasValue {
    Single(String),
    Multiple(Vec<String>),
}

impl GridTemplateAreasValue {
    pub fn to_rows(&self) -> Vec<String> {
        match self {
            GridTemplateAreasValue::Multiple(v) => v.clone(),
            GridTemplateAreasValue::Single(s) => {
                let trimmed = s.trim();
                if trimmed.contains('"') || trimmed.contains('\'') {
                    let mut rows = Vec::new();
                    let mut in_quote = false;
                    let mut current = String::new();
                    let mut quote_char = '"';
                    for c in trimmed.chars() {
                        if !in_quote && (c == '"' || c == '\'') {
                            in_quote = true;
                            quote_char = c;
                            current.clear();
                        } else if in_quote && c == quote_char {
                            in_quote = false;
                            rows.push(current.trim().to_string());
                            current.clear();
                        } else if in_quote {
                            current.push(c);
                        }
                    }
                    if !rows.is_empty() {
                        return rows;
                    }
                }
                trimmed
                    .split(|c| c == '\n' || c == ';')
                    .map(|r| r.trim().to_string())
                    .filter(|r| !r.is_empty())
                    .collect()
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VerticalAlign {
    Baseline,
    Top,
    Middle,
    Bottom,
    Sub,
    Super,
    #[serde(rename = "text-top")]
    TextTop,
    #[serde(rename = "text-bottom")]
    TextBottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BorderCollapse {
    Collapse,
    Separate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableLayout {
    Auto,
    Fixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CaptionSide {
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FontWeight {
    Numeric(u16),
    Named(FontWeightName),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontWeightName {
    Normal,
    Bold,
    Bolder,
    Lighter,
}

impl FontWeight {
    pub fn to_u16(self) -> u16 {
        match self {
            FontWeight::Numeric(n) => n,
            FontWeight::Named(FontWeightName::Normal) => 400,
            FontWeight::Named(FontWeightName::Bold) => 700,
            FontWeight::Named(FontWeightName::Bolder) => 900,
            FontWeight::Named(FontWeightName::Lighter) => 300,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontStyle {
    Normal,
    Italic,
    Oblique,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Ltr,
    Rtl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextDecoration {
    None,
    Underline,
    LineThrough,
    Overline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackgroundClip {
    BorderBox,
    PaddingBox,
    ContentBox,
    Text,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MixBlendMode {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    PlusLighter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontVariantNumeric {
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "tabular-nums", alias = "tabularNums")]
    TabularNums,
    #[serde(rename = "proportional-nums", alias = "proportionalNums")]
    ProportionalNums,
    #[serde(rename = "oldstyle-nums", alias = "oldstyleNums")]
    OldstyleNums,
    #[serde(rename = "lining-nums", alias = "liningNums")]
    LiningNums,
    #[serde(rename = "diagonal-fractions", alias = "diagonalFractions")]
    DiagonalFractions,
    #[serde(rename = "stacked-fractions", alias = "stackedFractions")]
    StackedFractions,
    #[serde(rename = "ordinal")]
    Ordinal,
    #[serde(rename = "slashed-zero", alias = "slashedZero")]
    SlashedZero,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhiteSpace {
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "nowrap")]
    Nowrap,
    #[serde(rename = "pre")]
    Pre,
    #[serde(rename = "pre-wrap", alias = "preWrap")]
    PreWrap,
    #[serde(rename = "pre-line", alias = "preLine")]
    PreLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextWrap {
    #[serde(rename = "wrap")]
    Wrap,
    #[serde(rename = "nowrap")]
    Nowrap,
    #[serde(rename = "balance")]
    Balance,
    #[serde(rename = "pretty")]
    Pretty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextOverflow {
    Clip,
    Ellipsis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDecorationStyle {
    Solid,
    Double,
    Dotted,
    Dashed,
    Wavy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Perspective {
    Number(f32),
    Length(String),
}

impl Perspective {
    pub fn to_px(&self) -> Option<f32> {
        match self {
            Perspective::Number(n) => Some(*n),
            Perspective::Length(s) => {
                let trimmed = s.trim();
                if trimmed.eq_ignore_ascii_case("none") {
                    None
                } else if trimmed.ends_with("px") {
                    trimmed[..trimmed.len() - 2].trim().parse::<f32>().ok()
                } else {
                    trimmed.parse::<f32>().ok()
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackfaceVisibility {
    Visible,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransformStyle {
    #[serde(rename = "flat")]
    Flat,
    #[serde(rename = "preserve-3d", alias = "preserve3d")]
    Preserve3d,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackgroundRepeat {
    #[serde(rename = "repeat")]
    Repeat,
    #[serde(rename = "no-repeat", alias = "noRepeat")]
    NoRepeat,
    #[serde(rename = "repeat-x", alias = "repeatX")]
    RepeatX,
    #[serde(rename = "repeat-y", alias = "repeatY")]
    RepeatY,
    #[serde(rename = "round")]
    Round,
    #[serde(rename = "space")]
    Space,
}

impl Default for BackgroundRepeat {
    fn default() -> Self {
        Self::Repeat
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BorderStyle {
    #[default]
    #[serde(rename = "solid")]
    Solid,
    #[serde(rename = "dashed")]
    Dashed,
    #[serde(rename = "dotted")]
    Dotted,
    #[serde(rename = "double")]
    Double,
    #[serde(rename = "none")]
    None,
    #[serde(rename = "hidden")]
    Hidden,
}

impl BorderStyle {
    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_lowercase().as_str() {
            "solid" => Some(Self::Solid),
            "dashed" => Some(Self::Dashed),
            "dotted" => Some(Self::Dotted),
            "double" => Some(Self::Double),
            "none" => Some(Self::None),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum BoxSizing {
    #[default]
    #[serde(rename = "content-box", alias = "contentBox")]
    ContentBox,
    #[serde(rename = "border-box", alias = "borderBox")]
    BorderBox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Visibility {
    #[default]
    Visible,
    Hidden,
    #[serde(rename = "collapse")]
    Collapse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaskType {
    #[default]
    Alpha,
    Luminance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Isolation {
    #[default]
    Auto,
    Isolate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WordBreak {
    #[default]
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "break-all", alias = "breakAll")]
    BreakAll,
    #[serde(rename = "keep-all", alias = "keepAll")]
    KeepAll,
    #[serde(rename = "break-word", alias = "breakWord")]
    BreakWord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OverflowWrap {
    #[default]
    #[serde(rename = "normal")]
    Normal,
    #[serde(rename = "break-word", alias = "breakWord")]
    BreakWord,
    #[serde(rename = "anywhere")]
    Anywhere,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_phase6_styles_deserialization() {
        let json_camel = r#"{
            "clipPath": "circle(50% at 50% 50%)",
            "mask": "linear-gradient(to bottom, black 50%, transparent)",
            "maskImage": "url(mask.png)",
            "maskSize": "cover",
            "maskPosition": "center",
            "maskRepeat": "no-repeat"
        }"#;

        let style: Style = serde_json::from_str(json_camel).unwrap();
        assert_eq!(style.clip_path.as_deref(), Some("circle(50% at 50% 50%)"));
        assert_eq!(style.mask.as_deref(), Some("linear-gradient(to bottom, black 50%, transparent)"));
        assert_eq!(style.mask_image.as_deref(), Some("url(mask.png)"));
        assert_eq!(style.mask_size.as_deref(), Some("cover"));
        assert_eq!(style.mask_position.as_deref(), Some("center"));
        assert_eq!(style.mask_repeat, Some(BackgroundRepeat::NoRepeat));

        // Test kebab-case aliases
        let json_kebab = r#"{
            "clip-path": "polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)",
            "mask-image": "radial-gradient(circle, black, transparent)",
            "mask-repeat": "repeat-x"
        }"#;
        let style_kebab: Style = serde_json::from_str(json_kebab).unwrap();
        assert_eq!(style_kebab.clip_path.as_deref(), Some("polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)"));
        assert_eq!(style_kebab.mask_image.as_deref(), Some("radial-gradient(circle, black, transparent)"));
        assert_eq!(style_kebab.mask_repeat, Some(BackgroundRepeat::RepeatX));
    }

    #[test]
    fn test_phase7_styles_deserialization() {
        let json_camel = r#"{
            "boxSizing": "border-box",
            "visibility": "hidden",
            "objectPosition": "50% 20%",
            "maskType": "luminance",
            "isolation": "isolate",
            "wordBreak": "break-all",
            "overflowWrap": "break-word"
        }"#;

        let style: Style = serde_json::from_str(json_camel).unwrap();
        assert_eq!(style.box_sizing, Some(BoxSizing::BorderBox));
        assert_eq!(style.visibility, Some(Visibility::Hidden));
        assert_eq!(style.object_position.as_deref(), Some("50% 20%"));
        assert_eq!(style.mask_type, Some(MaskType::Luminance));
        assert_eq!(style.isolation, Some(Isolation::Isolate));
        assert_eq!(style.word_break, Some(WordBreak::BreakAll));
        assert_eq!(style.overflow_wrap, Some(OverflowWrap::BreakWord));

        // Test kebab-case aliases
        let json_kebab = r#"{
            "box-sizing": "content-box",
            "visibility": "visible",
            "object-position": "center top",
            "mask-type": "alpha",
            "isolation": "auto",
            "word-break": "break-word",
            "overflow-wrap": "anywhere"
        }"#;

        let style_kebab: Style = serde_json::from_str(json_kebab).unwrap();
        assert_eq!(style_kebab.box_sizing, Some(BoxSizing::ContentBox));
        assert_eq!(style_kebab.visibility, Some(Visibility::Visible));
        assert_eq!(style_kebab.object_position.as_deref(), Some("center top"));
        assert_eq!(style_kebab.mask_type, Some(MaskType::Alpha));
        assert_eq!(style_kebab.isolation, Some(Isolation::Auto));
        assert_eq!(style_kebab.word_break, Some(WordBreak::BreakWord));
        assert_eq!(style_kebab.overflow_wrap, Some(OverflowWrap::Anywhere));
    }

    #[test]
    fn test_phase8_styles_deserialization() {
        let json_camel = r#"{
            "order": 2,
            "overflowX": "hidden",
            "overflowY": "visible",
            "justifyItems": "center",
            "justifySelf": "end",
            "gridAutoColumns": "100px 1fr",
            "gridAutoRows": "minmax(50px, auto)",
            "gridAutoFlow": "row dense",
            "gridColumnStart": 1,
            "gridColumnEnd": "span 2",
            "gridRowStart": 2,
            "gridRowEnd": 4,
            "gridGap": "16px",
            "gridRowGap": "20px",
            "gridColumnGap": "12px",
            "gridTemplateAreas": "\"header header\" \"sidebar main\"",
            "gridArea": "sidebar"
        }"#;

        let style: Style = serde_json::from_str(json_camel).unwrap();
        assert_eq!(style.order, Some(2));
        assert_eq!(style.overflow_x, Some(Overflow::Hidden));
        assert_eq!(style.overflow_y, Some(Overflow::Visible));
        assert_eq!(style.justify_items, Some(AlignItems::Center));
        assert_eq!(style.justify_self, Some(AlignSelf::FlexEnd));
        assert_eq!(style.grid_auto_columns.as_deref(), Some("100px 1fr"));
        assert_eq!(style.grid_auto_rows.as_deref(), Some("minmax(50px, auto)"));
        assert_eq!(style.grid_auto_flow, Some(GridAutoFlow::RowDense));
        assert_eq!(style.grid_column_start, Some(GridPlacementValue::Index(1)));
        assert_eq!(style.grid_column_end, Some(GridPlacementValue::Custom("span 2".to_string())));
        assert_eq!(style.grid_row_start, Some(GridPlacementValue::Index(2)));
        assert_eq!(style.grid_row_end, Some(GridPlacementValue::Index(4)));
        assert_eq!(style.grid_gap, Some(LengthPercentage::Points(16.0)));
        assert_eq!(style.grid_row_gap, Some(LengthPercentage::Points(20.0)));
        assert_eq!(style.grid_column_gap, Some(LengthPercentage::Points(12.0)));
        assert_eq!(style.grid_area.as_deref(), Some("sidebar"));

        let rows = style.grid_template_areas.as_ref().unwrap().to_rows();
        assert_eq!(rows, vec!["header header", "sidebar main"]);

        // Test kebab-case aliases
        let json_kebab = r#"{
            "overflow-x": "scroll",
            "overflow-y": "clip",
            "justify-items": "start",
            "justify-self": "stretch",
            "grid-auto-flow": "column-dense",
            "grid-column-start": "span 3",
            "grid-row-end": 5,
            "grid-gap": "24px",
            "grid-row-gap": "8px",
            "grid-column-gap": "10px",
            "grid-template-areas": ["head head", "nav body"],
            "grid-area": "head"
        }"#;

        let style_kebab: Style = serde_json::from_str(json_kebab).unwrap();
        assert_eq!(style_kebab.overflow_x, Some(Overflow::Scroll));
        assert_eq!(style_kebab.overflow_y, Some(Overflow::Clip));
        assert_eq!(style_kebab.justify_items, Some(AlignItems::FlexStart));
        assert_eq!(style_kebab.justify_self, Some(AlignSelf::Stretch));
        assert_eq!(style_kebab.grid_auto_flow, Some(GridAutoFlow::ColumnDense));
        assert_eq!(style_kebab.grid_column_start, Some(GridPlacementValue::Custom("span 3".to_string())));
        assert_eq!(style_kebab.grid_row_end, Some(GridPlacementValue::Index(5)));
        assert_eq!(style_kebab.grid_gap, Some(LengthPercentage::Points(24.0)));
        assert_eq!(style_kebab.grid_row_gap, Some(LengthPercentage::Points(8.0)));
        assert_eq!(style_kebab.grid_column_gap, Some(LengthPercentage::Points(10.0)));
        assert_eq!(style_kebab.grid_area.as_deref(), Some("head"));
        assert_eq!(style_kebab.grid_template_areas.as_ref().unwrap().to_rows(), vec!["head head", "nav body"]);
    }

    #[test]
    fn ua_text_defaults_match_the_browser_sheet() {
        let cases = [
            ("h1", 2.0, 700),
            ("h2", 1.5, 700),
            ("h3", 1.17, 700),
            ("h4", 1.0, 700),
            ("h5", 0.83, 700),
            ("h6", 0.67, 700),
        ];
        for (tag, ratio, weight) in cases {
            assert_eq!(ua_font_size_for_tag(tag, 16.0), Some(16.0 * ratio));
            assert_eq!(default_font_weight_for_tag(tag), weight);
        }

        for tag in ["p", "text", "div", "span", "li"] {
            assert_eq!(ua_font_size_for_tag(tag, 20.0), None);
            assert_eq!(default_font_weight_for_tag(tag), 400);
        }

        assert_eq!(ua_font_size_for_tag("th", 20.0), None);
        assert_eq!(default_font_weight_for_tag("th"), 700);
        assert_eq!(ua_text_defaults("th").text_align, Some(TextAlign::Center));
        assert_eq!(ua_text_defaults("caption").text_align, Some(TextAlign::Center));
        assert_eq!(ua_text_defaults("em").font_style, Some(FontStyle::Italic));

        assert_eq!(default_font_size_for_tag("h1"), 32.0);
        assert_eq!(default_font_size_for_tag("p"), 16.0);
    }

    #[test]
    fn test_animation_iteration_count_accepts_string_and_number() {
        let numeric: Style =
            serde_json::from_str(r#"{ "animationIterationCount": 3 }"#).unwrap();
        assert_eq!(numeric.animation_iteration_count.as_deref(), Some("3"));

        let fractional: Style =
            serde_json::from_str(r#"{ "animationIterationCount": 2.5 }"#).unwrap();
        assert_eq!(fractional.animation_iteration_count.as_deref(), Some("2.5"));

        let textual: Style =
            serde_json::from_str(r#"{ "animationIterationCount": "infinite" }"#).unwrap();
        assert_eq!(textual.animation_iteration_count.as_deref(), Some("infinite"));
    }
}



