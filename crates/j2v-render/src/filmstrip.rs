use skia_safe::{
    surfaces, AlphaType, Color, Color4f, ColorType, Data, EncodedImageFormat, Font, ImageInfo,
    Paint, PaintStyle, Point, Rect, SamplingOptions,
};

#[derive(Debug, Clone)]
pub struct StripFrameItem {
    pub rgba_bytes: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub seconds: f64,
    pub frame: u64,
    pub index: usize,
    pub scene_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StripLabelStyle {
    Bar,
    Badge,
    None,
}

impl Default for StripLabelStyle {
    fn default() -> Self {
        Self::Bar
    }
}

#[derive(Debug, Clone)]
pub struct StripOptions {
    pub columns: usize,
    pub thumb_width: u32,
    pub gap: u32,
    pub pad: u32,
    pub label_style: StripLabelStyle,
}

impl Default for StripOptions {
    fn default() -> Self {
        Self {
            columns: 3,
            thumb_width: 360,
            gap: 12,
            pad: 20,
            label_style: StripLabelStyle::Bar,
        }
    }
}

fn format_timecode(sec: f64) -> String {
    let total_centis = (sec.max(0.0) * 100.0).round() as u64;
    let mins = total_centis / 6000;
    let s = (total_centis % 6000) as f64 / 100.0;
    format!("{}:{:05.2}", mins, s)
}

pub fn get_mono_typeface() -> Option<skia_safe::Typeface> {
    let font_mgr = skia_safe::FontMgr::default();

    // 1. Check bundled fonts dir for Noto Sans Mono
    if let Some(dir) = crate::asset_fonts::resolve_bundled_fonts_dir() {
        let mono_path = dir.join("Noto_Sans_Mono/NotoSansMono-VariableFont_wdth,wght.ttf");
        if mono_path.exists() {
            if let Ok(data) = std::fs::read(&mono_path) {
                if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                    return Some(tf);
                }
            }
        }
        let sans_path = dir.join("Google_Sans/GoogleSans-Regular.ttf");
        if sans_path.exists() {
            if let Ok(data) = std::fs::read(&sans_path) {
                if let Some(tf) = font_mgr.new_from_data(Data::new_copy(&data), None) {
                    return Some(tf);
                }
            }
        }
    }

    // 2. Fall back to system monospace or default
    font_mgr.match_family_style("monospace", skia_safe::FontStyle::normal())
        .or_else(|| font_mgr.match_family_style("DejaVu Sans Mono", skia_safe::FontStyle::normal()))
        .or_else(|| font_mgr.match_family_style("sans-serif", skia_safe::FontStyle::normal()))
        .or_else(|| font_mgr.legacy_make_typeface(None, skia_safe::FontStyle::normal()))
}

/// Composes multiple rendered video frames into a styled, high-contrast contact sheet.
/// Uses card framing and crisp borders to ensure identical backgrounds are distinctly separable.
pub fn compose_contact_sheet(
    frames: &[StripFrameItem],
    opts: &StripOptions,
) -> Result<Vec<u8>, String> {
    if frames.is_empty() {
        return Err("Cannot generate contact sheet from empty frame list".to_string());
    }

    let cols = opts.columns.max(1);
    let rows = (frames.len() + cols - 1) / cols;

    let orig_w = frames[0].width.max(1);
    let orig_h = frames[0].height.max(1);

    let thumb_w = opts.thumb_width.max(64) as f32;
    let thumb_h = (thumb_w * (orig_h as f32) / (orig_w as f32)).round().max(1.0);

    let label_h = match opts.label_style {
        StripLabelStyle::Bar => 28.0,
        _ => 0.0,
    };

    let cell_w = thumb_w;
    let cell_h = thumb_h + label_h;

    let pad = opts.pad as f32;
    let gap = opts.gap as f32;

    let grid_w = (pad * 2.0 + (cols as f32) * cell_w + ((cols - 1) as f32).max(0.0) * gap).round() as i32;
    let grid_h = (pad * 2.0 + (rows as f32) * cell_h + ((rows - 1) as f32).max(0.0) * gap).round() as i32;

    let mut surface = surfaces::raster_n32_premul((grid_w, grid_h))
        .ok_or_else(|| "Failed to allocate Skia surface for contact sheet".to_string())?;

    let canvas = surface.canvas();

    // 1. Dark matte workspace canvas background (#0b0f19)
    canvas.clear(Color::from_rgb(11, 15, 25));

    // Common paints
    let mut card_bg_paint = Paint::default();
    card_bg_paint.set_color(Color::from_rgb(17, 24, 39)); // #111827
    card_bg_paint.set_anti_alias(true);

    let mut frame_border_paint = Paint::default();
    frame_border_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.22), None);
    frame_border_paint.set_style(PaintStyle::Stroke);
    frame_border_paint.set_stroke_width(1.0);
    frame_border_paint.set_anti_alias(true);

    let mut bar_bg_paint = Paint::default();
    bar_bg_paint.set_color(Color::from_rgb(15, 23, 42)); // #0f172a
    bar_bg_paint.set_anti_alias(true);

    let mut bar_border_paint = Paint::default();
    bar_border_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.12), None);
    bar_border_paint.set_style(PaintStyle::Stroke);
    bar_border_paint.set_stroke_width(1.0);
    bar_border_paint.set_anti_alias(true);

    let text_font = if let Some(tf) = get_mono_typeface() {
        Font::new(tf, 11.0)
    } else {
        let mut f = Font::default();
        f.set_size(11.0);
        f
    };

    let mut text_dim_paint = Paint::default();
    text_dim_paint.set_color(Color::from_rgb(148, 163, 184)); // #94a3b8
    text_dim_paint.set_anti_alias(true);

    let mut text_bright_paint = Paint::default();
    text_bright_paint.set_color(Color::from_rgb(226, 232, 240)); // #e2e8f0
    text_bright_paint.set_anti_alias(true);

    for (i, item) in frames.iter().enumerate() {
        let col = (i % cols) as f32;
        let row = (i / cols) as f32;

        let cell_x = pad + col * (cell_w + gap);
        let cell_y = pad + row * (cell_h + gap);

        let card_rect = Rect::from_xywh(cell_x, cell_y, cell_w, cell_h);
        let thumb_rect = Rect::from_xywh(cell_x, cell_y, thumb_w, thumb_h);

        // Draw card base
        canvas.draw_rect(card_rect, &card_bg_paint);

        // Draw thumbnail image
        let info = ImageInfo::new(
            (item.width as i32, item.height as i32),
            ColorType::RGBA8888,
            AlphaType::Premul,
            None,
        );
        let row_bytes = (item.width * 4) as usize;
        let data = Data::new_copy(&item.rgba_bytes);

        if let Some(img) = skia_safe::images::raster_from_data(&info, data, row_bytes) {
            let sampling = SamplingOptions::default();
            canvas.draw_image_rect_with_sampling_options(
                &img,
                None,
                thumb_rect,
                sampling,
                &Paint::default(),
            );
        }

        // Draw 1px crisp outline border around thumbnail
        // This guarantees separation even if frames have pure black or identical backgrounds!
        canvas.draw_rect(
            Rect::from_xywh(cell_x + 0.5, cell_y + 0.5, thumb_w - 1.0, thumb_h - 1.0),
            &frame_border_paint,
        );

        // Draw label bar or badge
        match opts.label_style {
            StripLabelStyle::Bar => {
                let bar_y = cell_y + thumb_h;
                let bar_rect = Rect::from_xywh(cell_x, bar_y, cell_w, label_h);
                canvas.draw_rect(bar_rect, &bar_bg_paint);

                // Divider line between frame and bar
                canvas.draw_line(
                    Point::new(cell_x, bar_y + 0.5),
                    Point::new(cell_x + cell_w, bar_y + 0.5),
                    &bar_border_paint,
                );

                // Outer card stroke
                canvas.draw_rect(
                    Rect::from_xywh(cell_x + 0.5, cell_y + 0.5, cell_w - 1.0, cell_h - 1.0),
                    &bar_border_paint,
                );

                // Left label: "#1 · 2.40s" (or "#1 [hero] · 2.40s")
                let left_str = if let Some(sc) = &item.scene_id {
                    format!("#{} [{}] · {:.2}s", item.index + 1, sc, item.seconds)
                } else {
                    format!("#{} · {:.2}s", item.index + 1, item.seconds)
                };

                let text_baseline_y = bar_y + (label_h * 0.65);
                canvas.draw_str(&left_str, Point::new(cell_x + 8.0, text_baseline_y), &text_font, &text_dim_paint);

                // Right label: "0:02.40 (72f)"
                let right_str = format!("{} ({}f)", format_timecode(item.seconds), item.frame);
                let right_x = cell_x + cell_w - (right_str.len() as f32 * 6.8) - 8.0;
                canvas.draw_str(&right_str, Point::new(right_x, text_baseline_y), &text_font, &text_bright_paint);
            }
            StripLabelStyle::Badge => {
                // Corner badge pill
                let badge_text = format!("#{} · {:.2}s", item.index + 1, item.seconds);
                let badge_w = (badge_text.len() as f32 * 7.0) + 12.0;
                let badge_h = 20.0;
                let badge_x = cell_x + 6.0;
                let badge_y = cell_y + 6.0;

                let mut badge_bg = Paint::default();
                badge_bg.set_color4f(Color4f::new(0.04, 0.06, 0.10, 0.85), None);
                badge_bg.set_anti_alias(true);

                let rrect = skia_safe::RRect::new_rect_xy(
                    Rect::from_xywh(badge_x, badge_y, badge_w, badge_h),
                    4.0,
                    4.0,
                );
                canvas.draw_rrect(rrect, &badge_bg);
                canvas.draw_rrect(rrect, &frame_border_paint);

                canvas.draw_str(&badge_text, Point::new(badge_x + 6.0, badge_y + 14.0), &text_font, &text_bright_paint);
            }
            StripLabelStyle::None => {}
        }
    }

    // Snapshot and encode to PNG
    let image = surface.image_snapshot();
    let data = image
        .encode(None, EncodedImageFormat::PNG, 100)
        .ok_or_else(|| "Failed to encode contact sheet surface to PNG".to_string())?;

    Ok(data.as_bytes().to_vec())
}
