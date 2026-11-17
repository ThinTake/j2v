use image::{ImageBuffer, Rgba};
use std::path::Path;
use thiserror::Error;

pub mod metadata;
pub mod video;
pub use metadata::{
    ContainerMetadata, DEFAULT_ARTIST, DEFAULT_COMMENT, DEFAULT_ENCODED_BY,
};
pub use video::{
    auto_probe_candidates, map_crf_to_videotoolbox_q, map_vendor_preset, plan_video_encoder,
    plan_with_prober, probe_encoder, EncoderPlan, QualityMode, VideoEncodeRequest,
    VideoEncoderKind,
};

#[derive(Error, Debug)]
pub enum EncoderError {
    #[error("Image encoding error: {0}")]
    Image(#[from] image::ImageError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Saves raw RGBA8888 buffer to a PNG file.
pub fn save_rgba_to_png(
    path: &Path,
    rgba_bytes: &[u8],
    width: u32,
    height: u32,
) -> Result<(), EncoderError> {
    let img: ImageBuffer<Rgba<u8>, _> =
        ImageBuffer::from_raw(width, height, rgba_bytes.to_vec())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid RGBA buffer length"))?;
    img.save(path)?;
    Ok(())
}

/// Combines multiple frame images into a contact sheet / filmstrip grid.
pub fn create_filmstrip(
    frames: &[(Vec<u8>, u32, u32)], // (rgba_bytes, width, height)
    columns: usize,
    output_path: &Path,
) -> Result<(), EncoderError> {
    if frames.is_empty() {
        return Ok(());
    }

    let cols = columns.max(1);
    let rows = (frames.len() + cols - 1) / cols;

    let thumb_w = frames[0].1;
    let thumb_h = frames[0].2;

    let sheet_w = thumb_w * cols as u32;
    let sheet_h = thumb_h * rows as u32;

    let mut sheet: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(sheet_w, sheet_h, Rgba([15, 17, 23, 255]));

    for (idx, (rgba, w, h)) in frames.iter().enumerate() {
        let col = (idx % cols) as u32;
        let row = (idx / cols) as u32;
        let offset_x = col * thumb_w;
        let offset_y = row * thumb_h;

        let frame_img: ImageBuffer<Rgba<u8>, _> = ImageBuffer::from_raw(*w, *h, rgba.as_slice())
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "Invalid frame buffer"))?;

        image::imageops::overlay(&mut sheet, &frame_img, offset_x as i64, offset_y as i64);
    }

    sheet.save(output_path)?;
    Ok(())
}
