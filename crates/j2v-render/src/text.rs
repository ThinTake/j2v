use skia_safe::font_style::{Slant, Weight};
use skia_safe::textlayout::{Paragraph, ParagraphBuilder, ParagraphStyle, TextAlign, TextStyle};
use skia_safe::{Canvas, Color4f, FontStyle as SkFontStyle, Point};
use crate::fonts::FontRegistry;

#[derive(Debug, Clone)]
pub struct TextRenderParams<'a> {
    pub text: &'a str,
    pub font_family: &'a str,
    pub font_size: f32,
    pub font_weight: u16,
    pub font_style: Option<j2v_types::style::FontStyle>,
    pub color: Color4f,
    pub text_align: TextAlign,
    pub line_height: Option<f32>,
    pub letter_spacing: Option<f32>,
    pub typing_progress: Option<f32>,
}

pub fn create_paragraph(
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    max_width: f32,
) -> Paragraph {
    let mut para_style = ParagraphStyle::new();
    para_style.set_text_align(params.text_align);

    let slant = match params.font_style {
        Some(j2v_types::style::FontStyle::Italic) | Some(j2v_types::style::FontStyle::Oblique) => {
            Slant::Italic
        }
        _ => Slant::Upright,
    };

    let families = [
        params.font_family,
        "Noto Color Emoji",
        "Apple Color Emoji",
        "Segoe UI Emoji",
        "DejaVu Sans",
        "sans-serif",
    ];
    let mut base_text_style = TextStyle::new();
    base_text_style.set_font_size(params.font_size);
    base_text_style.set_color(params.color.to_color());
    base_text_style.set_font_families(&families);
    base_text_style.set_font_style(SkFontStyle::new(
        Weight::from(params.font_weight as i32),
        skia_safe::font_style::Width::NORMAL,
        slant,
    ));

    if let Some(spacing) = params.letter_spacing {
        base_text_style.set_letter_spacing(spacing);
    }
    if let Some(lh) = params.line_height {
        base_text_style.set_height(lh);
        base_text_style.set_height_override(true);
    }

    para_style.set_text_style(&base_text_style);

    let mut builder = ParagraphBuilder::new(&para_style, font_registry.collection.clone());

    // Determine effective text based on typing progress if present
    let text_to_format = if let Some(prog) = params.typing_progress {
        let chars: Vec<char> = params.text.chars().collect();
        let count = ((chars.len() as f32) * prog.clamp(0.0, 1.0)).round() as usize;
        let mut s: String = chars[..count.min(chars.len())].iter().collect();
        if prog < 1.0 {
            s.push('|');
        }
        s
    } else {
        params.text.to_string()
    };

    build_styled_spans(&mut builder, &text_to_format, &base_text_style, params.font_family);

    let mut paragraph = builder.build();
    paragraph.layout(max_width);
    paragraph
}

pub fn render_text_paragraph(
    canvas: &Canvas,
    paragraph: &Paragraph,
    origin: Point,
) {
    paragraph.paint(canvas, origin);
}

fn build_styled_spans(
    builder: &mut ParagraphBuilder,
    raw_content: &str,
    base_style: &TextStyle,
    font_family: &str,
) {
    // If there are no HTML tags, fast path
    if !raw_content.contains('<') {
        builder.add_text(raw_content);
        return;
    }

    let mut bold = false;
    let mut italic = false;
    let mut current_slice = String::new();

    let mut chars = raw_content.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            if !current_slice.is_empty() {
                builder.add_text(&current_slice);
                current_slice.clear();
            }

            let mut tag_name = String::new();
            let mut is_closing = false;
            if chars.peek() == Some(&'/') {
                is_closing = true;
                chars.next();
            }
            let mut found_closing_gt = false;
            while let Some(&tc) = chars.peek() {
                if tc == '>' {
                    chars.next();
                    found_closing_gt = true;
                    break;
                }
                tag_name.push(tc);
                chars.next();
            }

            if found_closing_gt {
                match tag_name.trim().to_lowercase().as_str() {
                    "b" | "strong" => {
                        bold = !is_closing;
                        apply_span_style(builder, base_style, font_family, bold, italic);
                    }
                    "i" | "em" => {
                        italic = !is_closing;
                        apply_span_style(builder, base_style, font_family, bold, italic);
                    }
                    "br" => {
                        builder.add_text("\n");
                    }
                    _ => {
                        let prefix = if is_closing { "</" } else { "<" };
                        builder.add_text(&format!("{}{}>", prefix, tag_name));
                    }
                }
            } else {
                let prefix = if is_closing { "</" } else { "<" };
                builder.add_text(&format!("{}{}", prefix, tag_name));
            }
        } else {
            current_slice.push(c);
        }
    }

    if !current_slice.is_empty() {
        builder.add_text(&current_slice);
    }
}

fn apply_span_style(
    builder: &mut ParagraphBuilder,
    base: &TextStyle,
    font_family: &str,
    bold: bool,
    italic: bool,
) {
    let families = [
        font_family,
        "Noto Color Emoji",
        "Apple Color Emoji",
        "Segoe UI Emoji",
        "DejaVu Sans",
        "sans-serif",
    ];
    let mut span_style = base.clone();
    let weight = if bold { Weight::BOLD } else { Weight::NORMAL };
    let slant = if italic { Slant::Italic } else { Slant::Upright };
    span_style.set_font_families(&families);
    span_style.set_font_style(SkFontStyle::new(weight, skia_safe::font_style::Width::NORMAL, slant));
    builder.push_style(&span_style);
}
