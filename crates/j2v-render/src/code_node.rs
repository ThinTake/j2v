use std::collections::HashMap;
use std::sync::OnceLock;

use j2v_types::style::Style;
use skia_safe::{
    Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect,
};
use syntect::easy::HighlightLines;
use syntect::highlighting::ThemeSet;
use syntect::parsing::SyntaxSet;

use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_text_paragraph, TextRenderParams};

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();
static THEME_SET: OnceLock<ThemeSet> = OnceLock::new();

fn get_syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

fn get_theme_set() -> &'static ThemeSet {
    THEME_SET.get_or_init(ThemeSet::load_defaults)
}

pub fn render_code_node(
    canvas: &Canvas,
    rect: Rect,
    code: &str,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    font_registry: &FontRegistry,
) {
    let ps = get_syntax_set();
    let ts = get_theme_set();

    let lang = attrs
        .get("language")
        .or_else(|| attrs.get("lang"))
        .and_then(|v| v.as_str())
        .unwrap_or("rust");

    let title = attrs
        .get("title")
        .or_else(|| attrs.get("filename"))
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| match lang {
            "rust" | "rs" => "main.rs",
            "ts" | "typescript" => "index.ts",
            "js" | "javascript" => "script.js",
            "py" | "python" => "app.py",
            "json" => "config.json",
            "html" => "index.html",
            "css" => "style.css",
            _ => "code",
        });

    let show_line_numbers = attrs
        .get("showLineNumbers")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    let font_size = attrs
        .get("fontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(20.0);

    let highlight_lines: Vec<usize> = attrs
        .get("highlightLines")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_u64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default();

    // 1. Draw outer code editor window
    let radius = 16.0;
    let rrect = RRect::new_rect_xy(rect, radius, radius);

    // Dark editor background
    let mut bg_paint = Paint::default();
    bg_paint.set_style(PaintStyle::Fill);
    bg_paint.set_color4f(Color4f::new(0.07, 0.09, 0.14, 0.95), None);
    bg_paint.set_anti_alias(true);
    canvas.draw_rrect(rrect, &bg_paint);

    // Subtle border
    let mut border_paint = Paint::default();
    border_paint.set_style(PaintStyle::Stroke);
    border_paint.set_stroke_width(1.2);
    border_paint.set_color4f(Color4f::new(0.2, 0.25, 0.35, 0.6), None);
    border_paint.set_anti_alias(true);
    canvas.draw_rrect(rrect, &border_paint);

    // 2. Draw window title bar
    let header_h = 44.0;
    let header_rect = Rect::from_xywh(rect.left(), rect.top(), rect.width(), header_h);
    let mut header_paint = Paint::default();
    header_paint.set_style(PaintStyle::Fill);
    header_paint.set_color4f(Color4f::new(0.05, 0.06, 0.10, 0.98), None);

    canvas.save();
    canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
    canvas.draw_rect(header_rect, &header_paint);

    // Header divider line
    let mut line_paint = Paint::default();
    line_paint.set_color4f(Color4f::new(0.2, 0.25, 0.35, 0.4), None);
    line_paint.set_stroke_width(1.0);
    canvas.draw_line(
        Point::new(rect.left(), rect.top() + header_h),
        Point::new(rect.right(), rect.top() + header_h),
        &line_paint,
    );

    // Window control buttons (Red, Yellow, Green traffic lights)
    let dot_y = rect.top() + header_h * 0.5;
    let mut dot_x = rect.left() + 20.0;
    let dot_radius = 6.0;
    let colors = [
        Color4f::new(1.0, 0.37, 0.34, 1.0), // Red
        Color4f::new(1.0, 0.74, 0.18, 1.0), // Yellow
        Color4f::new(0.15, 0.79, 0.25, 1.0), // Green
    ];

    for c in colors {
        let mut dot_paint = Paint::default();
        dot_paint.set_style(PaintStyle::Fill);
        dot_paint.set_color4f(c, None);
        dot_paint.set_anti_alias(true);
        canvas.draw_circle(Point::new(dot_x, dot_y), dot_radius, &dot_paint);
        dot_x += 18.0;
    }

    // Window title text
    let title_params = TextRenderParams {
        text: title,
        font_family: "Inter",
        font_size: 15.0,
        font_weight: 600,
        font_style: None,
        color: Color4f::new(0.6, 0.65, 0.75, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        line_height: None,
        letter_spacing: None,
        typing_progress: None,
        direction: None,
        text_decoration: None,
        foreground_shader: None,
    };
    let title_p = create_paragraph(&title_params, font_registry, 400.0);
    render_text_paragraph(canvas, &title_p, Point::new(rect.left() + 90.0, rect.top() + 12.0));

    // 3. Syntax highlight lines
    let syntax = ps
        .find_syntax_by_token(lang)
        .or_else(|| ps.find_syntax_by_extension(lang))
        .unwrap_or_else(|| ps.find_syntax_plain_text());

    let theme = &ts.themes["base16-ocean.dark"];
    let mut h = HighlightLines::new(syntax, theme);

    let line_height = font_size * 1.55;
    let gutter_w = if show_line_numbers { 56.0 } else { 20.0 };
    let code_x = rect.left() + gutter_w + 16.0;
    let start_y = rect.top() + header_h + 16.0;

    let lines: Vec<&str> = code.lines().collect();

    for (idx, line) in lines.iter().enumerate() {
        let line_num = idx + 1;
        let y = start_y + (idx as f32 * line_height);

        // Check if line exceeds available height
        if y + line_height > rect.bottom() - 10.0 {
            break;
        }

        // Highlight background band for active lines
        if highlight_lines.contains(&line_num) {
            let hl_rect = Rect::from_xywh(
                rect.left() + 2.0,
                y - 4.0,
                rect.width() - 4.0,
                line_height,
            );
            let mut hl_paint = Paint::default();
            hl_paint.set_style(PaintStyle::Fill);
            hl_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.15), None);
            canvas.draw_rect(hl_rect, &hl_paint);

            // Left highlight accent bar
            let bar_rect = Rect::from_xywh(rect.left() + 2.0, y - 4.0, 3.5, line_height);
            let mut bar_paint = Paint::default();
            bar_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 1.0), None);
            canvas.draw_rect(bar_rect, &bar_paint);
        }

        // Draw line number
        if show_line_numbers {
            let num_color = if highlight_lines.contains(&line_num) {
                Color4f::new(0.8, 0.85, 0.95, 0.9)
            } else {
                Color4f::new(0.35, 0.4, 0.5, 0.6)
            };
            let num_str = format!("{:>3}", line_num);
            let num_params = TextRenderParams {
                text: &num_str,
                font_family: "Inter",
                font_size: font_size * 0.85,
                font_weight: 500,
                font_style: None,
                color: num_color,
                text_align: skia_safe::textlayout::TextAlign::Right,
                line_height: None,
                letter_spacing: None,
                typing_progress: None,
                direction: None,
                text_decoration: None,
                foreground_shader: None,
            };
            let num_p = create_paragraph(&num_params, font_registry, gutter_w);
            render_text_paragraph(canvas, &num_p, Point::new(rect.left() + 10.0, y + 2.0));
        }

        // Tokenize and render code line
        let ranges = h.highlight_line(line, ps).unwrap_or_default();
        let mut cur_x = code_x;

        for (style, text) in ranges {
            let fg = style.foreground;
            let token_color = Color4f::new(
                fg.r as f32 / 255.0,
                fg.g as f32 / 255.0,
                fg.b as f32 / 255.0,
                1.0,
            );

            let token_params = TextRenderParams {
                text,
                font_family: "Inter",
                font_size,
                font_weight: 500,
                font_style: None,
                color: token_color,
                text_align: skia_safe::textlayout::TextAlign::Left,
                line_height: None,
                letter_spacing: None,
                typing_progress: None,
                direction: None,
                text_decoration: None,
                foreground_shader: None,
            };

            let p = create_paragraph(&token_params, font_registry, 2000.0);
            render_text_paragraph(canvas, &p, Point::new(cur_x, y));
            cur_x += p.max_intrinsic_width();
        }
    }

    canvas.restore();
}
