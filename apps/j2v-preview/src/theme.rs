use rune::{Color, TextStyle};
use rune_kit::Kit;

/// Spatial scale tokens (4 pt base grid).
pub struct Metrics {
    pub header_h: f32,
    pub dock_pad_x: f32,
    pub dock_pad_y: f32,
    pub viewport_pad: f32,
    pub gap_xs: f32,
    pub gap_sm: f32,
    pub gap_md: f32,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub volume_w: f32,
}

pub const METRICS: Metrics = Metrics {
    header_h: 44.0,
    dock_pad_x: 16.0,
    dock_pad_y: 12.0,
    viewport_pad: 16.0,
    gap_xs: 4.0,
    gap_sm: 8.0,
    gap_md: 12.0,
    radius_sm: 6.0,
    radius_md: 8.0,
    volume_w: 112.0,
};

/// ThinTake v1.1 Flat-First design tokens bridged onto `rune-kit`'s `Kit`.
pub struct Paint<'a> {
    pub k: &'a Kit,
    pub canvas_bg: Color,
    pub panel_bg: Color,
    pub surface_sub: Color,
    pub border: Color,
    pub ink_primary: Color,
    pub ink_muted: Color,
    pub accent: Color,
    pub danger: Color,
    pub checker_bg: Color,
    pub mono_num: TextStyle,
    pub label: TextStyle,
    pub title: TextStyle,
}

fn srgb(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color {
        r: rune::color::srgb_decode(r as f32 / 255.0),
        g: rune::color::srgb_decode(g as f32 / 255.0),
        b: rune::color::srgb_decode(b as f32 / 255.0),
        a: a as f32 / 255.0,
    }
}

impl<'a> Paint<'a> {
    pub fn resolve(dark: bool) -> Self {
        let k = rune_theme_opencode::kit(dark);
        let (canvas_bg, panel_bg, surface_sub, border, ink_primary, ink_muted) = if dark {
            (
                srgb(0x09, 0x0D, 0x16, 0xFF), // #090D16 Obsidian
                srgb(0x11, 0x17, 0x26, 0xFF), // #111726 Dark Elevated
                srgb(0x17, 0x20, 0x33, 0xFF), // Subtle recessed pill
                srgb(0x1E, 0x29, 0x3B, 0xFF), // #1E293B 1px Border Dark
                srgb(0xFF, 0xFF, 0xFF, 0xFF), // #FFFFFF Ink Inverse
                srgb(0x94, 0xA3, 0xB8, 0xFF), // #94A3B8 Ink Inverse Muted
            )
        } else {
            (
                k.c.bg_deep,
                k.c.bg_base,
                k.c.layer_01,
                k.c.border_base,
                k.c.text_base,
                k.c.text_muted,
            )
        };

        let accent = srgb(0xF9, 0x73, 0x16, 0xFF); // #F97316 Saffron

        Self {
            k,
            canvas_bg,
            panel_bg,
            surface_sub,
            border,
            ink_primary,
            ink_muted,
            accent,
            danger: k.c.danger.fg,
            checker_bg: srgb(0x1B, 0x24, 0x36, 0xFF),
            mono_num: TextStyle {
                size: 12.0,
                line_height: 16.0,
                ..k.ty.mono
            },
            label: TextStyle {
                size: 12.0,
                line_height: 16.0,
                ..k.ty.small
            },
            title: TextStyle {
                size: 13.0,
                line_height: 18.0,
                ..k.ty.ui_medium
            },
        }
    }
}
