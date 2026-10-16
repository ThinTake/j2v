use serde::{Deserialize, Serialize};
use crate::values::{BoxEdges, Color, LengthPercentage, LengthPercentageAuto};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
    #[serde(default)]
    pub flex: Option<serde_json::Value>,

    // --- Grid Layout ---
    pub grid_template_columns: Option<String>,
    pub grid_template_rows: Option<String>,
    pub grid_column: Option<String>,
    pub grid_row: Option<String>,

    // --- Box Dimensions ---
    pub width: Option<LengthPercentageAuto>,
    pub height: Option<LengthPercentageAuto>,
    pub min_width: Option<LengthPercentageAuto>,
    pub min_height: Option<LengthPercentageAuto>,
    pub max_width: Option<LengthPercentageAuto>,
    pub max_height: Option<LengthPercentageAuto>,
    pub aspect_ratio: Option<f32>,

    // --- Spacing ---
    pub padding: Option<BoxEdges>,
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
    #[serde(default)]
    pub x: Option<LengthPercentageAuto>,
    #[serde(default)]
    pub y: Option<LengthPercentageAuto>,
    pub z_index: Option<i32>,

    // --- Typography ---
    pub color: Option<Color>,
    pub font_size: Option<LengthPercentage>,
    pub font_family: Option<String>,
    pub font_weight: Option<FontWeight>,
    pub font_style: Option<FontStyle>,
    pub line_height: Option<f32>,
    pub letter_spacing: Option<f32>,
    pub text_align: Option<TextAlign>,
    pub direction: Option<Direction>,
    pub text_decoration: Option<TextDecoration>,

    // --- Visual Decoration ---
    pub background_color: Option<Color>,
    pub background: Option<String>,
    pub border_radius: Option<LengthPercentage>,
    pub border_top_left_radius: Option<LengthPercentage>,
    pub border_top_right_radius: Option<LengthPercentage>,
    pub border_bottom_left_radius: Option<LengthPercentage>,
    pub border_bottom_right_radius: Option<LengthPercentage>,
    pub border_width: Option<f32>,
    pub border_color: Option<Color>,
    pub box_shadow: Option<String>,
    pub opacity: Option<f32>,
    pub overflow: Option<Overflow>,

    // --- Phase 5: Borders & Blueprint Strokes ---
    pub border: Option<String>,
    pub border_style: Option<BorderStyle>,
    pub border_top: Option<String>,
    pub border_right: Option<String>,
    pub border_bottom: Option<String>,
    pub border_left: Option<String>,
    pub border_top_width: Option<f32>,
    pub border_right_width: Option<f32>,
    pub border_bottom_width: Option<f32>,
    pub border_left_width: Option<f32>,
    pub border_top_color: Option<Color>,
    pub border_right_color: Option<Color>,
    pub border_bottom_color: Option<Color>,
    pub border_left_color: Option<Color>,
    pub border_top_style: Option<BorderStyle>,
    pub border_right_style: Option<BorderStyle>,
    pub border_bottom_style: Option<BorderStyle>,
    pub border_left_style: Option<BorderStyle>,

    // --- Phase 5: Outlines ---
    pub outline: Option<String>,
    pub outline_width: Option<f32>,
    pub outline_color: Option<Color>,
    pub outline_style: Option<BorderStyle>,
    pub outline_offset: Option<f32>,

    // --- Transforms & Asset Display ---
    pub transform: Option<String>,
    pub object_fit: Option<ObjectFit>,

    // --- Phase 1: Cinematic Visual FX ---
    pub backdrop_filter: Option<String>,
    pub background_clip: Option<BackgroundClip>,
    pub filter: Option<String>,
    pub mix_blend_mode: Option<MixBlendMode>,

    // --- Phase 2: Kinetic Typography & Subtitles ---
    #[serde(alias = "-webkit-text-stroke", alias = "webkitTextStroke")]
    pub text_stroke: Option<String>,
    pub text_stroke_width: Option<f32>,
    pub text_stroke_color: Option<Color>,
    pub text_shadow: Option<String>,
    pub font_variant_numeric: Option<FontVariantNumeric>,
    pub font_feature_settings: Option<String>,
    pub text_transform: Option<TextTransform>,
    pub white_space: Option<WhiteSpace>,
    pub text_wrap: Option<TextWrap>,
    pub text_overflow: Option<TextOverflow>,
    pub line_clamp: Option<usize>,
    pub max_lines: Option<usize>,
    pub word_spacing: Option<f32>,
    pub text_decoration_style: Option<TextDecorationStyle>,
    pub text_decoration_color: Option<Color>,
    pub text_decoration_thickness: Option<f32>,
    pub baseline_shift: Option<f32>,

    // --- Tables (HTML <table> presentation properties) ---
    pub vertical_align: Option<VerticalAlign>,
    pub border_collapse: Option<BorderCollapse>,
    pub border_spacing: Option<LengthPercentage>,
    pub table_layout: Option<TableLayout>,
    pub caption_side: Option<CaptionSide>,

    // --- Phase 3: Transform Pivots & 3D Depth ---
    pub transform_origin: Option<String>,
    pub perspective: Option<Perspective>,
    pub perspective_origin: Option<String>,
    pub backface_visibility: Option<BackfaceVisibility>,
    pub transform_style: Option<TransformStyle>,

    // --- Phase 4: Background Textures & Patterns ---
    pub background_image: Option<String>,
    pub background_size: Option<String>,
    pub background_position: Option<String>,
    pub background_repeat: Option<BackgroundRepeat>,
    pub background_blend_mode: Option<MixBlendMode>,

    // --- Phase 6: Vector Clipping & Advanced Masking ---
    #[serde(alias = "clip-path")]
    pub clip_path: Option<String>,
    pub mask: Option<String>,
    #[serde(alias = "mask-image")]
    pub mask_image: Option<String>,
    #[serde(alias = "mask-size")]
    pub mask_size: Option<String>,
    #[serde(alias = "mask-position")]
    pub mask_position: Option<String>,
    #[serde(alias = "mask-repeat")]
    pub mask_repeat: Option<BackgroundRepeat>,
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
}



