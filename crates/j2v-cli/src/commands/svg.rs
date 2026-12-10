//! Standalone SVG-to-PNG conversion shared by the CLI and MCP preview tool.

use j2v_render::{render_svg_to_png, SvgExportError, SvgPngOptions};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, thiserror::Error)]
pub enum SvgPreviewError {
    #[error("Failed to read SVG input '{path}': {source}")]
    ReadInput {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Failed to read SVG input from stdin: {0}")]
    ReadStdin(#[source] std::io::Error),
    #[error(transparent)]
    Render(#[from] SvgExportError),
    #[error("Failed to create PNG output directory '{path}': {source}")]
    CreateOutputDirectory {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("Failed to write PNG output '{path}': {source}")]
    WriteOutput {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, Clone)]
pub struct SvgPreviewResult {
    pub output_path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub bytes: usize,
    pub render_time_ms: f64,
    pub png: Vec<u8>,
}

pub struct SvgToPngArgs<'a> {
    pub input: &'a Path,
    pub output: Option<&'a Path>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub background: &'a str,
    pub time: Option<f64>,
    pub json: bool,
}

/// Returns `.j2v/<input-stem>.png`, or `.j2v/svg-preview.png` for stdin.
pub fn default_output_name(input: &Path) -> PathBuf {
    if input == Path::new("-") {
        return PathBuf::from(".j2v/svg-preview.png");
    }
    let stem = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| !stem.is_empty())
        .unwrap_or("svg-preview");
    PathBuf::from(".j2v").join(format!("{stem}.png"))
}

/// Renders SVG bytes and writes one PNG file, creating parent directories.
pub fn preview_svg_bytes(
    svg_data: &[u8],
    output: &Path,
    options: SvgPngOptions,
) -> Result<SvgPreviewResult, SvgPreviewError> {
    let start = Instant::now();
    let rendered = render_svg_to_png(svg_data, options)?;
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| {
                SvgPreviewError::CreateOutputDirectory {
                    path: parent.to_path_buf(),
                    source,
                }
            })?;
        }
    }
    fs::write(output, &rendered.png).map_err(|source| SvgPreviewError::WriteOutput {
        path: output.to_path_buf(),
        source,
    })?;
    Ok(SvgPreviewResult {
        output_path: output.to_path_buf(),
        width: rendered.width,
        height: rendered.height,
        bytes: rendered.png.len(),
        render_time_ms: start.elapsed().as_secs_f64() * 1000.0,
        png: rendered.png,
    })
}

pub fn run_svg_to_png(args: SvgToPngArgs<'_>) -> Result<(), SvgPreviewError> {
    let svg_data = if args.input == Path::new("-") {
        let mut bytes = Vec::new();
        std::io::stdin()
            .read_to_end(&mut bytes)
            .map_err(SvgPreviewError::ReadStdin)?;
        bytes
    } else {
        fs::read(args.input).map_err(|source| SvgPreviewError::ReadInput {
            path: args.input.to_path_buf(),
            source,
        })?
    };
    let output = args
        .output
        .map(Path::to_path_buf)
        .unwrap_or_else(|| default_output_name(args.input));
    let result = preview_svg_bytes(
        &svg_data,
        &output,
        SvgPngOptions {
            width: args.width,
            height: args.height,
            background: args.background.to_string(),
            time: args.time,
        },
    )?;

    if args.json {
        println!(
            "{}",
            serde_json::json!({
                "success": true,
                "outputPath": result.output_path,
                "width": result.width,
                "height": result.height,
                "bytes": result.bytes,
                "renderTimeMs": result.render_time_ms,
            })
        );
    } else {
        println!(
            "Wrote {} ({}x{}, {} bytes)",
            result.output_path.display(),
            result.width,
            result.height,
            result.bytes
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_output_name_uses_input_stem() {
        assert_eq!(
            default_output_name(Path::new("assets/diagram.svg")),
            PathBuf::from(".j2v/diagram.png")
        );
        assert_eq!(
            default_output_name(Path::new("DIAGRAM.SVG")),
            PathBuf::from(".j2v/DIAGRAM.png")
        );
        assert_eq!(
            default_output_name(Path::new("-")),
            PathBuf::from(".j2v/svg-preview.png")
        );
    }
}
