//! Standalone static SVG rasterization for CLI and agent previews.
//!
//! This deliberately shares the `<svg>` node parser configuration and Skia
//! painter so a PNG preview matches the vector artwork rendered inside a J2V
//! project, while blocking external file reads for untrusted standalone input.

use j2v_types::style::ObjectFit;
use j2v_types::values::Color as J2vColor;
use skia_safe::{surfaces, EncodedImageFormat, Rect};

/// Maximum width or height of an exported PNG.
pub const MAX_SVG_EXPORT_DIMENSION: u32 = 16_384;
/// Maximum output pixel count (64 megapixels, about 256 MiB of RGBA pixels).
pub const MAX_SVG_EXPORT_PIXELS: u64 = 64_000_000;

#[derive(Debug, Clone)]
pub struct SvgPngOptions {
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub background: String,
    pub time: Option<f64>,
}

impl Default for SvgPngOptions {
    fn default() -> Self {
        Self {
            width: None,
            height: None,
            background: "transparent".to_string(),
            time: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvgPngResult {
    pub png: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum SvgExportError {
    #[error("SVG input is empty")]
    EmptyInput,
    #[error("Failed to parse SVG: {0}")]
    Parse(String),
    #[error(
        "SVG must declare positive intrinsic dimensions using width/height or viewBox (got {width} x {height})"
    )]
    InvalidIntrinsicSize { width: f32, height: f32 },
    #[error("SVG output width and height must be greater than zero")]
    ZeroOutputDimension,
    #[error(
        "SVG output dimensions {width}x{height} exceed the limit (max {max_dimension}px per side, {max_pixels} pixels)"
    )]
    OutputTooLarge {
        width: u32,
        height: u32,
        max_dimension: u32,
        max_pixels: u64,
    },
    #[error("Invalid SVG preview background color '{0}'")]
    InvalidBackground(String),
    #[error("Failed to allocate a Skia raster surface for {width}x{height}")]
    SurfaceAllocation { width: i32, height: i32 },
    #[error("Failed to encode SVG preview as PNG")]
    PngEncoding,
}

/// Rasterizes one static SVG document into PNG bytes.
///
/// With no explicit dimensions, the SVG's intrinsic size is used. Supplying
/// only one dimension preserves the intrinsic aspect ratio. Supplying both
/// creates an exact-size canvas and fits the SVG inside it with `contain`.
pub fn render_svg_to_png(
    svg_data: &[u8],
    options: SvgPngOptions,
) -> Result<SvgPngResult, SvgExportError> {
    if svg_data.iter().all(|byte| byte.is_ascii_whitespace()) {
        return Err(SvgExportError::EmptyInput);
    }

    let eval_time = match options.time {
        Some(t) if !t.is_finite() => {
            return Err(SvgExportError::Parse(
                "Preview time must be a finite number".to_string(),
            ));
        }
        Some(t) => t.max(0.0),
        None => 0.0,
    };
    let compiled = crate::svg_smil::CompiledSvg::from_bytes_isolated(svg_data)
        .map_err(SvgExportError::Parse)?;
    let (tree, smil_overrides) = compiled
        .resolve_render(Some(eval_time), true)
        .map_err(SvgExportError::Parse)?;
    let natural_width = tree.size().width();
    let natural_height = tree.size().height();
    if !natural_width.is_finite()
        || !natural_height.is_finite()
        || natural_width <= 0.0
        || natural_height <= 0.0
    {
        return Err(SvgExportError::InvalidIntrinsicSize {
            width: natural_width,
            height: natural_height,
        });
    }

    let (width, height) = resolve_output_size(natural_width, natural_height, &options)?;
    let background = J2vColor::parse(&options.background)
        .ok_or_else(|| SvgExportError::InvalidBackground(options.background.clone()))?;
    let width_i32 = i32::try_from(width).map_err(|_| SvgExportError::OutputTooLarge {
        width,
        height,
        max_dimension: MAX_SVG_EXPORT_DIMENSION,
        max_pixels: MAX_SVG_EXPORT_PIXELS,
    })?;
    let height_i32 = i32::try_from(height).map_err(|_| SvgExportError::OutputTooLarge {
        width,
        height,
        max_dimension: MAX_SVG_EXPORT_DIMENSION,
        max_pixels: MAX_SVG_EXPORT_PIXELS,
    })?;

    let mut surface = surfaces::raster_n32_premul((width_i32, height_i32)).ok_or(
        SvgExportError::SurfaceAllocation {
            width: width_i32,
            height: height_i32,
        },
    )?;
    surface.canvas().draw_color(
        skia_safe::Color4f::new(background.r, background.g, background.b, background.a),
        skia_safe::BlendMode::Src,
    );
    crate::svg::render_usvg_tree_in_box_anim(
        surface.canvas(),
        &tree,
        Rect::from_wh(width as f32, height as f32),
        ObjectFit::Contain,
        None,
        None,
        smil_overrides.as_ref(),
    );

    let data = surface
        .image_snapshot()
        .encode(None, EncodedImageFormat::PNG, 100)
        .ok_or(SvgExportError::PngEncoding)?;
    Ok(SvgPngResult {
        png: data.as_bytes().to_vec(),
        width,
        height,
    })
}

fn resolve_output_size(
    natural_width: f32,
    natural_height: f32,
    options: &SvgPngOptions,
) -> Result<(u32, u32), SvgExportError> {
    let natural_width = f64::from(natural_width);
    let natural_height = f64::from(natural_height);
    let (width, height) = match (options.width, options.height) {
        (None, None) => (natural_width.ceil(), natural_height.ceil()),
        (Some(width), None) => {
            validate_requested_dimension(width)?;
            (
                f64::from(width),
                (f64::from(width) * natural_height / natural_width)
                    .round()
                    .max(1.0),
            )
        }
        (None, Some(height)) => {
            validate_requested_dimension(height)?;
            (
                (f64::from(height) * natural_width / natural_height)
                    .round()
                    .max(1.0),
                f64::from(height),
            )
        }
        (Some(width), Some(height)) => {
            validate_requested_dimension(width)?;
            validate_requested_dimension(height)?;
            (f64::from(width), f64::from(height))
        }
    };

    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return Err(SvgExportError::ZeroOutputDimension);
    }
    if width > f64::from(MAX_SVG_EXPORT_DIMENSION) || height > f64::from(MAX_SVG_EXPORT_DIMENSION) {
        return Err(SvgExportError::OutputTooLarge {
            width: width.ceil().min(f64::from(u32::MAX)) as u32,
            height: height.ceil().min(f64::from(u32::MAX)) as u32,
            max_dimension: MAX_SVG_EXPORT_DIMENSION,
            max_pixels: MAX_SVG_EXPORT_PIXELS,
        });
    }

    let width = width.ceil() as u32;
    let height = height.ceil() as u32;
    let pixels =
        u64::from(width)
            .checked_mul(u64::from(height))
            .ok_or(SvgExportError::OutputTooLarge {
                width,
                height,
                max_dimension: MAX_SVG_EXPORT_DIMENSION,
                max_pixels: MAX_SVG_EXPORT_PIXELS,
            })?;
    if pixels > MAX_SVG_EXPORT_PIXELS {
        return Err(SvgExportError::OutputTooLarge {
            width,
            height,
            max_dimension: MAX_SVG_EXPORT_DIMENSION,
            max_pixels: MAX_SVG_EXPORT_PIXELS,
        });
    }
    Ok((width, height))
}

fn validate_requested_dimension(value: u32) -> Result<(), SvgExportError> {
    if value == 0 {
        Err(SvgExportError::ZeroOutputDimension)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::ImageFormat;

    const RECT_SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20" viewBox="0 0 40 20"><rect width="40" height="20" fill="#ff0000"/></svg>"##;

    fn decode(result: &SvgPngResult) -> image::RgbaImage {
        image::load_from_memory_with_format(&result.png, ImageFormat::Png)
            .expect("valid PNG")
            .to_rgba8()
    }

    #[test]
    fn exports_intrinsic_dimensions_and_transparency() {
        let svg = RECT_SVG.replace(
            r##"<rect width="40" height="20" fill="#ff0000"/>"##,
            r##"<rect x="10" y="5" width="20" height="10" fill="#ff0000"/>"##,
        );
        let result = render_svg_to_png(svg.as_bytes(), SvgPngOptions::default()).unwrap();
        assert_eq!((result.width, result.height), (40, 20));
        let png = decode(&result);
        assert_eq!(png.get_pixel(0, 0).0, [0, 0, 0, 0]);
        assert_eq!(png.get_pixel(20, 10).0, [255, 0, 0, 255]);
    }

    #[test]
    fn view_box_only_svg_uses_intrinsic_size() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 60"><rect width="120" height="60" fill="#38bdf8"/></svg>"##;
        let result = render_svg_to_png(svg.as_bytes(), SvgPngOptions::default()).unwrap();
        assert_eq!((result.width, result.height), (120, 60));
    }

    #[test]
    fn one_dimension_preserves_aspect_ratio() {
        let width = render_svg_to_png(
            RECT_SVG.as_bytes(),
            SvgPngOptions {
                width: Some(80),
                ..SvgPngOptions::default()
            },
        )
        .unwrap();
        assert_eq!((width.width, width.height), (80, 40));

        let height = render_svg_to_png(
            RECT_SVG.as_bytes(),
            SvgPngOptions {
                height: Some(30),
                ..SvgPngOptions::default()
            },
        )
        .unwrap();
        assert_eq!((height.width, height.height), (60, 30));
    }

    #[test]
    fn both_dimensions_contain_svg_and_fill_letterbox() {
        let result = render_svg_to_png(
            RECT_SVG.as_bytes(),
            SvgPngOptions {
                width: Some(100),
                height: Some(100),
                background: "#ffffff".to_string(),
                ..SvgPngOptions::default()
            },
        )
        .unwrap();
        assert_eq!((result.width, result.height), (100, 100));
        let png = decode(&result);
        assert_eq!(png.get_pixel(0, 0).0, [255, 255, 255, 255]);
        assert_eq!(png.get_pixel(50, 50).0, [255, 0, 0, 255]);
    }

    #[test]
    fn translucent_background_preserves_alpha() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"/>"##;
        let result = render_svg_to_png(
            svg.as_bytes(),
            SvgPngOptions {
                background: "rgba(255, 0, 0, 0.5)".to_string(),
                ..SvgPngOptions::default()
            },
        )
        .unwrap();
        let png = decode(&result);
        assert_eq!(png.get_pixel(0, 0).0, [255, 0, 0, 128]);
    }

    #[test]
    fn gradients_and_text_render_visible_pixels() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="120"><defs><linearGradient id="g"><stop stop-color="#4f46e5"/><stop offset="1" stop-color="#ec4899"/></linearGradient></defs><rect width="300" height="120" fill="url(#g)"/><text x="20" y="80" font-family="sans-serif" font-size="40" fill="#ffffff">SVG</text></svg>"##;
        let result = render_svg_to_png(svg.as_bytes(), SvgPngOptions::default()).unwrap();
        let png = decode(&result);
        assert!(png.pixels().any(|pixel| pixel.0[3] > 0));
        assert!(png
            .pixels()
            .any(|pixel| pixel.0[0] > 100 && pixel.0[2] > 100));
    }

    #[test]
    fn embedded_data_uri_assets_are_supported() {
        let png = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="2" height="2"><image width="2" height="2" xlink:href="{png}"/></svg>"##
        );
        let result = render_svg_to_png(svg.as_bytes(), SvgPngOptions::default()).unwrap();
        assert!(decode(&result).pixels().any(|pixel| pixel.0[3] > 0));
    }

    #[test]
    fn external_local_image_references_are_ignored() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join(".j2v");
        std::fs::create_dir_all(&root).unwrap();
        let dir = tempfile::Builder::new()
            .prefix("svg-isolation-test-")
            .tempdir_in(root)
            .unwrap();
        let image_path = dir.path().join("local.png");
        image::RgbaImage::from_pixel(1, 1, image::Rgba([255, 0, 0, 255]))
            .save_with_format(&image_path, ImageFormat::Png)
            .unwrap();
        let href = image_path
            .to_string_lossy()
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;");
        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><image width="2" height="2" href="{href}"/></svg>"##
        );
        let result = render_svg_to_png(svg.as_bytes(), SvgPngOptions::default()).unwrap();
        assert!(decode(&result).pixels().all(|pixel| pixel.0[3] == 0));
    }

    #[test]
    fn rejects_empty_malformed_and_invalid_options() {
        assert!(matches!(
            render_svg_to_png(b" \n\t", SvgPngOptions::default()),
            Err(SvgExportError::EmptyInput)
        ));
        assert!(matches!(
            render_svg_to_png(b"<svg>", SvgPngOptions::default()),
            Err(SvgExportError::Parse(_))
        ));
        assert!(matches!(
            render_svg_to_png(
                RECT_SVG.as_bytes(),
                SvgPngOptions {
                    width: Some(0),
                    ..SvgPngOptions::default()
                }
            ),
            Err(SvgExportError::ZeroOutputDimension)
        ));
        assert!(matches!(
            render_svg_to_png(
                RECT_SVG.as_bytes(),
                SvgPngOptions {
                    background: "not-a-color".to_string(),
                    ..SvgPngOptions::default()
                }
            ),
            Err(SvgExportError::InvalidBackground(_))
        ));
    }

    #[test]
    fn rejects_oversized_output_before_allocation() {
        let result = render_svg_to_png(
            RECT_SVG.as_bytes(),
            SvgPngOptions {
                width: Some(MAX_SVG_EXPORT_DIMENSION + 1),
                ..SvgPngOptions::default()
            },
        );
        assert!(matches!(result, Err(SvgExportError::OutputTooLarge { .. })));

        let result = render_svg_to_png(
            RECT_SVG.as_bytes(),
            SvgPngOptions {
                width: Some(10_000),
                height: Some(10_000),
                ..SvgPngOptions::default()
            },
        );
        assert!(matches!(result, Err(SvgExportError::OutputTooLarge { .. })));

        let oversized = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20000" height="10"/>"##;
        let result = render_svg_to_png(oversized.as_bytes(), SvgPngOptions::default());
        assert!(matches!(result, Err(SvgExportError::OutputTooLarge { .. })));
    }

    #[test]
    fn time_renders_smil_frame_and_preserves_isolation() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join(".j2v");
        std::fs::create_dir_all(&root).unwrap();
        let dir = tempfile::Builder::new()
            .prefix("svg-smil-export-test-")
            .tempdir_in(root)
            .unwrap();
        let image_path = dir.path().join("secret.png");
        image::RgbaImage::from_pixel(1, 1, image::Rgba([0, 255, 0, 255]))
            .save_with_format(&image_path, ImageFormat::Png)
            .unwrap();
        let href = image_path
            .to_string_lossy()
            .replace('&', "&amp;")
            .replace('"', "&quot;")
            .replace('<', "&lt;");

        let svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40">
                <image width="40" height="40" href="{href}"/>
                <rect x="0" y="0" width="20" height="40" fill="#ff0000">
                    <animate attributeName="x" from="0" to="20" dur="4s" fill="freeze"/>
                </rect>
            </svg>"##
        );

        let r0 = render_svg_to_png(svg.as_bytes(), SvgPngOptions::default()).unwrap();
        let p0 = decode(&r0);
        assert_eq!(p0.get_pixel(5, 20).0, [255, 0, 0, 255]);
        assert_eq!(p0.get_pixel(30, 20).0, [0, 0, 0, 0]);

        let r3 = render_svg_to_png(
            svg.as_bytes(),
            SvgPngOptions {
                time: Some(3.0),
                ..SvgPngOptions::default()
            },
        )
        .unwrap();
        let p3 = decode(&r3);
        // At t=3s (75%), x = 15 -> x in [15, 35) is red; x=5 is still transparent (local image blocked).
        assert_eq!(p3.get_pixel(5, 20).0, [0, 0, 0, 0]);
        assert_eq!(p3.get_pixel(25, 20).0, [255, 0, 0, 255]);
    }
}
