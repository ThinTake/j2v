//! Contact-sheet renderer for icon preview (`preview_icons` MCP tool,
//! `j2v icons sheet`). CPU raster + simple `draw_str` labels (same approach
//! as `filmstrip.rs`).

use skia_safe::{
    surfaces, Color, Color4f, Font, Paint, PaintStyle, Point, Rect,
};

use crate::svg::SvgCache;

#[derive(Debug, Clone)]
pub struct IconSheetItem {
    pub set: String,
    pub name: String,
    pub variant: String,
}

#[derive(Debug, Clone)]
pub struct IconSheetOptions {
    pub columns: usize,
    pub cell: u32,
    pub gap: u32,
    pub pad: u32,
    pub color: String,
    pub background: String,
    pub labels: bool,
}

impl Default for IconSheetOptions {
    fn default() -> Self {
        Self {
            columns: 6,
            cell: 128,
            gap: 12,
            pad: 20,
            color: "#E2E8F0".to_string(),
            background: "#0B1220".to_string(),
            labels: true,
        }
    }
}

fn parse_color_or(s: &str, fallback: Color4f) -> Color4f {
    j2v_types::values::Color::parse(s)
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(fallback)
}

pub fn render_icon_sheet(
    items: &[IconSheetItem],
    opts: &IconSheetOptions,
    svg_cache: &SvgCache,
) -> Result<Vec<u8>, String> {
    if items.is_empty() {
        return Err("no icons to preview".to_string());
    }
    let cols = opts.columns.clamp(1, 12) as u32;
    let rows = ((items.len() as u32) + cols - 1) / cols;
    let cell = opts.cell.clamp(64, 256);
    let gap = opts.gap.clamp(0, 48);
    let pad = opts.pad.clamp(0, 64);
    let label_h: u32 = if opts.labels { 26 } else { 8 };
    let card_w = cell;
    let card_h = cell + label_h;
    let width = pad * 2 + cols * card_w + (cols - 1) * gap;
    let height = pad * 2 + rows * card_h + (rows - 1) * gap;

    let bg = parse_color_or(&opts.background, Color4f::new(0.04, 0.07, 0.13, 1.0));

    let mut surface = surfaces::raster_n32_premul((width as i32, height as i32))
        .ok_or_else(|| "failed to create icon sheet surface".to_string())?;
    let canvas = surface.canvas();
    canvas.clear(Color::from_argb(
        (bg.a * 255.0) as u8,
        (bg.r * 255.0) as u8,
        (bg.g * 255.0) as u8,
        (bg.b * 255.0) as u8,
    ));

    let mut card_bg = Paint::default();
    card_bg.set_color(Color::from_rgb(17, 24, 39));
    card_bg.set_anti_alias(true);
    let mut border = Paint::default();
    border.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.12), None);
    border.set_style(PaintStyle::Stroke);
    border.set_stroke_width(1.0);
    border.set_anti_alias(true);

    let mut label_font = Font::default();
    label_font.set_size(12.0);
    let mut label_paint = Paint::default();
    label_paint.set_color(Color::from_rgb(226, 232, 240));
    label_paint.set_anti_alias(true);

    for (i, item) in items.iter().enumerate() {
        let col = (i as u32) % cols;
        let row = (i as u32) / cols;
        // Resolve the icon + paint color before touching the canvas: "brand"
        // maps per-icon to the official hex, and icons without one are
        // skipped (before save, so the save/restore stack stays balanced).
        let (icon, paint) = match j2v_icons::get(&item.set, &item.name, Some(&item.variant)) {
            Ok(icon) => {
                let paint = if opts.color.trim().eq_ignore_ascii_case("brand") {
                    match icon.brand_hex {
                        Some(hex) => hex.to_string(),
                        None => continue,
                    }
                } else {
                    opts.color.clone()
                };
                (icon, paint)
            }
            Err(_) => continue,
        };
        let x = pad + col * (card_w + gap);
        let y = pad + row * (card_h + gap);
        let card = Rect::from_xywh(x as f32, y as f32, card_w as f32, card_h as f32);
        canvas.save();
        canvas.draw_rect(card, &card_bg);
        canvas.draw_rect(card, &border);
        canvas.clip_rect(card, skia_safe::ClipOp::Intersect, true);

        let icon_rect = Rect::from_xywh(
            (x + 16) as f32,
            (y + 12) as f32,
            (cell - 32) as f32,
            (cell - 32) as f32,
        );
        {
            let markup = j2v_icons::svg(&icon, &paint, None);
            if let Ok(tree) = svg_cache.get_or_parse_content(&markup) {
                crate::svg::render_usvg_tree_in_box(
                    canvas,
                    &tree,
                    icon_rect,
                    j2v_types::style::ObjectFit::Contain,
                    None,
                );
            }
        }
        if opts.labels {
            let label = format!("{}:{}", item.set, item.name);
            // Truncate to fit the card.
            let short: String = if label.len() > 20 {
                format!("{}…", &label[..19])
            } else {
                label
            };
            canvas.draw_str(
                &short,
                Point::new((x + 8) as f32, (y + cell + 16) as f32),
                &label_font,
                &label_paint,
            );
        }
        canvas.restore();
    }

    let image = surface.image_snapshot();
    let data = image
        .encode(None, skia_safe::EncodedImageFormat::PNG, 100)
        .ok_or_else(|| "failed to encode icon sheet PNG".to_string())?;
    Ok(data.as_bytes().to_vec())
}
