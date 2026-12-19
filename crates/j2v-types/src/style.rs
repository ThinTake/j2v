use serde::{Deserialize, Serialize};
use crate::values::{parse_length_token, BoxEdges, Color, LengthPercentage, LengthPercentageAuto};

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

pub fn deserialize_i32_opt<'de, D>(deserializer: D) -> Result<Option<i32>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => {
            if let Some(i) = n.as_i64() {
                i32::try_from(i)
                    .map(Some)
                    .map_err(|_| D::Error::custom("integer out of range"))
            } else if let Some(f) = n.as_f64().filter(|f| f.is_finite()) {
                Ok(Some(f.round() as i32))
            } else {
                Err(D::Error::custom("expected finite integer or numeric value"))
            }
        }
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty()
                || trimmed.starts_with("${")
                || (trimmed.starts_with('$') && trimmed.len() > 1)
            {
                Ok(None)
            } else if let Ok(i) = trimmed.parse::<i32>() {
                Ok(Some(i))
            } else if let Ok(f) = trimmed.parse::<f64>() {
                if f.is_finite() {
                    Ok(Some(f.round() as i32))
                } else {
                    Err(D::Error::custom("expected finite integer"))
                }
            } else {
                Err(D::Error::custom(format!("invalid integer '{trimmed}'")))
            }
        }
        _ => Err(D::Error::custom("expected integer or numeric string")),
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

/// CSS `aspect-ratio` value: `auto`, a ratio (`16 / 9`, `2`), or
/// `auto` combined with a preferred ratio (`auto 16 / 9`). Zero
/// components are preserved (`16 / 0`, `0 / 0` are valid per WPT);
/// negative components are rejected.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AspectRatio {
    Auto,
    Ratio(f32, f32),
    AutoRatio(f32, f32),
}

impl AspectRatio {
    /// Parses the CSS grammar (`auto`, `<ratio>`, `auto <ratio>`, with
    /// `auto` allowed before or after a single-number ratio).
    pub fn parse_css(s: &str) -> Option<Self> {
        Self::parse_inner(s, '/')
    }

    fn parse_inner(s: &str, sep: char) -> Option<Self> {
        let lowered = s.trim().to_ascii_lowercase();
        if lowered.is_empty() {
            return None;
        }
        let mut auto = false;
        let mut rest_tokens: Vec<&str> = Vec::new();
        for tok in lowered.split_whitespace() {
            if tok == "auto" {
                if auto {
                    return None;
                }
                auto = true;
            } else {
                rest_tokens.push(tok);
            }
        }
        if rest_tokens.is_empty() {
            return if auto { Some(Self::Auto) } else { None };
        }
        let rest = rest_tokens.join(" ");
        // Each side of `/` must be a single number token (`16 9` is
        // invalid, not the number `169`).
        if let Some((a, b)) = rest.split_once(sep) {
            if a.trim().contains(char::is_whitespace) || b.trim().contains(char::is_whitespace) {
                return None;
            }
        } else if rest_tokens.len() != 1 {
            return None;
        }
        let parse_num = |t: &str| -> Option<f32> {
            let v: f32 = t.trim().parse().ok()?;
            if v.is_finite() && v >= 0.0 {
                Some(v)
            } else {
                None
            }
        };
        let (w, h) = if let Some((a, b)) = rest.split_once(sep) {
            (parse_num(a)?, parse_num(b)?)
        } else {
            (parse_num(&rest)?, 1.0)
        };
        Some(if auto {
            Self::AutoRatio(w, h)
        } else {
            Self::Ratio(w, h)
        })
    }

    /// Numeric `w / h` when it is a usable finite layout ratio.
    pub fn ratio_value(&self) -> Option<f32> {
        match *self {
            Self::Auto => None,
            Self::Ratio(w, h) | Self::AutoRatio(w, h) => {
                if h > 0.0 && w >= 0.0 {
                    let v = w / h;
                    if v.is_finite() {
                        Some(v)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
        }
    }

    pub fn has_auto(&self) -> bool {
        matches!(self, Self::Auto | Self::AutoRatio(..))
    }
}

impl Serialize for AspectRatio {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match *self {
            AspectRatio::Auto => serializer.serialize_str("auto"),
            AspectRatio::Ratio(w, h) if h == 1.0 => serializer.serialize_f32(w),
            AspectRatio::Ratio(w, h) => serializer.serialize_str(&format!("{w} / {h}")),
            AspectRatio::AutoRatio(w, h) => serializer.serialize_str(&format!("auto {w} / {h}")),
        }
    }
}

pub fn deserialize_aspect_ratio_opt<'de, D>(deserializer: D) -> Result<Option<AspectRatio>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de::Error;
    let v: Option<serde_json::Value> = serde::Deserialize::deserialize(deserializer)?;
    match v {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::Number(n)) => {
            let v = n.as_f64().ok_or_else(|| D::Error::custom("invalid aspect ratio number"))? as f32;
            if !v.is_finite() || v < 0.0 {
                return Err(D::Error::custom("aspect ratio must be non-negative"));
            }
            Ok(Some(AspectRatio::Ratio(v, 1.0)))
        }
        Some(serde_json::Value::String(s)) => {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            // JSON strings also accept the legacy `16:9` separator.
            AspectRatio::parse_css(trimmed)
                .or_else(|| AspectRatio::parse_inner(trimmed, ':'))
                .map(Some)
                .ok_or_else(|| D::Error::custom("invalid aspect ratio string"))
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
    /// HTML Phase 2: `monospace` for `code`/`kbd`/`samp`/`pre`.
    pub font_family: Option<&'static str>,
    /// HTML Phase 2: underline for `u`/`ins`/`a`/`abbr[title]`,
    /// line-through for `s`/`del`.
    pub text_decoration_line: Option<TextDecorationLine>,
    /// HTML Phase 2: `dotted` for `abbr[title]`.
    pub text_decoration_style: Option<TextDecorationStyle>,
    /// HTML Phase 2: `#000000` for `mark`, `#0000ee` for `a`.
    pub color: Option<Color>,
    /// HTML Phase 2: `#ffff00` for `mark`.
    pub background_color: Option<Color>,
    /// HTML Phase 2: baseline shift in `em` (`-0.33` for `sub`,
    /// `+0.33` for `sup`); resolved against the node's own computed
    /// font size by the computed-style pass.
    pub baseline_shift_em: Option<f32>,
}

/// Browser UA stylesheet for text tags, restricted to the properties j2v
/// supports. Heading sizes are parent-relative `em` values, exactly like the
/// HTML rendering spec; `p`/`div`/`span`/`text`/`li` inherit everything.
pub fn ua_text_defaults(tag: &str) -> UaTextDefaults {
    let underline = TextDecorationLine {
        bits: TextDecorationLine::UNDERLINE,
    };
    let line_through = TextDecorationLine {
        bits: TextDecorationLine::LINE_THROUGH,
    };
    // (font_size, font_weight, font_style, text_align, font_family,
    //  text_decoration_line, text_decoration_style, color,
    //  background_color, baseline_shift_em)
    let (font_size, font_weight, font_style, text_align, font_family, line, line_style, color, background_color, baseline_shift_em) =
        match tag.to_ascii_lowercase().as_str() {
            "h1" => (UaFontSize::Em(2.0), Some(700), None, None, None, None, None, None, None, None),
            "h2" => (UaFontSize::Em(1.5), Some(700), None, None, None, None, None, None, None, None),
            "h3" => (UaFontSize::Em(1.17), Some(700), None, None, None, None, None, None, None, None),
            "h4" => (UaFontSize::Em(1.0), Some(700), None, None, None, None, None, None, None, None),
            "h5" => (UaFontSize::Em(0.83), Some(700), None, None, None, None, None, None, None, None),
            "h6" => (UaFontSize::Em(0.67), Some(700), None, None, None, None, None, None, None, None),
            "th" => (UaFontSize::Inherit, Some(700), None, Some(TextAlign::Center), None, None, None, None, None, None),
            "caption" => (UaFontSize::Inherit, None, None, Some(TextAlign::Center), None, None, None, None, None, None),
            "strong" | "b" => (UaFontSize::Inherit, Some(700), None, None, None, None, None, None, None, None),
            "em" | "i" | "address" | "cite" | "dfn" | "var" => {
                (UaFontSize::Inherit, None, Some(FontStyle::Italic), None, None, None, None, None, None, None)
            }
            "code" | "kbd" | "samp" | "pre" => {
                (UaFontSize::Inherit, None, None, None, Some("monospace"), None, None, None, None, None)
            }
            "u" | "ins" => (UaFontSize::Inherit, None, None, None, None, Some(underline), None, None, None, None),
            "s" | "del" => (UaFontSize::Inherit, None, None, None, None, Some(line_through), None, None, None, None),
            "mark" => (
                UaFontSize::Inherit,
                None,
                None,
                None,
                None,
                None,
                None,
                Some(Color::BLACK),
                Some(Color::new(1.0, 1.0, 0.0, 1.0)),
                None,
            ),
            "a" => (
                UaFontSize::Inherit,
                None,
                None,
                None,
                None,
                Some(underline),
                None,
                Some(Color::new(0.0, 0.0, 238.0 / 255.0, 1.0)),
                None,
                None,
            ),
            "small" => (UaFontSize::Em(0.833), None, None, None, None, None, None, None, None, None),
            "sub" => (UaFontSize::Em(0.833), None, None, None, None, None, None, None, None, Some(-0.33)),
            "sup" => (UaFontSize::Em(0.833), None, None, None, None, None, None, None, None, Some(0.33)),
            _ => (UaFontSize::Inherit, None, None, None, None, None, None, None, None, None),
        };
    UaTextDefaults {
        font_size,
        font_weight,
        font_style,
        text_align,
        font_family,
        text_decoration_line: line,
        text_decoration_style: line_style,
        color,
        background_color,
        baseline_shift_em,
    }
}

/// [`ua_text_defaults`] plus the attribute-conditional declarations:
/// `<abbr title>` gets a dotted underline (HTML Phase 2).
pub fn ua_text_defaults_for_node(tag: &str, abbr_has_title: bool) -> UaTextDefaults {
    let mut ua = ua_text_defaults(tag);
    if abbr_has_title && tag.eq_ignore_ascii_case("abbr") {
        ua.text_decoration_line = Some(TextDecorationLine {
            bits: TextDecorationLine::UNDERLINE,
        });
        ua.text_decoration_style = Some(TextDecorationStyle::Dotted);
    }
    ua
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

/// CSS-wide keywords (CSS Cascade 5): valid as the sole value of any
/// property, including the `all` shorthand. Stored in
/// [`Style::css_keywords`] keyed by normalized property name (`"all"` for
/// the shorthand) instead of bloating every typed `Style` field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CssWideKeyword {
    Initial,
    Inherit,
    Unset,
    Revert,
    RevertLayer,
}

impl CssWideKeyword {
    pub fn as_str(self) -> &'static str {
        match self {
            CssWideKeyword::Initial => "initial",
            CssWideKeyword::Inherit => "inherit",
            CssWideKeyword::Unset => "unset",
            CssWideKeyword::Revert => "revert",
            CssWideKeyword::RevertLayer => "revert-layer",
        }
    }
}

/// A custom property registered via `@property` (CSS Properties & Values 1):
/// its `syntax` grammar, inheritance behavior, and initial value are known to
/// the cascade instead of the property being an untyped token stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisteredCustomProperty {
    /// e.g. `"--card-bg"`.
    pub name: String,
    /// e.g. `"<color>"`, `"<length>"`, `"*"` (unquoted syntax string).
    pub syntax: String,
    /// Whether the property inherits (required by the `@property` syntax).
    pub inherits: bool,
    /// Required unless `syntax == "*"`; seeded where the-property would
    /// otherwise have no value (root for inheriting properties, every
    /// element for non-inheriting ones).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_value: Option<String>,
}

impl RegisteredCustomProperty {
    /// Basic syntax validation for the common grammar components
    /// (`<color>`, `<length>`, `<percentage>`, `<number>`, `<integer>`,
    /// `<angle>`). `|` alternatives any-match; unknown components and
    /// `var()`-containing values are accepted (undecidable here).
    pub fn is_valid_value(&self, value: &str) -> bool {
        let v = value.trim();
        let syntax = self.syntax.trim();
        if syntax == "*" || syntax.is_empty() {
            return true;
        }
        if v.is_empty() {
            return false;
        }
        if v.contains("var(") {
            return true;
        }
        syntax.split('|').any(|alt| {
            let alt = alt.trim().trim_end_matches(['+', '#']).trim();
            let numeric_prefix = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '%').parse::<f32>().is_ok();
            match alt {
                "*" => true,
                "<color>" => Color::parse(v).is_some(),
                "<length>" => match parse_length_token(v) {
                    Ok(LengthPercentage::Percent(_)) => false,
                    Ok(_) => true,
                    Err(_) => false,
                },
                "<percentage>" => {
                    v.ends_with('%') && numeric_prefix(v)
                        || matches!(parse_length_token(v), Ok(LengthPercentage::Percent(_) | LengthPercentage::Calc(_)))
                }
                "<length-percentage>" => parse_length_token(v).is_ok(),
                "<number>" => v.parse::<f32>().is_ok(),
                "<integer>" => v.parse::<i64>().is_ok()
                    || v.parse::<f32>().is_ok_and(|n| n.fract() == 0.0 && n.is_finite()),
                "<angle>" => ["deg", "rad", "grad", "turn"].iter().any(|u| {
                    v.to_ascii_lowercase().ends_with(u) && numeric_prefix(v)
                }),
                "<time>" => ["ms", "s"].iter().any(|u| {
                    v.to_ascii_lowercase().ends_with(u) && numeric_prefix(v)
                }),
                _ => true,
            }
        })
    }
}

/// Parses a sole CSS-wide keyword value (case-insensitive, optional
/// trailing `!important`). Returns `None` for any other value.
pub fn parse_css_wide_keyword(value: &str) -> Option<CssWideKeyword> {
    let trimmed = value.trim();
    let trimmed = trimmed
        .strip_suffix("!important")
        .map(|s| s.trim_end())
        .unwrap_or(trimmed);
    // `initial !important`: suffix strip above handled the common form;
    // also accept whitespace before the bang.
    let trimmed = trimmed.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "initial" => Some(CssWideKeyword::Initial),
        "inherit" => Some(CssWideKeyword::Inherit),
        "unset" => Some(CssWideKeyword::Unset),
        "revert" => Some(CssWideKeyword::Revert),
        "revert-layer" => Some(CssWideKeyword::RevertLayer),
        _ => None,
    }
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
    #[serde(default, deserialize_with = "deserialize_i32_opt", skip_serializing_if = "Option::is_none")]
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
    pub aspect_ratio: Option<AspectRatio>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "box-sizing")]
    pub box_sizing: Option<BoxSizing>,
    /// `@container` query axis this element establishes:
    /// `normal | inline-size | size` (stored lowercase).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_type: Option<String>,
    /// Named container (`container-name: sidebar`); `none`/unset = unnamed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub container_name: Option<String>,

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
    #[serde(default, deserialize_with = "deserialize_i32_opt", skip_serializing_if = "Option::is_none")]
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
    /// Generated content (`content: "★ "`, `attr(data-label)`, …). Only
    /// consumed for `::before`/`::after` synthesis in `j2v-css`; cleared on
    /// the synthesized node (its text moves to `Node.content`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,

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
    /// Vertical (`/`-separated, or second longhand token) corner radii.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_left_radius_y: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_top_right_radius_y: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_left_radius_y: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_bottom_right_radius_y: Option<LengthPercentage>,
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
    // --- Phase 5: Individual Transforms & CSS Motion Path ---
    /// CSS Transforms 2 `translate` (`none | <lp> [<lp> [<length>]]`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate: Option<String>,
    /// CSS Transforms 2 `scale` (`none | <number-percentage>{1,3}`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<String>,
    /// CSS Transforms 2 `rotate` (`none | <angle> | [x|y|z|<number>{3}] <angle>`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<String>,
    /// CSS Transforms 1 `transform-box` reference-box keyword.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "transform-box")]
    pub transform_box: Option<String>,
    /// CSS Motion Path `offset` shorthand, as authored (longhands expand
    /// alongside it in `apply_declaration`/`expand_style_shorthands`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "offset-path")]
    pub offset_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "offset-distance")]
    pub offset_distance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "offset-rotate")]
    pub offset_rotate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "offset-anchor")]
    pub offset_anchor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "offset-position")]
    pub offset_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_fit: Option<ObjectFit>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "object-position")]
    pub object_position: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "image-rendering")]
    pub image_rendering: Option<ImageRendering>,

    // --- Phase 1: Cinematic Visual FX ---
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backdrop_filter: Option<String>,
    /// Canonical CSS `background-clip` list (comma-separated layers, each
    /// layer a `<box>` or `<box> text`). Single keywords keep the historic
    /// JSON string form (`"border-box"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_clip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mix_blend_mode: Option<MixBlendMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub isolation: Option<Isolation>,

    // --- Phase 2: Kinetic Typography & Subtitles ---
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "-webkit-text-stroke", alias = "webkitTextStroke")]
    pub text_stroke: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "-webkit-text-stroke-width", alias = "webkitTextStrokeWidth")]
    pub text_stroke_width: Option<LengthPercentage>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "-webkit-text-stroke-color", alias = "webkitTextStrokeColor")]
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

    // --- Phase 6: Visual typography, variable fonts & text decoration ---
    /// `font-stretch` (CSS Fonts 4 alias `font-width` shares this field
    /// after `expand_style_shorthands` merges `font_width` into it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_stretch: Option<FontStretch>,
    /// `font-width` alias field (JSON `fontWidth`); merged into
    /// `font_stretch` by `expand_style_shorthands`.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "font-width")]
    pub font_width: Option<FontStretch>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "font-kerning")]
    pub font_kerning: Option<FontKerning>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "font-variant-caps")]
    pub font_variant_caps: Option<FontVariantCaps>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "font-variant-ligatures")]
    pub font_variant_ligatures: Option<FontVariantLigatures>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "font-variation-settings")]
    pub font_variation_settings: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-indent")]
    pub text_indent: Option<TextIndent>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-align-last")]
    pub text_align_last: Option<TextAlignLast>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "tab-size")]
    pub tab_size: Option<TabSize>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-decoration-line")]
    pub text_decoration_line: Option<TextDecorationLine>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-underline-offset")]
    pub text_underline_offset: Option<TextUnderlineOffset>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-underline-position")]
    pub text_underline_position: Option<TextUnderlinePosition>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-decoration-skip-ink")]
    pub text_decoration_skip_ink: Option<TextDecorationSkipInk>,
    /// `text-wrap-mode` longhand (synced with `text_wrap`).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-wrap-mode")]
    pub text_wrap_mode: Option<TextWrapMode>,
    /// `text-wrap-style` longhand (synced with `text_wrap`).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "text-wrap-style")]
    pub text_wrap_style: Option<TextWrapStyle>,
    /// `white-space-collapse` longhand (synced with `white_space`).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "white-space-collapse")]
    pub white_space_collapse: Option<WhiteSpaceCollapse>,
    /// `-webkit-text-fill-color` (inherited; overrides text fill paint).
    #[serde(default, skip_serializing_if = "Option::is_none", rename = "WebkitTextFillColor", alias = "webkitTextFillColor", alias = "-webkit-text-fill-color")]
    pub webkit_text_fill_color: Option<Color>,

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
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "empty-cells")]
    pub empty_cells: Option<EmptyCells>,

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
    /// Canonical CSS `background-repeat` list (comma-separated layers; each
    /// layer a single keyword or two-value `<repeat-style>` pair).
    pub background_repeat: Option<String>,
    /// Canonical CSS `background-blend-mode` list (comma-separated keywords).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_blend_mode: Option<String>,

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
    /// Canonical CSS `mask-repeat` list (same shape as `background-repeat`).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-repeat")]
    pub mask_repeat: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-type")]
    pub mask_type: Option<MaskType>,

    // --- Phase 7: background origin/position longhands, border-image, masks ---
    /// Canonical CSS `background-origin` list (comma-separated per layer).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "background-origin")]
    pub background_origin: Option<String>,
    /// Per-layer `background-position-x` list (synced with `background_position`).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "background-position-x")]
    pub background_position_x: Option<String>,
    /// Per-layer `background-position-y` list (synced with `background_position`).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "background-position-y")]
    pub background_position_y: Option<String>,
    /// Canonical `border-image` shorthand (synthesized from the longhands).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "border-image")]
    pub border_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "border-image-source")]
    pub border_image_source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "border-image-slice")]
    pub border_image_slice: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "border-image-width")]
    pub border_image_width: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "border-image-outset")]
    pub border_image_outset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "border-image-repeat")]
    pub border_image_repeat: Option<String>,
    /// Canonical CSS `mask-clip` list (comma-separated per layer).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-clip")]
    pub mask_clip: Option<String>,
    /// Canonical CSS `mask-origin` list (comma-separated per layer).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-origin")]
    pub mask_origin: Option<String>,
    /// Canonical CSS `mask-mode` list (comma-separated per layer).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-mode")]
    pub mask_mode: Option<String>,
    /// Canonical CSS `mask-composite` list (comma-separated per layer).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "mask-composite")]
    pub mask_composite: Option<String>,

    // --- Phase 8: editorial lists, counters & multi-column layouts ---
    /// Canonical `list-style` shorthand (synthesized from the longhands).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "list-style")]
    pub list_style: Option<String>,
    /// `list-style-type`: keyword (lowercased), custom ident (case kept),
    /// quoted string, or `symbols(...)` — stored canonical.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "list-style-type")]
    pub list_style_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "list-style-position")]
    pub list_style_position: Option<ListStylePosition>,
    /// `list-style-image`: `none` or a single image value.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "list-style-image")]
    pub list_style_image: Option<String>,
    /// `counter-reset` / `counter-increment` / `counter-set` authored lists.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "counter-reset")]
    pub counter_reset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "counter-increment")]
    pub counter_increment: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "counter-set")]
    pub counter_set: Option<String>,
    /// Canonical `columns` shorthand (synthesized from the longhands).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "columns")]
    pub columns: Option<String>,
    /// `column-count`: `auto`, integer, or `calc(...)` (evaluated at
    /// computed-value time). Accepts JSON numbers as well as strings.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "column-count",
        deserialize_with = "deserialize_opt_string_or_number"
    )]
    pub column_count: Option<String>,
    /// `column-width`: `auto` or a non-negative length (no percentages).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "column-width")]
    pub column_width: Option<LengthPercentageAuto>,
    /// Canonical `column-rule` shorthand (synthesized from the longhands).
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "column-rule")]
    pub column_rule: Option<String>,
    /// `column-rule-width`: `thin`|`medium`|`thick` or a length string.
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "column-rule-width")]
    pub column_rule_width: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "column-rule-style")]
    pub column_rule_style: Option<BorderStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "column-rule-color")]
    pub column_rule_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "column-span")]
    pub column_span: Option<ColumnSpan>,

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
    #[serde(default, skip_serializing_if = "Option::is_none", alias = "animation-composition")]
    pub animation_composition: Option<String>,

    // --- Phase 3: CSS custom properties & deferred declarations ---
    /// Cascading CSS custom properties (`--token: value`).
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub custom_properties: std::collections::BTreeMap<String, String>,

    /// Deferred CSS declarations containing `var(--...)` or math functions
    /// (`calc()`, `min()`, `max()`, `clamp()`) resolved during `compute_node_styles`.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub raw_css_decls: std::collections::BTreeMap<String, String>,

    /// CSS-wide keyword declarations (`color: inherit`, `all: unset`, …),
    /// keyed by normalized property name (`"all"` for the shorthand).
    /// Resolved (and cleared) in the computed-style pass; `revert` /
    /// `revert-layer` are additionally handled during stylesheet cascade.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub css_keywords: std::collections::BTreeMap<String, CssWideKeyword>,
}

#[macro_export]
macro_rules! for_each_style_field {
    ($macro:ident) => {
        $macro!(display);
        $macro!(flex_direction);
        $macro!(flex_wrap);
        $macro!(justify_content);
        $macro!(align_items);
        $macro!(align_self);
        $macro!(align_content);
        $macro!(flex_grow);
        $macro!(flex_shrink);
        $macro!(flex_basis);
        $macro!(flex);
        $macro!(order);
        $macro!(grid_template_columns);
        $macro!(grid_template_rows);
        $macro!(grid_column);
        $macro!(grid_row);
        $macro!(grid_column_start);
        $macro!(grid_column_end);
        $macro!(grid_row_start);
        $macro!(grid_row_end);
        $macro!(grid_auto_columns);
        $macro!(grid_auto_rows);
        $macro!(grid_auto_flow);
        $macro!(justify_items);
        $macro!(justify_self);
        $macro!(grid_template_areas);
        $macro!(grid_area);
        $macro!(width);
        $macro!(height);
        $macro!(min_width);
        $macro!(min_height);
        $macro!(max_width);
        $macro!(max_height);
        $macro!(aspect_ratio);
        $macro!(box_sizing);
        $macro!(container_type);
        $macro!(container_name);
        $macro!(padding);
        $macro!(padding_top);
        $macro!(padding_right);
        $macro!(padding_bottom);
        $macro!(padding_left);
        $macro!(margin);
        $macro!(margin_top);
        $macro!(margin_right);
        $macro!(margin_bottom);
        $macro!(margin_left);
        $macro!(gap);
        $macro!(row_gap);
        $macro!(column_gap);
        $macro!(grid_gap);
        $macro!(grid_row_gap);
        $macro!(grid_column_gap);
        $macro!(position);
        $macro!(top);
        $macro!(right);
        $macro!(bottom);
        $macro!(left);
        $macro!(x);
        $macro!(y);
        $macro!(z_index);
        $macro!(visibility);
        $macro!(color);
        $macro!(font_size);
        $macro!(font_family);
        $macro!(font_weight);
        $macro!(font_style);
        $macro!(line_height);
        $macro!(letter_spacing);
        $macro!(text_align);
        $macro!(direction);
        $macro!(text_decoration);
        $macro!(content);
        $macro!(background_color);
        $macro!(background);
        $macro!(border_radius);
        $macro!(border_top_left_radius);
        $macro!(border_top_right_radius);
        $macro!(border_bottom_left_radius);
        $macro!(border_bottom_right_radius);
        $macro!(border_top_left_radius_y);
        $macro!(border_top_right_radius_y);
        $macro!(border_bottom_left_radius_y);
        $macro!(border_bottom_right_radius_y);
        $macro!(border_width);
        $macro!(border_color);
        $macro!(box_shadow);
        $macro!(opacity);
        $macro!(overflow);
        $macro!(overflow_x);
        $macro!(overflow_y);
        $macro!(border);
        $macro!(border_style);
        $macro!(border_top);
        $macro!(border_right);
        $macro!(border_bottom);
        $macro!(border_left);
        $macro!(border_top_width);
        $macro!(border_right_width);
        $macro!(border_bottom_width);
        $macro!(border_left_width);
        $macro!(border_top_color);
        $macro!(border_right_color);
        $macro!(border_bottom_color);
        $macro!(border_left_color);
        $macro!(border_top_style);
        $macro!(border_right_style);
        $macro!(border_bottom_style);
        $macro!(border_left_style);
        $macro!(outline);
        $macro!(outline_width);
        $macro!(outline_color);
        $macro!(outline_style);
        $macro!(outline_offset);
        $macro!(transform);
        $macro!(translate);
        $macro!(scale);
        $macro!(rotate);
        $macro!(transform_box);
        $macro!(offset);
        $macro!(offset_path);
        $macro!(offset_distance);
        $macro!(offset_rotate);
        $macro!(offset_anchor);
        $macro!(offset_position);
        $macro!(object_fit);
        $macro!(object_position);
        $macro!(image_rendering);
        $macro!(backdrop_filter);
        $macro!(background_clip);
        $macro!(filter);
        $macro!(mix_blend_mode);
        $macro!(isolation);
        $macro!(text_stroke);
        $macro!(text_stroke_width);
        $macro!(text_stroke_color);
        $macro!(text_shadow);
        $macro!(font_variant_numeric);
        $macro!(font_feature_settings);
        $macro!(text_transform);
        $macro!(white_space);
        $macro!(text_wrap);
        $macro!(text_overflow);
        $macro!(line_clamp);
        $macro!(max_lines);
        $macro!(word_spacing);
        $macro!(word_break);
        $macro!(overflow_wrap);
        $macro!(text_decoration_style);
        $macro!(text_decoration_color);
        $macro!(text_decoration_thickness);
        $macro!(baseline_shift);
        $macro!(font_stretch);
        $macro!(font_width);
        $macro!(font_kerning);
        $macro!(font_variant_caps);
        $macro!(font_variant_ligatures);
        $macro!(font_variation_settings);
        $macro!(text_indent);
        $macro!(text_align_last);
        $macro!(tab_size);
        $macro!(text_decoration_line);
        $macro!(text_underline_offset);
        $macro!(text_underline_position);
        $macro!(text_decoration_skip_ink);
        $macro!(text_wrap_mode);
        $macro!(text_wrap_style);
        $macro!(white_space_collapse);
        $macro!(webkit_text_fill_color);
        $macro!(vertical_align);
        $macro!(border_collapse);
        $macro!(border_spacing);
        $macro!(table_layout);
        $macro!(caption_side);
        $macro!(empty_cells);
        $macro!(transform_origin);
        $macro!(perspective);
        $macro!(perspective_origin);
        $macro!(backface_visibility);
        $macro!(transform_style);
        $macro!(background_image);
        $macro!(background_size);
        $macro!(background_position);
        $macro!(background_repeat);
        $macro!(background_blend_mode);
        $macro!(clip_path);
        $macro!(mask);
        $macro!(mask_image);
        $macro!(mask_size);
        $macro!(mask_position);
        $macro!(mask_repeat);
        $macro!(mask_type);
        $macro!(background_origin);
        $macro!(background_position_x);
        $macro!(background_position_y);
        $macro!(border_image);
        $macro!(border_image_source);
        $macro!(border_image_slice);
        $macro!(border_image_width);
        $macro!(border_image_outset);
        $macro!(border_image_repeat);
        $macro!(mask_clip);
        $macro!(mask_origin);
        $macro!(mask_mode);
        $macro!(mask_composite);
        $macro!(list_style);
        $macro!(list_style_type);
        $macro!(list_style_position);
        $macro!(list_style_image);
        $macro!(counter_reset);
        $macro!(counter_increment);
        $macro!(counter_set);
        $macro!(columns);
        $macro!(column_count);
        $macro!(column_width);
        $macro!(column_rule);
        $macro!(column_rule_width);
        $macro!(column_rule_style);
        $macro!(column_rule_color);
        $macro!(column_span);
        $macro!(animation);
        $macro!(animation_name);
        $macro!(animation_duration);
        $macro!(animation_timing_function);
        $macro!(animation_delay);
        $macro!(animation_iteration_count);
        $macro!(animation_direction);
        $macro!(animation_fill_mode);
        $macro!(animation_play_state);
        $macro!(animation_composition);
    };
}

/// Compile-time check that every `Style` field is listed in
/// `for_each_style_field!` above. Rust fails to compile if any field is
/// omitted from this destructure, so a new field cannot silently break
/// CSS merging without also updating both lists.
#[allow(dead_code)]
fn _assert_all_style_fields_listed(s: &Style) {
    let Style {
        display: _,
        flex_direction: _,
        flex_wrap: _,
        justify_content: _,
        align_items: _,
        align_self: _,
        align_content: _,
        flex_grow: _,
        flex_shrink: _,
        flex_basis: _,
        flex: _,
        order: _,
        grid_template_columns: _,
        grid_template_rows: _,
        grid_column: _,
        grid_row: _,
        grid_column_start: _,
        grid_column_end: _,
        grid_row_start: _,
        grid_row_end: _,
        grid_auto_columns: _,
        grid_auto_rows: _,
        grid_auto_flow: _,
        justify_items: _,
        justify_self: _,
        grid_template_areas: _,
        grid_area: _,
        width: _,
        height: _,
        min_width: _,
        min_height: _,
        max_width: _,
        max_height: _,
        aspect_ratio: _,
        box_sizing: _,
        container_type: _,
        container_name: _,
        padding: _,
        padding_top: _,
        padding_right: _,
        padding_bottom: _,
        padding_left: _,
        margin: _,
        margin_top: _,
        margin_right: _,
        margin_bottom: _,
        margin_left: _,
        gap: _,
        row_gap: _,
        column_gap: _,
        grid_gap: _,
        grid_row_gap: _,
        grid_column_gap: _,
        position: _,
        top: _,
        right: _,
        bottom: _,
        left: _,
        x: _,
        y: _,
        z_index: _,
        visibility: _,
        color: _,
        font_size: _,
        font_family: _,
        font_weight: _,
        font_style: _,
        line_height: _,
        letter_spacing: _,
        text_align: _,
        direction: _,
        text_decoration: _,
        content: _,
        background_color: _,
        background: _,
        border_radius: _,
        border_top_left_radius: _,
        border_top_right_radius: _,
        border_bottom_left_radius: _,
        border_bottom_right_radius: _,
        border_top_left_radius_y: _,
        border_top_right_radius_y: _,
        border_bottom_left_radius_y: _,
        border_bottom_right_radius_y: _,
        border_width: _,
        border_color: _,
        box_shadow: _,
        opacity: _,
        overflow: _,
        overflow_x: _,
        overflow_y: _,
        border: _,
        border_style: _,
        border_top: _,
        border_right: _,
        border_bottom: _,
        border_left: _,
        border_top_width: _,
        border_right_width: _,
        border_bottom_width: _,
        border_left_width: _,
        border_top_color: _,
        border_right_color: _,
        border_bottom_color: _,
        border_left_color: _,
        border_top_style: _,
        border_right_style: _,
        border_bottom_style: _,
        border_left_style: _,
        outline: _,
        outline_width: _,
        outline_color: _,
        outline_style: _,
        outline_offset: _,
        transform: _,
        translate: _,
        scale: _,
        rotate: _,
        transform_box: _,
        offset: _,
        offset_path: _,
        offset_distance: _,
        offset_rotate: _,
        offset_anchor: _,
        offset_position: _,
        object_fit: _,
        object_position: _,
        image_rendering: _,
        backdrop_filter: _,
        background_clip: _,
        filter: _,
        mix_blend_mode: _,
        isolation: _,
        text_stroke: _,
        text_stroke_width: _,
        text_stroke_color: _,
        text_shadow: _,
        font_variant_numeric: _,
        font_feature_settings: _,
        text_transform: _,
        white_space: _,
        text_wrap: _,
        text_overflow: _,
        line_clamp: _,
        max_lines: _,
        word_spacing: _,
        word_break: _,
        overflow_wrap: _,
        text_decoration_style: _,
        text_decoration_color: _,
        text_decoration_thickness: _,
        baseline_shift: _,
        font_stretch: _,
        font_width: _,
        font_kerning: _,
        font_variant_caps: _,
        font_variant_ligatures: _,
        font_variation_settings: _,
        text_indent: _,
        text_align_last: _,
        tab_size: _,
        text_decoration_line: _,
        text_underline_offset: _,
        text_underline_position: _,
        text_decoration_skip_ink: _,
        text_wrap_mode: _,
        text_wrap_style: _,
        white_space_collapse: _,
        webkit_text_fill_color: _,
        vertical_align: _,
        border_collapse: _,
        border_spacing: _,
        table_layout: _,
        caption_side: _,
        empty_cells: _,
        transform_origin: _,
        perspective: _,
        perspective_origin: _,
        backface_visibility: _,
        transform_style: _,
        background_image: _,
        background_size: _,
        background_position: _,
        background_repeat: _,
        background_blend_mode: _,
        clip_path: _,
        mask: _,
        mask_image: _,
        mask_size: _,
        mask_position: _,
        mask_repeat: _,
        mask_type: _,
        background_origin: _,
        background_position_x: _,
        background_position_y: _,
        border_image: _,
        border_image_source: _,
        border_image_slice: _,
        border_image_width: _,
        border_image_outset: _,
        border_image_repeat: _,
        mask_clip: _,
        mask_origin: _,
        mask_mode: _,
        mask_composite: _,
        list_style: _,
        list_style_type: _,
        list_style_position: _,
        list_style_image: _,
        counter_reset: _,
        counter_increment: _,
        counter_set: _,
        columns: _,
        column_count: _,
        column_width: _,
        column_rule: _,
        column_rule_width: _,
        column_rule_style: _,
        column_rule_color: _,
        column_span: _,
        animation: _,
        animation_name: _,
        animation_duration: _,
        animation_timing_function: _,
        animation_delay: _,
        animation_iteration_count: _,
        animation_direction: _,
        animation_fill_mode: _,
        animation_play_state: _,
        animation_composition: _,
        custom_properties: _,
        raw_css_decls: _,
        css_keywords: _
    } = s;
}

/// Normalized (lowercase, `-`/`_` stripped) serde keys of typed fields set
/// on `style`, excluding the map fields themselves. Used to arbitrate
/// typed-vs-deferred (`raw_css_decls`) conflicts in merge/fill.
fn typed_norm_keys(style: &Style) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    if let Ok(serde_json::Value::Object(map)) = serde_json::to_value(style) {
        for k in map.keys() {
            if k == "customProperties" || k == "rawCssDecls" || k == "cssKeywords" {
                continue;
            }
            out.insert(crate::style_string::norm_key(k));
        }
    }
    out
}

impl Style {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Clears the typed field whose normalized name matches `norm`
    /// (lowercase, `-`/`_` stripped), if any. Used when a CSS-wide keyword
    /// declaration supersedes a concrete value for the same property.
    pub fn clear_typed_for_norm(&mut self, norm: &str) {
        macro_rules! clear_if {
            ($field:ident) => {
                if norm == stringify!($field).replace('_', "") {
                    self.$field = None;
                }
            };
        }
        for_each_style_field!(clear_if);
        // `font-width` is an alias of the `font_stretch` field.
        if norm == "fontwidth" {
            self.font_stretch = None;
        }
        if norm == "fontstretch" {
            self.font_width = None;
        }
    }

    /// Clears every typed `Option` field (custom properties excluded).
    /// Used by `all: <css-wide-keyword>` capture.
    pub fn clear_all_typed_fields(&mut self) {
        macro_rules! clear_all {
            ($field:ident) => {
                self.$field = None;
            };
        }
        for_each_style_field!(clear_all);
    }

    /// Copies every typed `Option` field from `src`.
    /// Used for `all: revert-layer` rollback to a lower-layer snapshot.
    pub fn copy_all_typed_from(&mut self, src: &Style) {
        macro_rules! copy_all {
            ($field:ident) => {
                self.$field = src.$field.clone();
            };
        }
        for_each_style_field!(copy_all);
    }

    /// Copies the typed field whose normalized name matches `norm` from
    /// `src` (including `None`, which clears the destination field).
    /// Used for `revert-layer` rollback to a lower-layer snapshot.
    pub fn copy_typed_for_norm(&mut self, norm: &str, src: &Style) {
        macro_rules! copy_if {
            ($field:ident) => {
                if norm == stringify!($field).replace('_', "") {
                    self.$field = src.$field.clone();
                }
            };
        }
        for_each_style_field!(copy_if);
    }

    /// Overwrites every field in `self` where `other.<field>` is `Some`.
    pub fn merge_overlay(&mut self, other: &Style) {
        macro_rules! overlay_field {
            ($field:ident) => {
                if other.$field.is_some() {
                    self.$field = other.$field.clone();
                }
            };
        }
        for_each_style_field!(overlay_field);
        // Map fields are handled manually: `for_each_style_field!` covers the
        // `Option` fields, these two need per-key semantics (see below).
        for (k, v) in &other.custom_properties {
            self.custom_properties.insert(k.clone(), v.clone());
        }
        // A higher-priority typed field cleanly overrides a lower-priority
        // deferred decl for the same property (normalized key match).
        let other_typed = typed_norm_keys(other);
        if !other_typed.is_empty() {
            self.raw_css_decls
                .retain(|k, _| !other_typed.contains(&crate::style_string::norm_key(k)));
            // Same arbitration for CSS-wide keywords: a concrete value
            // from `other` supersedes a keyword held by `self`.
            self.css_keywords
                .retain(|k, _| !other_typed.contains(&crate::style_string::norm_key(k)));
        }
        // CSS-wide keywords from `other` supersede concrete values in
        // `self`. `all: <kw>` clears every typed field `other` does not
        // itself set (a typed field after `all` in the same block wins,
        // and the computed pass skips `all` for typed-present fields).
        let other_all = other
            .css_keywords
            .iter()
            .find(|(k, _)| crate::style_string::norm_key(k) == "all")
            .map(|(_, v)| *v);
        if let Some(all_kw) = other_all {
            macro_rules! clear_untyped_from_other {
                ($field:ident) => {
                    if other.$field.is_none() {
                        self.$field = None;
                    }
                };
            }
            for_each_style_field!(clear_untyped_from_other);
            self.raw_css_decls.clear();
            self.css_keywords.clear();
            self.css_keywords.insert("all".to_string(), all_kw);
        } else {
            for (k, v) in &other.css_keywords {
                let nk = crate::style_string::norm_key(k);
                self.clear_typed_for_norm(&nk);
                self.raw_css_decls
                    .retain(|ek, _| crate::style_string::norm_key(ek) != nk);
                self.css_keywords.retain(|ek, _| crate::style_string::norm_key(ek) != nk);
                self.css_keywords.insert(nk, *v);
            }
        }
        for (k, v) in &other.raw_css_decls {
            let nk = crate::style_string::norm_key(k);
            // A higher-priority deferred decl supersedes a lower-priority
            // typed value for the same property (mirrors typed-over-raw above).
            self.clear_typed_for_norm(&nk);
            self.raw_css_decls.retain(|ek, _| crate::style_string::norm_key(ek) != nk);
            self.css_keywords.retain(|ek, _| crate::style_string::norm_key(ek) != nk);
            self.raw_css_decls.insert(k.clone(), v.clone());
        }
    }

    /// Fills only `None` fields in `self` from `other` (existing values win).
    pub fn fill_missing(&mut self, other: &Style) {
        // An explicit CSS-wide keyword (or `all`, except for `direction`)
        // in `self` blocks fill-missing for that property: the keyword is
        // the higher-priority explicit value and resolves later.
        let self_all = self
            .css_keywords
            .keys()
            .any(|k| crate::style_string::norm_key(k) == "all");
        macro_rules! fill_field {
            ($field:ident) => {{
                let nk = stringify!($field).replace('_', "");
                let blocked = self.css_keywords.contains_key(&nk)
                    || (self_all && nk != "direction");
                if !blocked && self.$field.is_none() && other.$field.is_some() {
                    self.$field = other.$field.clone();
                }
            }};
        }
        for_each_style_field!(fill_field);
        for (k, v) in &other.custom_properties {
            self.custom_properties.entry(k.clone()).or_insert_with(|| v.clone());
        }
        // Only fill a deferred decl when `self` has neither the same raw decl
        // nor an already-set typed field for that (normalized) property.
        let self_typed = typed_norm_keys(self);
        for (k, v) in &other.raw_css_decls {
            let nk = crate::style_string::norm_key(k);
            if self_typed.contains(&nk) {
                continue;
            }
            if self.css_keywords.contains_key(&nk) || (self_all && nk != "direction") {
                continue;
            }
            if self.raw_css_decls.keys().any(|ek| crate::style_string::norm_key(ek) == nk) {
                continue;
            }
            self.raw_css_decls.insert(k.clone(), v.clone());
        }
        // Fill CSS-wide keywords only where `self` has no explicit value
        // (typed, raw, or keyword) for the property.
        let other_all = other
            .css_keywords
            .iter()
            .find(|(k, _)| crate::style_string::norm_key(k) == "all")
            .map(|(_, v)| *v);
        if let Some(all_kw) = other_all {
            macro_rules! fill_all_keyword {
                ($field:ident) => {{
                    let nk = stringify!($field).replace('_', "");
                    if nk != "direction"
                        && self.$field.is_none()
                        && !self.css_keywords.contains_key(&nk)
                        && !self
                            .raw_css_decls
                            .keys()
                            .any(|ek| crate::style_string::norm_key(ek) == nk)
                    {
                        self.css_keywords.insert(nk, all_kw);
                    }
                }};
            }
            for_each_style_field!(fill_all_keyword);
        } else {
            for (k, v) in &other.css_keywords {
                let nk = crate::style_string::norm_key(k);
                if self_typed.contains(&nk) || self.css_keywords.contains_key(&nk) {
                    continue;
                }
                if self_all && nk != "direction" {
                    continue;
                }
                if self.raw_css_decls.keys().any(|ek| crate::style_string::norm_key(ek) == nk) {
                    continue;
                }
                self.css_keywords.insert(nk, *v);
            }
        }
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

    /// `text-indent` resolved to px (`Percent` needs a containing width and
    /// stays unresolved here; callers with a width use `to_points`).
    #[inline]
    pub fn text_indent_px(&self) -> Option<f32> {
        self.text_indent.as_ref().map(|t| t.length.to_px())
    }

    /// Non-`auto` `text-underline-offset` in px (percentages of font size).
    #[inline]
    pub fn text_underline_offset_px(&self, font_size: f32) -> Option<f32> {
        match &self.text_underline_offset {
            Some(TextUnderlineOffset::Length(lp)) => Some(lp.to_points(font_size)),
            _ => None,
        }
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
#[serde(rename_all = "kebab-case")]
pub enum Display {
    Flex,
    #[serde(alias = "inlineFlex")]
    InlineFlex,
    Grid,
    #[serde(alias = "inlineGrid")]
    InlineGrid,
    None,
    Block,
    #[serde(alias = "flowRoot")]
    FlowRoot,
    Inline,
    #[serde(alias = "inlineBlock")]
    InlineBlock,
    Contents,
    #[serde(alias = "listItem")]
    ListItem,
    Table,
    #[serde(alias = "inlineTable")]
    InlineTable,
    #[serde(alias = "tableRowGroup")]
    TableRowGroup,
    #[serde(alias = "tableHeaderGroup")]
    TableHeaderGroup,
    #[serde(alias = "tableFooterGroup")]
    TableFooterGroup,
    #[serde(alias = "tableRow")]
    TableRow,
    #[serde(alias = "tableColumnGroup")]
    TableColumnGroup,
    #[serde(alias = "tableColumn")]
    TableColumn,
    #[serde(alias = "tableCell")]
    TableCell,
    #[serde(alias = "tableCaption")]
    TableCaption,
    #[serde(alias = "runIn")]
    RunIn,
    Ruby,
    #[serde(alias = "rubyBase")]
    RubyBase,
    #[serde(alias = "rubyText")]
    RubyText,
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
    #[serde(rename = "spaceEvenly", alias = "space-evenly")]
    SpaceEvenly,
    #[serde(rename = "stretch")]
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Position {
    Static,
    Relative,
    Absolute,
    Fixed,
    /// Treated like `Relative` in offline non-scrolling video frames.
    Sticky,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
    Justify,
    Start,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ObjectFit {
    Fill,
    Contain,
    Cover,
    None,
    #[serde(rename = "scale-down", alias = "scaleDown")]
    ScaleDown,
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
    Central,
    Mathematical,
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

    /// Resolves `bolder`/`lighter` against the inherited weight per the
    /// CSS Fonts 4 relative-weight step table; other values pass through.
    pub fn resolve_relative(self, inherited: u16) -> u16 {
        match self {
            FontWeight::Named(FontWeightName::Bolder) => {
                if inherited < 400 {
                    400
                } else if inherited < 600 {
                    700
                } else {
                    900
                }
            }
            FontWeight::Named(FontWeightName::Lighter) => {
                if inherited < 600 {
                    100
                } else if inherited < 800 {
                    300
                } else if inherited < 900 {
                    500
                } else {
                    700
                }
            }
            _ => self.to_u16(),
        }
    }

    pub fn clamp_numeric(n: f32) -> u16 {
        if !n.is_finite() {
            return 400;
        }
        n.round().clamp(1.0, 1000.0) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FontStyle {
    Normal,
    Italic,
    /// `oblique` with an optional slant angle in degrees (`None` = the
    /// bare `oblique` keyword, default slant applied by consumers).
    Oblique(Option<f32>),
}

impl FontStyle {
    /// Parses a CSS `font-style` value (`normal`/`italic`/`oblique` with an
    /// optional angle in `deg`/`grad`/`rad`/`turn`, clamped to
    /// `[-90, 90]`). `calc()` angles are left to the computed pass.
    pub fn from_css_str(value: &str) -> Option<Self> {
        let t = value.trim();
        let lower = t.to_ascii_lowercase();
        match lower.as_str() {
            "normal" => Some(Self::Normal),
            "italic" => Some(Self::Italic),
            "oblique" => Some(Self::Oblique(None)),
            _ => {
                let rest = lower.strip_prefix("oblique")?;
                let rest = rest.trim();
                if rest.is_empty() {
                    return Some(Self::Oblique(None));
                }
                if rest.starts_with("calc(") || rest.starts_with("sign(") {
                    return Some(Self::Oblique(None));
                }
                let angle = parse_css_angle_deg(rest)?;
                Some(Self::Oblique(Some(angle.clamp(-90.0, 90.0))))
            }
        }
    }

    pub fn as_css_str(self) -> String {
        match self {
            Self::Normal => "normal".to_string(),
            Self::Italic => "italic".to_string(),
            Self::Oblique(None) => "oblique".to_string(),
            Self::Oblique(Some(angle)) => {
                let a = if (angle - angle.round()).abs() < 1e-4 {
                    format!("{}", angle.round() as i64)
                } else {
                    let s = format!("{angle:.4}");
                    s.trim_end_matches('0').trim_end_matches('.').to_string()
                };
                format!("oblique {a}deg")
            }
        }
    }

    /// Stable cache-key discriminant (variant + oblique angle bits).
    pub fn cache_key(self) -> (u8, u32) {
        match self {
            Self::Normal => (0, 0),
            Self::Italic => (1, 0),
            Self::Oblique(None) => (2, 0),
            Self::Oblique(Some(a)) => (3, a.to_bits()),
        }
    }

    /// Slant angle in degrees for oblique styles (`None` angle = 14deg default).
    pub fn oblique_angle(self) -> Option<f32> {
        match self {
            Self::Oblique(a) => Some(a.unwrap_or(14.0)),
            _ => None,
        }
    }
}

pub fn parse_css_angle_deg(token: &str) -> Option<f32> {
    let t = token.trim().to_ascii_lowercase();
    if t == "0" || t == "+0" || t == "-0" || t == "0.0" {
        return Some(0.0);
    }
    for (suffix, factor) in [
        ("deg", 1.0f32),
        ("grad", 0.9),
        ("rad", 57.2957795),
        ("turn", 360.0),
    ] {
        if let Some(num) = t.strip_suffix(suffix) {
            return num.trim().parse::<f32>().ok().map(|v| v * factor);
        }
    }
    None
}

impl Serialize for FontStyle {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for FontStyle {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        FontStyle::from_css_str(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid font-style '{s}'")))
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BackgroundClip {
    #[default]
    BorderBox,
    PaddingBox,
    ContentBox,
    BorderArea,
    Text,
}

impl BackgroundClip {
    /// Parses one serialized clip keyword (`border-box`, `text`, …).
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "border-box" | "borderbox" => Self::BorderBox,
            "padding-box" | "paddingbox" => Self::PaddingBox,
            "content-box" | "contentbox" => Self::ContentBox,
            "border-area" | "borderarea" => Self::BorderArea,
            "text" => Self::Text,
            _ => return None,
        })
    }

    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::BorderBox => "border-box",
            Self::PaddingBox => "padding-box",
            Self::ContentBox => "content-box",
            Self::BorderArea => "border-area",
            Self::Text => "text",
        }
    }
}

/// One axis of a two-value `<repeat-style>` (`repeat-x` expands to
/// `repeat no-repeat`, a lone keyword to that keyword on both axes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RepeatStyle {
    Repeat,
    NoRepeat,
    Space,
    Round,
}

impl RepeatStyle {
    pub fn from_keyword(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "repeat" => Self::Repeat,
            "no-repeat" | "norepeat" => Self::NoRepeat,
            "space" => Self::Space,
            "round" => Self::Round,
            _ => return None,
        })
    }

    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Repeat => "repeat",
            Self::NoRepeat => "no-repeat",
            Self::Space => "space",
            Self::Round => "round",
        }
    }
}

/// Per-axis background/mask repetition for one layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RepeatAxes {
    pub x: RepeatStyle,
    pub y: RepeatStyle,
}

impl Default for RepeatAxes {
    fn default() -> Self {
        Self {
            x: RepeatStyle::Repeat,
            y: RepeatStyle::Repeat,
        }
    }
}

impl RepeatAxes {
    /// Resolves one canonical repeat layer (`repeat-x`, `space round`, …)
    /// to its axes. Unknown layers fall back to `repeat` on both axes.
    pub fn from_css_layer(layer: &str) -> Self {
        let tokens: Vec<&str> = layer.split_whitespace().collect();
        match tokens.as_slice() {
            ["repeat-x"] | ["repeatx"] => Self {
                x: RepeatStyle::Repeat,
                y: RepeatStyle::NoRepeat,
            },
            ["repeat-y"] | ["repeaty"] => Self {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::Repeat,
            },
            [single] => match RepeatStyle::from_keyword(single) {
                Some(style) => Self { x: style, y: style },
                None => Self::default(),
            },
            [first, second] => Self {
                x: RepeatStyle::from_keyword(first).unwrap_or(RepeatStyle::Repeat),
                y: RepeatStyle::from_keyword(second).unwrap_or(RepeatStyle::Repeat),
            },
            _ => Self::default(),
        }
    }

    /// Layers of a canonical comma-separated repeat list.
    pub fn layers(css: &str) -> Vec<&str> {
        css.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()).collect()
    }

    /// Axes for layer `index` of a canonical repeat list (cycling).
    pub fn for_layer(css: Option<&str>, index: usize) -> Self {
        match css {
            Some(css) => {
                let layers = Self::layers(css);
                match layers.get(index % layers.len().max(1)) {
                    Some(layer) => Self::from_css_layer(layer),
                    None => Self::default(),
                }
            }
            None => Self::default(),
        }
    }
}

impl BackgroundRepeat {
    pub fn axes(self) -> RepeatAxes {
        match self {
            Self::Repeat => RepeatAxes {
                x: RepeatStyle::Repeat,
                y: RepeatStyle::Repeat,
            },
            Self::NoRepeat => RepeatAxes {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::NoRepeat,
            },
            Self::RepeatX => RepeatAxes {
                x: RepeatStyle::Repeat,
                y: RepeatStyle::NoRepeat,
            },
            Self::RepeatY => RepeatAxes {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::Repeat,
            },
            Self::Round => RepeatAxes {
                x: RepeatStyle::Round,
                y: RepeatStyle::Round,
            },
            Self::Space => RepeatAxes {
                x: RepeatStyle::Space,
                y: RepeatStyle::Space,
            },
        }
    }
}

impl MixBlendMode {
    /// Parses one serialized blend-mode keyword.
    pub fn from_css_str(value: &str) -> Option<Self> {
        use MixBlendMode::*;
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "normal" => Normal,
            "multiply" => Multiply,
            "screen" => Screen,
            "overlay" => Overlay,
            "darken" => Darken,
            "lighten" => Lighten,
            "color-dodge" | "colordodge" => ColorDodge,
            "color-burn" | "colorburn" => ColorBurn,
            "hard-light" | "hardlight" => HardLight,
            "soft-light" | "softlight" => SoftLight,
            "difference" => Difference,
            "exclusion" => Exclusion,
            "hue" => Hue,
            "saturation" => Saturation,
            "color" => Color,
            "luminosity" => Luminosity,
            "plus-lighter" | "pluslighter" => PlusLighter,
            _ => return None,
        })
    }

    pub fn as_css_str(self) -> &'static str {
        use MixBlendMode::*;
        match self {
            Normal => "normal",
            Multiply => "multiply",
            Screen => "screen",
            Overlay => "overlay",
            Darken => "darken",
            Lighten => "lighten",
            ColorDodge => "color-dodge",
            ColorBurn => "color-burn",
            HardLight => "hard-light",
            SoftLight => "soft-light",
            Difference => "difference",
            Exclusion => "exclusion",
            Hue => "hue",
            Saturation => "saturation",
            Color => "color",
            Luminosity => "luminosity",
            PlusLighter => "plus-lighter",
        }
    }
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

/// CSS Fonts 4 `font-variant-numeric` keyword set as bitflags. Single
/// keywords keep the historic JSON string form (`"tabular-nums"`);
/// combinations serialize as the space-separated keyword list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FontVariantNumeric {
    pub bits: u8,
}

#[allow(non_upper_case_globals)]
impl FontVariantNumeric {
    pub const OLDSTYLE: u8 = 1 << 0;
    pub const LINING: u8 = 1 << 1;
    pub const TABULAR: u8 = 1 << 2;
    pub const PROPORTIONAL: u8 = 1 << 3;
    pub const DIAGONAL: u8 = 1 << 4;
    pub const STACKED: u8 = 1 << 5;
    pub const ORDINAL: u8 = 1 << 6;
    pub const SLASHED: u8 = 1 << 7;
    pub const Normal: Self = Self { bits: 0 };
    pub const TabularNums: Self = Self {
        bits: Self::TABULAR,
    };
    pub const ProportionalNums: Self = Self {
        bits: Self::PROPORTIONAL,
    };
    pub const OldstyleNums: Self = Self {
        bits: Self::OLDSTYLE,
    };
    pub const LiningNums: Self = Self { bits: Self::LINING };
    pub const DiagonalFractions: Self = Self {
        bits: Self::DIAGONAL,
    };
    pub const StackedFractions: Self = Self {
        bits: Self::STACKED,
    };
    pub const Ordinal: Self = Self {
        bits: Self::ORDINAL,
    };
    pub const SlashedZero: Self = Self {
        bits: Self::SLASHED,
    };

    pub fn has(self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    /// Parses a (possibly multi-keyword) CSS `font-variant-numeric` value.
    /// Conflicting axis keywords (`lining`+`oldstyle`, `tabular`+
    /// `proportional`, `diagonal`+`stacked`) and `normal` combined with
    /// any other keyword are invalid.
    pub fn from_css_str(value: &str) -> Option<Self> {
        let mut bits: u8 = 0;
        let mut count = 0usize;
        for tok in value.split_whitespace() {
            let low = tok.to_ascii_lowercase();
            let bit = match low.as_str() {
                // Legacy camelCase JSON aliases.
                "tabularnums" => Self::TABULAR,
                "proportionalnums" => Self::PROPORTIONAL,
                "oldstylenums" => Self::OLDSTYLE,
                "liningnums" => Self::LINING,
                "diagonalfractions" => Self::DIAGONAL,
                "stackedfractions" => Self::STACKED,
                "slashedzero" => Self::SLASHED,
                "tabular-nums" => Self::TABULAR,
                "proportional-nums" => Self::PROPORTIONAL,
                "oldstyle-nums" => Self::OLDSTYLE,
                "lining-nums" => Self::LINING,
                "diagonal-fractions" => Self::DIAGONAL,
                "stacked-fractions" => Self::STACKED,
                "ordinal" => Self::ORDINAL,
                "slashed-zero" => Self::SLASHED,
                "normal" => {
                    if count != 0 {
                        return None;
                    }
                    count += 1;
                    continue;
                }
                _ => return None,
            };
            if bits & bit != 0 {
                return None;
            }
            bits |= bit;
            count += 1;
        }
        if count == 0 {
            return None;
        }
        if bits != 0 && count > 1 && bits.count_ones() as usize != count {
            return None; // `normal` was mixed in (already rejected above)
        }
        // Axis conflicts.
        if Self::has(Self { bits }, Self::LINING) && Self::has(Self { bits }, Self::OLDSTYLE) {
            return None;
        }
        if Self::has(Self { bits }, Self::TABULAR) && Self::has(Self { bits }, Self::PROPORTIONAL) {
            return None;
        }
        if Self::has(Self { bits }, Self::DIAGONAL) && Self::has(Self { bits }, Self::STACKED) {
            return None;
        }
        Some(Self { bits })
    }

    pub fn as_css_str(self) -> String {
        if self.bits == 0 {
            return "normal".to_string();
        }
        let mut parts: Vec<&str> = Vec::new();
        if self.has(Self::OLDSTYLE) {
            parts.push("oldstyle-nums");
        }
        if self.has(Self::LINING) {
            parts.push("lining-nums");
        }
        if self.has(Self::TABULAR) {
            parts.push("tabular-nums");
        }
        if self.has(Self::PROPORTIONAL) {
            parts.push("proportional-nums");
        }
        if self.has(Self::DIAGONAL) {
            parts.push("diagonal-fractions");
        }
        if self.has(Self::STACKED) {
            parts.push("stacked-fractions");
        }
        if self.has(Self::ORDINAL) {
            parts.push("ordinal");
        }
        if self.has(Self::SLASHED) {
            parts.push("slashed-zero");
        }
        parts.join(" ")
    }

    /// Active OpenType feature tags for Skia (`onum`, `lnum`, …).
    pub fn tags(self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.has(Self::OLDSTYLE) {
            out.push("onum");
        }
        if self.has(Self::LINING) {
            out.push("lnum");
        }
        if self.has(Self::TABULAR) {
            out.push("tnum");
        }
        if self.has(Self::PROPORTIONAL) {
            out.push("pnum");
        }
        if self.has(Self::DIAGONAL) {
            out.push("frac");
        }
        if self.has(Self::STACKED) {
            out.push("afrc");
        }
        if self.has(Self::ORDINAL) {
            out.push("ordn");
        }
        if self.has(Self::SLASHED) {
            out.push("zero");
        }
        out
    }
}

impl Serialize for FontVariantNumeric {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for FontVariantNumeric {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        FontVariantNumeric::from_css_str(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid font-variant-numeric '{s}'"))
        })
    }
}

/// Formats a CSS number the way computed values serialize (`62.5`, `100`).
pub fn fmt_css_number(v: f32) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let rounded = (v * 10000.0).round() / 10000.0;
    if (rounded - rounded.round()).abs() < 1e-4 {
        format!("{}", rounded.round() as i64)
    } else {
        let s = format!("{rounded:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Canonical CSS serialization of a length/percentage.
pub fn lp_as_css(lp: &LengthPercentage) -> String {
    match lp {
        LengthPercentage::Points(p) => format!("{}px", fmt_css_number(*p)),
        LengthPercentage::Percent(p) => format!("{}%", fmt_css_number(p * 100.0)),
        LengthPercentage::Relative(rel) => rel.to_string(),
        LengthPercentage::Calc(calc) => {
            // Pure affine results serialize without the `calc()` wrapper.
            if calc.expr.is_none() && calc.min_px.is_none() && calc.max_px.is_none() {
                if calc.px == 0.0 && calc.pct != 0.0 {
                    return format!("{}%", fmt_css_number(calc.pct * 100.0));
                }
                if calc.pct == 0.0 && calc.px != 0.0 {
                    return format!("{}px", fmt_css_number(calc.px));
                }
            }
            calc.to_css_string()
        }
    }
}

/// Parses one length token for the Phase-6 typed wrappers: rejects unitless
/// nonzero numbers and percentages when `allow_percent` is false.
fn parse_lp_token_strictish(
    token: &str,
    allow_negative: bool,
    allow_percent: bool,
) -> Option<LengthPercentage> {
    let t = token.trim();
    if t.is_empty() {
        return None;
    }
    if let Ok(n) = t.parse::<f32>() {
        if n != 0.0 {
            return None;
        }
    }
    let lp = parse_length_token(t).ok()?;
    if !allow_percent && matches!(lp, LengthPercentage::Percent(_)) {
        return None;
    }
    if !allow_negative {
        let neg = match &lp {
            LengthPercentage::Points(p) => *p < 0.0,
            LengthPercentage::Percent(p) => *p < 0.0,
            LengthPercentage::Relative(r) => r.value < 0.0,
            LengthPercentage::Calc(_) => false,
        };
        if neg {
            return None;
        }
    }
    Some(lp)
}

/// `font-stretch` / `font-width` (CSS Fonts 4): a percentage, a width
/// keyword (canonicalized to its percentage), or a deferred `calc()` kept
/// verbatim until the computed pass evaluates it.
#[derive(Debug, Clone, PartialEq)]
pub enum FontStretch {
    Percent(f32),
    Calc(String),
}

impl FontStretch {
    pub const NORMAL: Self = Self::Percent(100.0);

    pub fn percent_value(&self) -> Option<f32> {
        match self {
            Self::Percent(p) => Some(*p),
            Self::Calc(_) => None,
        }
    }

    pub fn from_css_str(value: &str) -> Option<Self> {
        let t = value.trim();
        let lower = t.to_ascii_lowercase();
        let kw = match lower.as_str() {
            "ultra-condensed" => Some(50.0),
            "extra-condensed" => Some(62.5),
            "condensed" => Some(75.0),
            "semi-condensed" => Some(87.5),
            "normal" => Some(100.0),
            "semi-expanded" => Some(112.5),
            "expanded" => Some(125.0),
            "extra-expanded" => Some(150.0),
            "ultra-expanded" => Some(200.0),
            _ => None,
        };
        if let Some(p) = kw {
            return Some(Self::Percent(p));
        }
        if lower.starts_with("calc(")
            || lower.starts_with("min(")
            || lower.starts_with("max(")
            || lower.starts_with("clamp(")
        {
            if lower.ends_with(')') {
                return Some(Self::Calc(t.to_string()));
            }
            return None;
        }
        if let Some(num) = lower.strip_suffix('%') {
            if let Ok(p) = num.trim().parse::<f32>() {
                if p.is_finite() && p >= 0.0 {
                    return Some(Self::Percent(p));
                }
            }
        }
        None
    }

    pub fn as_css_str(&self) -> String {
        match self {
            Self::Percent(p) => format!("{}%", fmt_css_number(*p)),
            Self::Calc(s) => s.clone(),
        }
    }
}

impl Serialize for FontStretch {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for FontStretch {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(deserializer)?;
        match &v {
            serde_json::Value::String(s) => FontStretch::from_css_str(s)
                .ok_or_else(|| serde::de::Error::custom(format!("invalid font-stretch '{s}'"))),
            serde_json::Value::Number(n) => n
                .as_f64()
                .map(|f| FontStretch::Percent(f as f32))
                .ok_or_else(|| serde::de::Error::custom("invalid font-stretch number")),
            _ => Err(serde::de::Error::custom("invalid font-stretch")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FontKerning {
    Auto,
    Normal,
    None,
}

impl FontKerning {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "normal" => Self::Normal,
            "none" => Self::None,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Normal => "normal",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontVariantCaps {
    Normal,
    #[serde(alias = "smallCaps")]
    SmallCaps,
    #[serde(alias = "allSmallCaps")]
    AllSmallCaps,
    #[serde(alias = "petiteCaps")]
    PetiteCaps,
    #[serde(alias = "allPetiteCaps")]
    AllPetiteCaps,
    #[serde(alias = "titlingCaps")]
    TitlingCaps,
    Unicase,
}

impl FontVariantCaps {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "normal" => Self::Normal,
            "small-caps" | "smallcaps" => Self::SmallCaps,
            "all-small-caps" | "allsmallcaps" => Self::AllSmallCaps,
            "petite-caps" | "petitecaps" => Self::PetiteCaps,
            "all-petite-caps" | "allpetitecaps" => Self::AllPetiteCaps,
            "titling-caps" | "titlingcaps" => Self::TitlingCaps,
            "unicase" => Self::Unicase,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::SmallCaps => "small-caps",
            Self::AllSmallCaps => "all-small-caps",
            Self::PetiteCaps => "petite-caps",
            Self::AllPetiteCaps => "all-petite-caps",
            Self::TitlingCaps => "titling-caps",
            Self::Unicase => "unicase",
        }
    }
    /// OpenType feature tag for Skia shaping (`None` for `normal`).
    pub fn tag(self) -> Option<&'static str> {
        Some(match self {
            Self::Normal => return None,
            Self::SmallCaps => "smcp",
            Self::AllSmallCaps => "c2sc",
            Self::PetiteCaps => "pcap",
            Self::AllPetiteCaps => "cpcp",
            Self::TitlingCaps => "titl",
            Self::Unicase => "unic",
        })
    }
}

/// `font-variant-ligatures` as per-category tri-states (unset/on/off for
/// common, discretionary, historical, contextual), packed 2 bits each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FontVariantLigatures {
    pub bits: u8,
}

#[allow(non_upper_case_globals)]
impl FontVariantLigatures {
    const COMMON: u8 = 0;
    const DISCRETIONARY: u8 = 2;
    const HISTORICAL: u8 = 4;
    const CONTEXTUAL: u8 = 6;
    const UNSET: u8 = 0;
    const ON: u8 = 1;
    const OFF: u8 = 2;
    pub const Normal: Self = Self { bits: 0 };
    pub const NoneAll: Self = Self { bits: 0b10_10_10_10 };

    fn state(self, shift: u8) -> u8 {
        (self.bits >> shift) & 0b11
    }
    fn with_state(mut self, shift: u8, state: u8) -> Self {
        self.bits = (self.bits & !(0b11 << shift)) | (state << shift);
        self
    }

    pub fn from_css_str(value: &str) -> Option<Self> {
        let tokens: Vec<String> = value
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        if tokens.is_empty() {
            return None;
        }
        if tokens.len() == 1 && tokens[0] == "normal" {
            return Some(Self::Normal);
        }
        if tokens.len() == 1 && tokens[0] == "none" {
            return Some(Self::NoneAll);
        }
        let mut out = Self::Normal;
        for tok in &tokens {
            let (shift, state) = match tok.replace('_', "-").as_str() {
                "common-ligatures" => (Self::COMMON, Self::ON),
                "no-common-ligatures" => (Self::COMMON, Self::OFF),
                "discretionary-ligatures" => (Self::DISCRETIONARY, Self::ON),
                "no-discretionary-ligatures" => (Self::DISCRETIONARY, Self::OFF),
                "historical-ligatures" => (Self::HISTORICAL, Self::ON),
                "no-historical-ligatures" => (Self::HISTORICAL, Self::OFF),
                "contextual" => (Self::CONTEXTUAL, Self::ON),
                "no-contextual" => (Self::CONTEXTUAL, Self::OFF),
                _ => return None,
            };
            if out.state(shift) != Self::UNSET {
                return None;
            }
            out = out.with_state(shift, state);
        }
        Some(out)
    }

    pub fn as_css_str(self) -> String {
        if self == Self::NoneAll {
            return "none".to_string();
        }
        let mut parts: Vec<&str> = Vec::new();
        for (shift, on_kw, off_kw) in [
            (Self::COMMON, "common-ligatures", "no-common-ligatures"),
            (
                Self::DISCRETIONARY,
                "discretionary-ligatures",
                "no-discretionary-ligatures",
            ),
            (
                Self::HISTORICAL,
                "historical-ligatures",
                "no-historical-ligatures",
            ),
            (Self::CONTEXTUAL, "contextual", "no-contextual"),
        ] {
            match self.state(shift) {
                Self::ON => parts.push(on_kw),
                Self::OFF => parts.push(off_kw),
                _ => {}
            }
        }
        if parts.is_empty() {
            "normal".to_string()
        } else {
            parts.join(" ")
        }
    }

    /// Explicit OpenType tags to apply (`liga`/`dlig`/`hlig`/`calt` with
    /// 1 = on, 0 = off); unset categories keep the font default.
    pub fn tags(self) -> Vec<(&'static str, i32)> {
        let mut out = Vec::new();
        for (shift, tag) in [
            (Self::COMMON, "liga"),
            (Self::DISCRETIONARY, "dlig"),
            (Self::HISTORICAL, "hlig"),
            (Self::CONTEXTUAL, "calt"),
        ] {
            match self.state(shift) {
                Self::ON => out.push((tag, 1)),
                Self::OFF => out.push((tag, 0)),
                _ => {}
            }
        }
        out
    }

    pub fn is_all_off(self) -> bool {
        self == Self::NoneAll
    }
}

impl Serialize for FontVariantLigatures {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for FontVariantLigatures {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        FontVariantLigatures::from_css_str(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid font-variant-ligatures '{s}'"))
        })
    }
}

/// `text-indent`: a length-percentage plus `hanging` / `each-line` flags.
#[derive(Debug, Clone, PartialEq)]
pub struct TextIndent {
    pub length: LengthPercentage,
    pub hanging: bool,
    pub each_line: bool,
}

impl TextIndent {
    pub fn from_css_str(value: &str) -> Option<Self> {
        let tokens = crate::style_string::split_css_tokens(value.trim());
        if tokens.is_empty() || tokens.len() > 3 {
            return None;
        }
        let mut length: Option<LengthPercentage> = None;
        let mut hanging = false;
        let mut each_line = false;
        for tok in &tokens {
            let low = tok.to_ascii_lowercase();
            match low.as_str() {
                "hanging" if !hanging => hanging = true,
                "each-line" if !each_line => each_line = true,
                _ => {
                    if length.is_some() {
                        return None;
                    }
                    length = Some(parse_lp_token_strictish(tok, true, true)?);
                }
            }
        }
        Some(Self {
            length: length?,
            hanging,
            each_line,
        })
    }

    pub fn as_css_str(&self) -> String {
        let mut s = lp_as_css(&self.length);
        if self.hanging {
            s.push_str(" hanging");
        }
        if self.each_line {
            s.push_str(" each-line");
        }
        s
    }
}

impl Serialize for TextIndent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for TextIndent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        TextIndent::from_css_str(&s)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid text-indent '{s}'")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextAlignLast {
    Auto,
    Start,
    End,
    Left,
    Right,
    Center,
    Justify,
    #[serde(alias = "matchParent")]
    MatchParent,
}

impl TextAlignLast {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "start" => Self::Start,
            "end" => Self::End,
            "left" => Self::Left,
            "right" => Self::Right,
            "center" => Self::Center,
            "justify" => Self::Justify,
            "match-parent" | "matchparent" => Self::MatchParent,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Start => "start",
            Self::End => "end",
            Self::Left => "left",
            Self::Right => "right",
            Self::Center => "center",
            Self::Justify => "justify",
            Self::MatchParent => "match-parent",
        }
    }
}

/// `tab-size`: a unitless number (in space widths) or a length.
#[derive(Debug, Clone, PartialEq)]
pub enum TabSize {
    Number(f32),
    Length(LengthPercentage),
}

impl TabSize {
    pub const INITIAL: Self = Self::Number(8.0);

    pub fn from_css_str(value: &str) -> Option<Self> {
        let t = value.trim();
        if t.is_empty() {
            return None;
        }
        if let Ok(n) = t.parse::<f32>() {
            return if n.is_finite() && n >= 0.0 {
                Some(Self::Number(n))
            } else {
                None
            };
        }
        if t.to_ascii_lowercase().contains('%') {
            return None;
        }
        let lp = parse_lp_token_strictish(t, false, false)?;
        Some(Self::Length(lp))
    }

    pub fn as_css_str(&self) -> String {
        match self {
            Self::Number(n) => fmt_css_number(*n),
            Self::Length(lp) => lp_as_css(lp),
        }
    }
}

impl Serialize for TabSize {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for TabSize {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(deserializer)?;
        match &v {
            serde_json::Value::Number(n) => n
                .as_f64()
                .map(|f| TabSize::Number(f as f32))
                .ok_or_else(|| serde::de::Error::custom("invalid tab-size")),
            serde_json::Value::String(s) => TabSize::from_css_str(s)
                .ok_or_else(|| serde::de::Error::custom(format!("invalid tab-size '{s}'"))),
            _ => Err(serde::de::Error::custom("invalid tab-size")),
        }
    }
}

/// `text-decoration-line` multi-flag set. Unlike `text_decoration`, every
/// line kind coexists; `spelling-error`/`grammar-error` must stand alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextDecorationLine {
    pub bits: u8,
}

#[allow(non_upper_case_globals)]
impl TextDecorationLine {
    pub const UNDERLINE: u8 = 1 << 0;
    pub const OVERLINE: u8 = 1 << 1;
    pub const LINE_THROUGH: u8 = 1 << 2;
    pub const BLINK: u8 = 1 << 3;
    pub const SPELLING_ERROR: u8 = 1 << 4;
    pub const GRAMMAR_ERROR: u8 = 1 << 5;
    pub const NoneAll: Self = Self { bits: 0 };

    pub fn has(self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    pub fn from_css_str(value: &str) -> Option<Self> {
        let tokens: Vec<String> = value
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        if tokens.is_empty() {
            return None;
        }
        if tokens.len() == 1 && tokens[0] == "none" {
            return Some(Self::NoneAll);
        }
        let mut bits: u8 = 0;
        for tok in &tokens {
            let bit = match tok.as_str() {
                "underline" => Self::UNDERLINE,
                "overline" => Self::OVERLINE,
                "line-through" => Self::LINE_THROUGH,
                "blink" => Self::BLINK,
                "spelling-error" => Self::SPELLING_ERROR,
                "grammar-error" => Self::GRAMMAR_ERROR,
                _ => return None,
            };
            if bits & bit != 0 {
                return None;
            }
            bits |= bit;
        }
        // spelling/grammar errors are mutually exclusive with every line.
        if (bits & (Self::SPELLING_ERROR | Self::GRAMMAR_ERROR)) != 0 && bits.count_ones() > 1 {
            return None;
        }
        Some(Self { bits })
    }

    pub fn as_css_str(self) -> String {
        if self.bits == 0 {
            return "none".to_string();
        }
        let mut parts: Vec<&str> = Vec::new();
        for (bit, kw) in [
            (Self::UNDERLINE, "underline"),
            (Self::OVERLINE, "overline"),
            (Self::LINE_THROUGH, "line-through"),
            (Self::BLINK, "blink"),
            (Self::SPELLING_ERROR, "spelling-error"),
            (Self::GRAMMAR_ERROR, "grammar-error"),
        ] {
            if self.has(bit) {
                parts.push(kw);
            }
        }
        parts.join(" ")
    }

    /// First photographic line for the legacy single-line enum.
    pub fn to_text_decoration(self) -> TextDecoration {
        if self.has(Self::UNDERLINE) {
            TextDecoration::Underline
        } else if self.has(Self::OVERLINE) {
            TextDecoration::Overline
        } else if self.has(Self::LINE_THROUGH) {
            TextDecoration::LineThrough
        } else {
            TextDecoration::None
        }
    }
}

impl Serialize for TextDecorationLine {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for TextDecorationLine {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        TextDecorationLine::from_css_str(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid text-decoration-line '{s}'"))
        })
    }
}

/// `text-underline-offset`: `auto` or a length-percentage.
#[derive(Debug, Clone, PartialEq)]
pub enum TextUnderlineOffset {
    Auto,
    Length(LengthPercentage),
}

impl TextUnderlineOffset {
    pub fn from_css_str(value: &str) -> Option<Self> {
        let t = value.trim();
        if t.eq_ignore_ascii_case("auto") {
            return Some(Self::Auto);
        }
        let lp = parse_lp_token_strictish(t, true, true)?;
        Some(Self::Length(lp))
    }
    pub fn as_css_str(&self) -> String {
        match self {
            Self::Auto => "auto".to_string(),
            Self::Length(lp) => lp_as_css(lp),
        }
    }
}

impl Serialize for TextUnderlineOffset {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for TextUnderlineOffset {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        TextUnderlineOffset::from_css_str(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid text-underline-offset '{s}'"))
        })
    }
}

/// `text-underline-position`: an optional vertical keyword
/// (`auto`/`from-font`/`under`) plus an optional horizontal one
/// (`left`/`right`); `auto` must stand alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextUnderlinePosition {
    pub vertical: u8,   // 0 auto, 1 from-font, 2 under
    pub horizontal: u8, // 0 none, 1 left, 2 right
}

impl TextUnderlinePosition {
    #[allow(non_upper_case_globals)]
    pub const Auto: Self = Self {
        vertical: 0,
        horizontal: 0,
    };

    pub fn from_css_str(value: &str) -> Option<Self> {
        let tokens: Vec<String> = value
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        if tokens.is_empty() || tokens.len() > 2 {
            return None;
        }
        let mut out = Self::Auto;
        for tok in &tokens {
            match tok.as_str() {
                "auto" => {
                    if tokens.len() != 1 {
                        return None;
                    }
                }
                "from-font" => {
                    if out.vertical != 0 {
                        return None;
                    }
                    out.vertical = 1;
                }
                "under" => {
                    if out.vertical != 0 {
                        return None;
                    }
                    out.vertical = 2;
                }
                "left" => {
                    if out.horizontal != 0 {
                        return None;
                    }
                    out.horizontal = 1;
                }
                "right" => {
                    if out.horizontal != 0 {
                        return None;
                    }
                    out.horizontal = 2;
                }
                _ => return None,
            }
        }
        Some(out)
    }

    pub fn as_css_str(self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        match self.vertical {
            1 => parts.push("from-font"),
            2 => parts.push("under"),
            _ => {}
        }
        match self.horizontal {
            1 => parts.push("left"),
            2 => parts.push("right"),
            _ => {}
        }
        if parts.is_empty() {
            "auto".to_string()
        } else {
            parts.join(" ")
        }
    }
}

impl Serialize for TextUnderlinePosition {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_css_str())
    }
}

impl<'de> Deserialize<'de> for TextUnderlinePosition {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        TextUnderlinePosition::from_css_str(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid text-underline-position '{s}'"))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextDecorationSkipInk {
    Auto,
    None,
    All,
}

impl TextDecorationSkipInk {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "none" => Self::None,
            "all" => Self::All,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::None => "none",
            Self::All => "all",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextWrapMode {
    #[serde(rename = "wrap")]
    Wrap,
    #[serde(rename = "nowrap")]
    Nowrap,
}

impl TextWrapMode {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "wrap" => Self::Wrap,
            "nowrap" => Self::Nowrap,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Wrap => "wrap",
            Self::Nowrap => "nowrap",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextWrapStyle {
    Auto,
    Balance,
    Pretty,
    Stable,
}

impl TextWrapStyle {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "balance" => Self::Balance,
            "pretty" => Self::Pretty,
            "stable" => Self::Stable,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Balance => "balance",
            Self::Pretty => "pretty",
            Self::Stable => "stable",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WhiteSpaceCollapse {
    Collapse,
    Preserve,
    #[serde(alias = "preserveBreaks")]
    PreserveBreaks,
    #[serde(alias = "preserveSpaces")]
    PreserveSpaces,
    #[serde(alias = "breakSpaces")]
    BreakSpaces,
}

impl WhiteSpaceCollapse {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "collapse" => Self::Collapse,
            "preserve" => Self::Preserve,
            "preserve-breaks" | "preservebreaks" => Self::PreserveBreaks,
            "preserve-spaces" | "preservespaces" => Self::PreserveSpaces,
            "break-spaces" | "breakspaces" => Self::BreakSpaces,
            _ => return None,
        })
    }
    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::Collapse => "collapse",
            Self::Preserve => "preserve",
            Self::PreserveBreaks => "preserve-breaks",
            Self::PreserveSpaces => "preserve-spaces",
            Self::BreakSpaces => "break-spaces",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TextTransform {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
    FullWidth,
    FullSizeKana,
    MathAuto,
    #[serde(rename = "capitalize full-width", alias = "capitalizeFullWidth")]
    CapitalizeFullWidth,
    #[serde(rename = "uppercase full-width", alias = "uppercaseFullWidth")]
    UppercaseFullWidth,
    #[serde(rename = "lowercase full-width", alias = "lowercaseFullWidth")]
    LowercaseFullWidth,
    #[serde(rename = "capitalize full-size-kana", alias = "capitalizeFullSizeKana")]
    CapitalizeFullSizeKana,
    #[serde(rename = "uppercase full-size-kana", alias = "uppercaseFullSizeKana")]
    UppercaseFullSizeKana,
    #[serde(rename = "lowercase full-size-kana", alias = "lowercaseFullSizeKana")]
    LowercaseFullSizeKana,
    #[serde(rename = "full-width full-size-kana", alias = "fullWidthFullSizeKana")]
    FullWidthFullSizeKana,
    #[serde(
        rename = "capitalize full-width full-size-kana",
        alias = "capitalizeFullWidthFullSizeKana"
    )]
    CapitalizeFullWidthFullSizeKana,
    #[serde(
        rename = "uppercase full-width full-size-kana",
        alias = "uppercaseFullWidthFullSizeKana"
    )]
    UppercaseFullWidthFullSizeKana,
    #[serde(
        rename = "lowercase full-width full-size-kana",
        alias = "lowercaseFullWidthFullSizeKana"
    )]
    LowercaseFullWidthFullSizeKana,
}

impl TextTransform {
    pub fn from_css_str(value: &str) -> Option<Self> {
        let tokens: Vec<String> = value
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        if tokens.is_empty() {
            return None;
        }
        if tokens.len() == 1 {
            match tokens[0].as_str() {
                "none" => return Some(Self::None),
                "math-auto" => return Some(Self::MathAuto),
                _ => {}
            }
        }
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum CaseKind {
            Capitalize,
            Uppercase,
            Lowercase,
        }
        let mut case_kind: Option<CaseKind> = None;
        let mut full_width = false;
        let mut full_size_kana = false;
        for tok in &tokens {
            match tok.as_str() {
                "capitalize" if case_kind.is_none() => case_kind = Some(CaseKind::Capitalize),
                "uppercase" if case_kind.is_none() => case_kind = Some(CaseKind::Uppercase),
                "lowercase" if case_kind.is_none() => case_kind = Some(CaseKind::Lowercase),
                "full-width" if !full_width => full_width = true,
                "full-size-kana" if !full_size_kana => full_size_kana = true,
                _ => return None,
            }
        }
        Some(match (case_kind, full_width, full_size_kana) {
            (Option::None, false, false) => return None,
            (Some(CaseKind::Capitalize), false, false) => Self::Capitalize,
            (Some(CaseKind::Uppercase), false, false) => Self::Uppercase,
            (Some(CaseKind::Lowercase), false, false) => Self::Lowercase,
            (Option::None, true, false) => Self::FullWidth,
            (Option::None, false, true) => Self::FullSizeKana,
            (Some(CaseKind::Capitalize), true, false) => Self::CapitalizeFullWidth,
            (Some(CaseKind::Uppercase), true, false) => Self::UppercaseFullWidth,
            (Some(CaseKind::Lowercase), true, false) => Self::LowercaseFullWidth,
            (Some(CaseKind::Capitalize), false, true) => Self::CapitalizeFullSizeKana,
            (Some(CaseKind::Uppercase), false, true) => Self::UppercaseFullSizeKana,
            (Some(CaseKind::Lowercase), false, true) => Self::LowercaseFullSizeKana,
            (Option::None, true, true) => Self::FullWidthFullSizeKana,
            (Some(CaseKind::Capitalize), true, true) => Self::CapitalizeFullWidthFullSizeKana,
            (Some(CaseKind::Uppercase), true, true) => Self::UppercaseFullWidthFullSizeKana,
            (Some(CaseKind::Lowercase), true, true) => Self::LowercaseFullWidthFullSizeKana,
        })
    }

    pub fn as_css_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Uppercase => "uppercase",
            Self::Lowercase => "lowercase",
            Self::Capitalize => "capitalize",
            Self::FullWidth => "full-width",
            Self::FullSizeKana => "full-size-kana",
            Self::MathAuto => "math-auto",
            Self::CapitalizeFullWidth => "capitalize full-width",
            Self::UppercaseFullWidth => "uppercase full-width",
            Self::LowercaseFullWidth => "lowercase full-width",
            Self::CapitalizeFullSizeKana => "capitalize full-size-kana",
            Self::UppercaseFullSizeKana => "uppercase full-size-kana",
            Self::LowercaseFullSizeKana => "lowercase full-size-kana",
            Self::FullWidthFullSizeKana => "full-width full-size-kana",
            Self::CapitalizeFullWidthFullSizeKana => "capitalize full-width full-size-kana",
            Self::UppercaseFullWidthFullSizeKana => "uppercase full-width full-size-kana",
            Self::LowercaseFullWidthFullSizeKana => "lowercase full-width full-size-kana",
        }
    }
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
    #[serde(rename = "stable")]
    Stable,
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
    #[serde(rename = "groove")]
    Groove,
    #[serde(rename = "ridge")]
    Ridge,
    #[serde(rename = "inset")]
    Inset,
    #[serde(rename = "outset")]
    Outset,
    /// `outline-style: auto` (focus-ring style). Painted as a solid
    /// fallback; valid only for outlines, not border styles.
    #[serde(rename = "auto")]
    Auto,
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
            "groove" => Some(Self::Groove),
            "ridge" => Some(Self::Ridge),
            "inset" => Some(Self::Inset),
            "outset" => Some(Self::Outset),
            "auto" => Some(Self::Auto),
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

/// CSS `image-rendering` sampling hint (inherited). `Pixelated` and
/// `CrispEdges` sample with nearest-neighbor; the rest smooth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImageRendering {
    #[default]
    Auto,
    Smooth,
    HighQuality,
    CrispEdges,
    Pixelated,
}

impl ImageRendering {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "auto" => Self::Auto,
            "smooth" => Self::Smooth,
            "high-quality" => Self::HighQuality,
            "crisp-edges" => Self::CrispEdges,
            "pixelated" => Self::Pixelated,
            _ => return None,
        })
    }
}

/// CSS `empty-cells` table hint (inherited).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EmptyCells {
    #[default]
    Show,
    Hide,
}

impl EmptyCells {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "show" => Self::Show,
            "hide" => Self::Hide,
            _ => return None,
        })
    }
}

/// CSS `list-style-position` (inherited).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListStylePosition {
    #[default]
    Outside,
    Inside,
}

impl ListStylePosition {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "outside" => Self::Outside,
            "inside" => Self::Inside,
            _ => return None,
        })
    }

    pub fn as_css_str(&self) -> &'static str {
        match self {
            Self::Outside => "outside",
            Self::Inside => "inside",
        }
    }
}

/// CSS `column-span` (not inherited). `auto` computes to `none`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnSpan {
    #[default]
    None,
    All,
}

impl ColumnSpan {
    pub fn from_css_str(value: &str) -> Option<Self> {
        Some(match value.trim().to_ascii_lowercase().as_str() {
            "none" | "auto" => Self::None,
            "all" => Self::All,
            _ => return None,
        })
    }

    pub fn as_css_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::All => "all",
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
        assert_eq!(style.mask_repeat.as_deref(), Some("no-repeat"));

        // Test kebab-case aliases
        let json_kebab = r#"{
            "clip-path": "polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)",
            "mask-image": "radial-gradient(circle, black, transparent)",
            "mask-repeat": "repeat-x"
        }"#;
        let style_kebab: Style = serde_json::from_str(json_kebab).unwrap();
        assert_eq!(style_kebab.clip_path.as_deref(), Some("polygon(50% 0%, 100% 50%, 50% 100%, 0% 50%)"));
        assert_eq!(style_kebab.mask_image.as_deref(), Some("radial-gradient(circle, black, transparent)"));
        assert_eq!(style_kebab.mask_repeat.as_deref(), Some("repeat-x"));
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
        assert_eq!(ua_text_defaults("address").font_style, Some(FontStyle::Italic));

        assert_eq!(default_font_size_for_tag("h1"), 32.0);
        assert_eq!(default_font_size_for_tag("p"), 16.0);
    }

    #[test]
    fn ua_text_defaults_phase2_inline_semantics() {
        // Code & monospace.
        for tag in ["code", "kbd", "samp", "pre"] {
            assert_eq!(ua_text_defaults(tag).font_family, Some("monospace"), "{tag}");
        }
        // Emphasis & weight.
        assert_eq!(ua_text_defaults("b").font_weight, Some(700));
        for tag in ["i", "cite", "dfn", "var"] {
            assert_eq!(ua_text_defaults(tag).font_style, Some(FontStyle::Italic), "{tag}");
        }
        // Text decoration.
        let underline = TextDecorationLine {
            bits: TextDecorationLine::UNDERLINE,
        };
        let line_through = TextDecorationLine {
            bits: TextDecorationLine::LINE_THROUGH,
        };
        for tag in ["u", "ins", "a"] {
            assert_eq!(ua_text_defaults(tag).text_decoration_line, Some(underline), "{tag}");
        }
        for tag in ["s", "del"] {
            assert_eq!(ua_text_defaults(tag).text_decoration_line, Some(line_through), "{tag}");
        }
        // Highlight & link colors.
        let mark = ua_text_defaults("mark");
        assert_eq!(mark.background_color, Some(Color::new(1.0, 1.0, 0.0, 1.0)));
        assert_eq!(mark.color, Some(Color::BLACK));
        let a = ua_text_defaults("a");
        assert_eq!(a.color, Some(Color::new(0.0, 0.0, 238.0 / 255.0, 1.0)));
        // Sizing & baseline.
        assert_eq!(ua_font_size_for_tag("small", 24.0), Some(24.0 * 0.833));
        assert_eq!(ua_text_defaults("sub").baseline_shift_em, Some(-0.33));
        assert_eq!(ua_text_defaults("sup").baseline_shift_em, Some(0.33));
        assert_eq!(ua_font_size_for_tag("sub", 24.0), Some(24.0 * 0.833));
        assert_eq!(ua_font_size_for_tag("sup", 24.0), Some(24.0 * 0.833));
        // `abbr[title]` gets the dotted underline only with a title.
        let titled = ua_text_defaults_for_node("abbr", true);
        assert_eq!(titled.text_decoration_line, Some(underline));
        assert_eq!(titled.text_decoration_style, Some(TextDecorationStyle::Dotted));
        let untitled = ua_text_defaults_for_node("abbr", false);
        assert_eq!(untitled.text_decoration_line, None);
        assert_eq!(untitled.text_decoration_style, None);
        assert_eq!(ua_text_defaults("abbr").text_decoration_line, None);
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

    #[test]
    fn style_merge_overlay_and_fill_missing_cover_all_categories() {
        let red = Color::new(1.0, 0.0, 0.0, 1.0);
        let blue = Color::new(0.0, 0.0, 1.0, 1.0);
        let base = Style {
            display: Some(Display::Flex),
            width: Some(LengthPercentageAuto::Points(100.0)),
            color: Some(red),
            font_size: Some(LengthPercentage::Points(16.0)),
            background_color: Some(red),
            opacity: Some(0.5),
            animation_name: Some("base".to_string()),
            grid_template_columns: Some("1fr".to_string()),
            border_top_style: Some(BorderStyle::Solid),
            ..Default::default()
        };
        let overlay = Style {
            width: Some(LengthPercentageAuto::Points(200.0)),
            color: Some(blue),
            padding_top: Some(LengthPercentage::Points(8.0)),
            animation_name: Some("overlay".to_string()),
            animation_duration: Some("1s".to_string()),
            grid_area: Some("main".to_string()),
            border_top_style: Some(BorderStyle::Dashed),
            perspective_origin: Some("center".to_string()),
            mask_type: Some(MaskType::Luminance),
            justify_items: Some(AlignItems::Center),
            font_variant_numeric: Some(FontVariantNumeric::TabularNums),
            vertical_align: Some(VerticalAlign::Middle),
            ..Default::default()
        };

        // merge_overlay: `other` wins where set, untouched fields survive.
        let mut merged = base.clone();
        merged.merge_overlay(&overlay);
        assert_eq!(merged.display, Some(Display::Flex));
        assert_eq!(merged.width, Some(LengthPercentageAuto::Points(200.0)));
        assert_eq!(merged.color, Some(blue));
        assert_eq!(merged.font_size, Some(LengthPercentage::Points(16.0)));
        assert_eq!(merged.background_color, Some(red));
        assert_eq!(merged.opacity, Some(0.5));
        assert_eq!(merged.padding_top, Some(LengthPercentage::Points(8.0)));
        assert_eq!(merged.animation_name.as_deref(), Some("overlay"));
        assert_eq!(merged.animation_duration.as_deref(), Some("1s"));
        assert_eq!(merged.grid_template_columns.as_deref(), Some("1fr"));
        assert_eq!(merged.grid_area.as_deref(), Some("main"));
        assert_eq!(merged.border_top_style, Some(BorderStyle::Dashed));
        assert_eq!(merged.perspective_origin.as_deref(), Some("center"));
        assert_eq!(merged.mask_type, Some(MaskType::Luminance));
        assert_eq!(merged.justify_items, Some(AlignItems::Center));
        assert_eq!(
            merged.font_variant_numeric,
            Some(FontVariantNumeric::TabularNums)
        );
        assert_eq!(merged.vertical_align, Some(VerticalAlign::Middle));

        // fill_missing: existing values win, only `None` slots are filled.
        let mut filled = base.clone();
        filled.fill_missing(&overlay);
        assert_eq!(filled.width, Some(LengthPercentageAuto::Points(100.0)));
        assert_eq!(filled.color, Some(red));
        assert_eq!(filled.animation_name.as_deref(), Some("base"));
        assert_eq!(filled.border_top_style, Some(BorderStyle::Solid));
        assert_eq!(filled.padding_top, Some(LengthPercentage::Points(8.0)));
        assert_eq!(filled.animation_duration.as_deref(), Some("1s"));
        assert_eq!(filled.grid_area.as_deref(), Some("main"));
        assert_eq!(filled.perspective_origin.as_deref(), Some("center"));
        assert_eq!(filled.mask_type, Some(MaskType::Luminance));
        assert_eq!(filled.justify_items, Some(AlignItems::Center));
        assert_eq!(
            filled.font_variant_numeric,
            Some(FontVariantNumeric::TabularNums)
        );
        assert_eq!(filled.vertical_align, Some(VerticalAlign::Middle));
    }
}



