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
    pub direction: Option<j2v_types::style::Direction>,
    pub text_decoration: Option<j2v_types::style::TextDecoration>,
    pub foreground_shader: Option<skia_safe::Shader>,
}

pub fn create_paragraph(
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    max_width: f32,
) -> Paragraph {
    let mut para_style = ParagraphStyle::new();
    para_style.set_text_align(params.text_align);

    let text_dir = match params.direction {
        Some(j2v_types::style::Direction::Rtl) => skia_safe::textlayout::TextDirection::RTL,
        _ => skia_safe::textlayout::TextDirection::LTR,
    };
    para_style.set_text_direction(text_dir);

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
    if let Some(ref shader) = params.foreground_shader {
        let mut fg_paint = skia_safe::Paint::default();
        fg_paint.set_shader(shader.clone());
        fg_paint.set_dither(true);
        fg_paint.set_anti_alias(true);
        base_text_style.set_foreground_paint(&fg_paint);
    } else {
        base_text_style.set_color(params.color.to_color());
    }
    base_text_style.set_font_families(&families);
    base_text_style.set_font_style(SkFontStyle::new(
        Weight::from(params.font_weight as i32),
        skia_safe::font_style::Width::NORMAL,
        slant,
    ));

    if let Some(dec) = params.text_decoration {
        match dec {
            j2v_types::style::TextDecoration::Underline => {
                base_text_style.set_decoration_type(skia_safe::textlayout::TextDecoration::UNDERLINE);
            }
            j2v_types::style::TextDecoration::LineThrough => {
                base_text_style.set_decoration_type(skia_safe::textlayout::TextDecoration::LINE_THROUGH);
            }
            j2v_types::style::TextDecoration::Overline => {
                base_text_style.set_decoration_type(skia_safe::textlayout::TextDecoration::OVERLINE);
            }
            j2v_types::style::TextDecoration::None => {
                base_text_style.set_decoration_type(skia_safe::textlayout::TextDecoration::NO_DECORATION);
            }
        }
    }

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

#[derive(Debug, Clone)]
struct ActiveSpanState {
    bold: bool,
    italic: bool,
    underline: bool,
    line_through: bool,
    color: Option<Color4f>,
}

fn build_styled_spans(
    builder: &mut ParagraphBuilder,
    raw_content: &str,
    base_style: &TextStyle,
    font_family: &str,
) {
    if !raw_content.contains('<') {
        builder.add_text(raw_content);
        return;
    }

    let mut state_stack = vec![ActiveSpanState {
        bold: false,
        italic: false,
        underline: false,
        line_through: false,
        color: None,
    }];

    let mut current_slice = String::new();
    let mut chars = raw_content.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '<' {
            if !current_slice.is_empty() {
                builder.add_text(&current_slice);
                current_slice.clear();
            }

            let mut tag_content = String::new();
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
                tag_content.push(tc);
                chars.next();
            }

            if found_closing_gt {
                let tag_trimmed = tag_content.trim();
                let tag_name = tag_trimmed
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_lowercase();

                if is_closing {
                    match tag_name.as_str() {
                        "b" | "strong" | "i" | "em" | "u" | "s" | "del" | "strike" | "mark" | "span" => {
                            if state_stack.len() > 1 {
                                state_stack.pop();
                                builder.pop();
                            }
                        }
                        _ => {
                            builder.add_text(&format!("</{}>", tag_content));
                        }
                    }
                } else {
                    match tag_name.as_str() {
                        "br" | "br/" => {
                            builder.add_text("\n");
                        }
                        "b" | "strong" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.bold = true;
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        "i" | "em" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.italic = true;
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        "u" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.underline = true;
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        "s" | "del" | "strike" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.line_through = true;
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        "mark" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.color = Some(Color4f::new(0.99, 0.94, 0.54, 1.0));
                            next_state.bold = true;
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        "span" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        _ => {
                            builder.add_text(&format!("<{}>", tag_content));
                        }
                    }
                }
            } else {
                let prefix = if is_closing { "</" } else { "<" };
                builder.add_text(&format!("{}{}", prefix, tag_content));
            }
        } else {
            current_slice.push(c);
        }
    }

    if !current_slice.is_empty() {
        builder.add_text(&current_slice);
    }
}

fn parse_tag_color(raw_tag: &str) -> Option<Color4f> {
    if let Some(idx) = raw_tag.find("color=") {
        let after = raw_tag[idx + 6..].trim_start();
        if let Some(q) = after.chars().next() {
            if q == '"' || q == '\'' {
                let inner = &after[1..];
                if let Some(end_q) = inner.find(q) {
                    let col_str = &inner[..end_q];
                    return j2v_types::values::Color::from_hex(col_str)
                        .or_else(|| j2v_types::values::Color::from_rgb_str(col_str))
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a));
                }
            }
        }
    }
    if let Some(s_idx) = raw_tag.find("style=") {
        let after_s = raw_tag[s_idx + 6..].trim_start();
        if let Some(q) = after_s.chars().next() {
            if q == '"' || q == '\'' {
                let inner_s = &after_s[1..];
                if let Some(end_q) = inner_s.find(q) {
                    let css_style = &inner_s[..end_q];
                    for decl in css_style.split(';') {
                        if let Some((k, v)) = decl.split_once(':') {
                            if k.trim().eq_ignore_ascii_case("color") {
                                let col_str = v.trim();
                                return j2v_types::values::Color::from_hex(col_str)
                                    .or_else(|| j2v_types::values::Color::from_rgb_str(col_str))
                                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a));
                            }
                        }
                    }
                }
            }
        }
    }
    None
}

fn apply_span_style(
    builder: &mut ParagraphBuilder,
    base: &TextStyle,
    font_family: &str,
    state: &ActiveSpanState,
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
    let weight = if state.bold { Weight::BOLD } else { Weight::NORMAL };
    let slant = if state.italic { Slant::Italic } else { Slant::Upright };
    span_style.set_font_families(&families);
    span_style.set_font_style(SkFontStyle::new(weight, skia_safe::font_style::Width::NORMAL, slant));

    let mut dec = skia_safe::textlayout::TextDecoration::NO_DECORATION;
    if state.underline {
        dec |= skia_safe::textlayout::TextDecoration::UNDERLINE;
    }
    if state.line_through {
        dec |= skia_safe::textlayout::TextDecoration::LINE_THROUGH;
    }
    span_style.set_decoration_type(dec);

    if let Some(c) = state.color {
        span_style.set_color(c.to_color());
    }

    builder.push_style(&span_style);
}
