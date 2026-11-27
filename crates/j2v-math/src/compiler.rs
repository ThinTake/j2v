use ratex_font::{katex_ttf_glyph_char, FontId};
use ratex_layout::{layout, to_display_list, validate_layout, LayoutOptions};
use ratex_parser::parse;
use ratex_types::{Color, DisplayItem, MathStyle, PathCommand};
use serde_json::Value;
use thiserror::Error;

/// Maximum accepted source size for one equation. RaTeX has its own expansion
/// limits; this cap keeps the C ABI boundary bounded as well.
pub const MAX_FORMULA_BYTES: usize = 16 * 1024;
/// Maximum number of flattened drawing commands accepted from RaTeX.
pub const MAX_DISPLAY_ITEMS: usize = 65_536;

#[derive(Debug, Error)]
pub enum MathError {
    #[error("formula exceeds {0} bytes")]
    FormulaTooLong(usize),
    #[error("font size must be finite and between 1 and 4096")]
    InvalidFontSize,
    #[error("RaTeX parse error: {0}")]
    Parse(String),
    #[error("RaTeX layout error: {0}")]
    Layout(String),
    #[error("RaTeX produced too many display items ({0})")]
    TooManyItems(usize),
    #[error("RaTeX produced non-finite or negative geometry in {0}")]
    InvalidGeometry(&'static str),
    #[error("failed to serialize DisplayList JSON: {0}")]
    Serialize(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct RenderedMath {
    pub json: String,
    pub width: f32,
    pub height: f32,
}

/// Compile one LaTeX equation into RaTeX's em-based DisplayList JSON.
///
/// The JSON is deliberately independent of `font_size`; the host scales the
/// geometry when painting. `width` and `height` are returned in J2V units for
/// the existing C ABI and layout code.
pub fn compile_to_display_list(
    formula: &str,
    font_size: f32,
    color_rgba: u32,
    display_mode: bool,
) -> Result<RenderedMath, MathError> {
    if formula.len() > MAX_FORMULA_BYTES {
        return Err(MathError::FormulaTooLong(MAX_FORMULA_BYTES));
    }
    if !font_size.is_finite() || !(1.0..=4096.0).contains(&font_size) {
        return Err(MathError::InvalidFontSize);
    }

    let nodes = parse(formula).map_err(|e| MathError::Parse(e.to_string()))?;
    let options = LayoutOptions::default()
        .with_style(if display_mode {
            MathStyle::Display
        } else {
            MathStyle::Text
        })
        .with_color(rgba_to_color(color_rgba));
    let tree = layout(&nodes, &options);
    validate_layout(&tree).map_err(MathError::Layout)?;
    let mut display = to_display_list(&tree);

    if display.items.len() > MAX_DISPLAY_ITEMS {
        return Err(MathError::TooManyItems(display.items.len()));
    }
    validate_display_list(&mut display)?;

    let mut value = serde_json::to_value(&display)?;
    let root = value
        .as_object_mut()
        .ok_or(MathError::InvalidGeometry("DisplayList root"))?;
    root.insert("version".to_string(), Value::from(2));

    if let Some(items) = root.get_mut("items").and_then(Value::as_array_mut) {
        for item in items {
            let Some(obj) = item.as_object_mut() else {
                continue;
            };
            if obj.get("type").and_then(Value::as_str) != Some("GlyphPath") {
                continue;
            }
            let font = obj
                .get("font")
                .and_then(Value::as_str)
                .unwrap_or("Main-Regular");
            let char_code = obj.get("char_code").and_then(Value::as_u64).unwrap_or(0) as u32;
            let font_id = FontId::parse(font).unwrap_or(FontId::MainRegular);
            let glyph_code = katex_ttf_glyph_char(font_id, char_code) as u32;
            obj.insert("glyph_code".to_string(), Value::from(glyph_code));
        }
    }

    let json = serde_json::to_string(&value)?;
    let width = display.width as f32 * font_size;
    let height = (display.height + display.depth) as f32 * font_size;
    Ok(RenderedMath {
        json,
        width,
        height,
    })
}

fn rgba_to_color(rgba: u32) -> Color {
    Color::new(
        ((rgba >> 24) & 0xff) as f32 / 255.0,
        ((rgba >> 16) & 0xff) as f32 / 255.0,
        ((rgba >> 8) & 0xff) as f32 / 255.0,
        (rgba & 0xff) as f32 / 255.0,
    )
}

fn finite_nonnegative(value: f64, field: &'static str) -> Result<(), MathError> {
    if !value.is_finite() || value < 0.0 {
        Err(MathError::InvalidGeometry(field))
    } else {
        Ok(())
    }
}

fn clamp_color(color: &mut Color) {
    // Color models accepted by TeX can be out of range. Skia expects normalized
    // components, so clamp at the plugin boundary rather than rejecting a whole
    // otherwise valid equation.
    color.r = color.r.clamp(0.0, 1.0);
    color.g = color.g.clamp(0.0, 1.0);
    color.b = color.b.clamp(0.0, 1.0);
    color.a = color.a.clamp(0.0, 1.0);
}

fn validate_display_list(display: &mut ratex_types::DisplayList) -> Result<(), MathError> {
    finite_nonnegative(display.width, "width")?;
    finite_nonnegative(display.height, "height")?;
    finite_nonnegative(display.depth, "depth")?;

    for item in &mut display.items {
        match item {
            DisplayItem::GlyphPath {
                x, y, scale, color, ..
            } => {
                if !x.is_finite() || !y.is_finite() {
                    return Err(MathError::InvalidGeometry("glyph position"));
                }
                if !scale.is_finite() || *scale <= 0.0 {
                    return Err(MathError::InvalidGeometry("glyph scale"));
                }
                clamp_color(color);
            }
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                ..
            } => {
                if !x.is_finite() || !y.is_finite() {
                    return Err(MathError::InvalidGeometry("line position"));
                }
                finite_nonnegative(*width, "line width")?;
                finite_nonnegative(*thickness, "line thickness")?;
                clamp_color(color);
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => {
                if !x.is_finite() || !y.is_finite() {
                    return Err(MathError::InvalidGeometry("rect position"));
                }
                finite_nonnegative(*width, "rect width")?;
                finite_nonnegative(*height, "rect height")?;
                clamp_color(color);
            }
            DisplayItem::Path {
                x,
                y,
                commands,
                color,
                ..
            } => {
                if !x.is_finite() || !y.is_finite() {
                    return Err(MathError::InvalidGeometry("path position"));
                }
                for command in commands {
                    match command {
                        PathCommand::MoveTo { x, y } | PathCommand::LineTo { x, y } => {
                            if !x.is_finite() || !y.is_finite() {
                                return Err(MathError::InvalidGeometry("path coordinate"));
                            }
                        }
                        PathCommand::QuadTo { x1, y1, x, y } => {
                            if !x.is_finite()
                                || !y.is_finite()
                                || !x1.is_finite()
                                || !y1.is_finite()
                            {
                                return Err(MathError::InvalidGeometry("path coordinate"));
                            }
                        }
                        PathCommand::CubicTo {
                            x1,
                            y1,
                            x2,
                            y2,
                            x,
                            y,
                        } => {
                            if !x.is_finite()
                                || !y.is_finite()
                                || !x1.is_finite()
                                || !y1.is_finite()
                                || !x2.is_finite()
                                || !y2.is_finite()
                            {
                                return Err(MathError::InvalidGeometry("path coordinate"));
                            }
                        }
                        PathCommand::Close => {}
                    }
                }
                clamp_color(color);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_latex_to_versioned_display_list_json() {
        let rendered =
            compile_to_display_list(r"\frac{-b \pm \sqrt{b^2-4ac}}{2a}", 32.0, 0xffffffff, true)
                .expect("quadratic formula");
        assert!(rendered.width > 0.0);
        assert!(rendered.height > 0.0);

        let value: Value = serde_json::from_str(&rendered.json).expect("JSON");
        assert_eq!(value["version"], 2);
        assert!(value["items"]
            .as_array()
            .is_some_and(|items| !items.is_empty()));
        let glyph = value["items"]
            .as_array()
            .and_then(|items| items.iter().find(|item| item["type"] == "GlyphPath"))
            .expect("glyph item");
        assert!(glyph.get("glyph_code").is_some());
    }

    #[test]
    fn rejects_invalid_font_size_and_overlong_formula() {
        assert!(matches!(
            compile_to_display_list("x", 0.0, 0xffffffff, true),
            Err(MathError::InvalidFontSize)
        ));
        let long = "x".repeat(MAX_FORMULA_BYTES + 1);
        assert!(matches!(
            compile_to_display_list(&long, 32.0, 0xffffffff, true),
            Err(MathError::FormulaTooLong(_))
        ));
    }
}
