use std::collections::HashMap;
use std::sync::OnceLock;

use j2v_types::style::{FontStyle, Style};
use lumis::highlight::highlight_iter;
use lumis::languages::Language;
use lumis::themes::{self, Theme};
use skia_safe::{Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect};

use crate::asset_fonts::{DEFAULT_MONO, DEFAULT_SANS};
use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_text_paragraph, TextRenderParams};

/// Neovim theme used for code tokens. Overridable per node via the `theme` attr.
pub const DEFAULT_CODE_THEME: &str = "onedark";
/// Foreground for unstyled spans (onedark `fg`).
const DEFAULT_CODE_FG: Color4f = Color4f::new(0xAB as f32 / 255.0, 0xB2 as f32 / 255.0, 0xBF as f32 / 255.0, 1.0);

static DEFAULT_THEME: OnceLock<Theme> = OnceLock::new();

fn default_theme() -> Theme {
    DEFAULT_THEME
        .get_or_init(|| {
            themes::get(DEFAULT_CODE_THEME).expect("bundled lumis theme 'onedark' must exist")
        })
        .clone()
}

/// Maps the `language`/`lang` attr to a lumis `Language`.
/// lumis `FromStr` covers names, aliases and extensions (`rs`, `ts`, `tsx`,
/// `jsx` -> JavaScript, `sh`, `yml`, `md`, ...). Unknown values fall back to
/// `PlainText` (renders in the default foreground, no error).
pub fn resolve_language(lang: &str) -> Language {
    lang.trim()
        .trim_start_matches('.')
        .to_lowercase()
        .parse::<Language>()
        .unwrap_or(Language::PlainText)
}

fn resolve_theme(attrs: &HashMap<String, serde_json::Value>) -> Theme {
    attrs
        .get("theme")
        .and_then(|v| v.as_str())
        .and_then(|name| themes::get(name).ok())
        .unwrap_or_else(default_theme)
}

/// Parses `#rrggbb` / `#rgb` into a Skia color.
pub fn parse_hex_color(s: &str) -> Option<Color4f> {
    let hex = s.strip_prefix('#')?;
    let (r, g, b) = match hex.len() {
        6 => (
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
        ),
        3 => {
            let n = |i: usize| {
                let d = u8::from_str_radix(&hex[i..i + 1], 16).ok()?;
                Some(d * 16 + d)
            };
            (n(0)?, n(1)?, n(2)?)
        }
        _ => return None,
    };
    Some(Color4f::new(
        r as f32 / 255.0,
        g as f32 / 255.0,
        b as f32 / 255.0,
        1.0,
    ))
}

#[derive(Debug, Clone)]
pub struct CodeToken {
    pub text: String,
    pub color: Color4f,
    pub bold: bool,
    pub italic: bool,
}

/// Highlights the whole block once via tree-sitter, returning flat styled spans.
/// Adjacent spans with identical style are merged to keep paragraph count low.
/// On highlighter failure, falls back to a single default-color span.
pub fn highlight_code(code: &str, lang: Language, theme: &Theme) -> Vec<CodeToken> {
    if code.is_empty() {
        return Vec::new();
    }
    let mut tokens: Vec<CodeToken> = Vec::new();
    let result = highlight_iter(code, lang, Some(theme.clone()), |text, _lang, _range, _scope, style| {
        let color = style
            .fg
            .as_ref()
            .map(|c| c.to_string())
            .and_then(|s| parse_hex_color(&s))
            .unwrap_or(DEFAULT_CODE_FG);
        let bold = style.bold;
        let italic = style.italic;
        if let Some(last) = tokens.last_mut() {
            if last.color == color && last.bold == bold && last.italic == italic {
                last.text.push_str(text);
                return Ok::<(), std::io::Error>(());
            }
        }
        tokens.push(CodeToken {
            text: text.to_string(),
            color,
            bold,
            italic,
        });
        Ok::<(), std::io::Error>(())
    });
    if result.is_err() || tokens.is_empty() {
        return vec![CodeToken {
            text: code.to_string(),
            color: DEFAULT_CODE_FG,
            bold: false,
            italic: false,
        }];
    }
    tokens
}

/// Splits flat highlight spans at newlines into per-line token runs,
/// mirroring `str::lines()` (trailing newline produces no extra line).
fn split_tokens_per_line(tokens: &[CodeToken]) -> Vec<Vec<CodeToken>> {
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<Vec<CodeToken>> = vec![Vec::new()];
    for tok in tokens {
        let mut parts = tok.text.split('\n').peekable();
        while let Some(part) = parts.next() {
            if !part.is_empty() {
                lines.last_mut().unwrap().push(CodeToken {
                    text: part.to_string(),
                    color: tok.color,
                    bold: tok.bold,
                    italic: tok.italic,
                });
            }
            if parts.peek().is_some() {
                lines.push(Vec::new());
            }
        }
    }
    // Mirror `str::lines()`: a trailing newline terminates the last line
    // instead of starting a new empty one.
    if lines.len() > 1 && lines.last().is_some_and(Vec::is_empty) {
        lines.pop();
    }
    lines
}

fn default_title_for_lang(lang: &str) -> &'static str {
    match lang {
        "rust" | "rs" => "main.rs",
        "ts" | "typescript" | "tsx" | "mts" | "cts" => "index.ts",
        "js" | "javascript" | "jsx" | "mjs" | "cjs" => "script.js",
        "py" | "python" => "app.py",
        "json" => "config.json",
        "toml" => "Cargo.toml",
        "yaml" | "yml" => "config.yaml",
        "sh" | "bash" | "zsh" => "run.sh",
        "html" => "index.html",
        "css" | "scss" => "style.css",
        "svelte" => "App.svelte",
        "vue" => "App.vue",
        "go" => "main.go",
        "sql" => "query.sql",
        "md" | "markdown" => "README.md",
        "c" | "h" => "main.c",
        "cpp" | "cc" | "hpp" => "main.cpp",
        "java" => "Main.java",
        "swift" => "main.swift",
        "kotlin" | "kt" => "Main.kt",
        "zig" => "main.zig",
        "ruby" | "rb" => "app.rb",
        "php" => "index.php",
        "lua" => "main.lua",
        "xml" | "svg" => "data.xml",
        "dockerfile" => "Dockerfile",
        _ => "code",
    }
}

pub fn render_code_node(
    canvas: &Canvas,
    rect: Rect,
    code: &str,
    attrs: &HashMap<String, serde_json::Value>,
    _style: Option<&Style>,
    font_registry: &FontRegistry,
) {
    let lang_attr = attrs
        .get("language")
        .or_else(|| attrs.get("lang"))
        .and_then(|v| v.as_str())
        .unwrap_or("rust");
    let lang_key = lang_attr.trim().trim_start_matches('.').to_lowercase();
    let language = resolve_language(&lang_key);
    let theme = resolve_theme(attrs);

    let title = attrs
        .get("title")
        .or_else(|| attrs.get("filename"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default_title_for_lang(&lang_key).to_string());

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
        text: &title,
        font_family: DEFAULT_SANS,
        font_size: 15.0,
        font_weight: 600,
        color: Color4f::new(0.6, 0.65, 0.75, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    let title_p = create_paragraph(&title_params, font_registry, 400.0);
    render_text_paragraph(canvas, &title_p, Point::new(rect.left() + 90.0, rect.top() + 12.0));

    // 3. Tree-sitter highlight (whole block, split into per-line runs)
    let tokens = highlight_code(code, language, &theme);
    let lines = split_tokens_per_line(&tokens);

    let line_height = font_size * 1.55;
    let gutter_w = if show_line_numbers { 56.0 } else { 20.0 };
    // Numbers right-align 14px inside the gutter; code starts 14px after it,
    // leaving a ~28px breathing gap between digits and code.
    let gutter_pad = 14.0;
    let code_x = rect.left() + gutter_w + gutter_pad;
    let start_y = rect.top() + header_h + 16.0;

    for (idx, line_tokens) in lines.iter().enumerate() {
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
                font_family: DEFAULT_MONO,
                font_size: font_size * 0.85,
                font_weight: 500,
                color: num_color,
                text_align: skia_safe::textlayout::TextAlign::Right,
                ..Default::default()
            };
            let num_p = create_paragraph(&num_params, font_registry, gutter_w - 6.0 - gutter_pad);
            render_text_paragraph(canvas, &num_p, Point::new(rect.left() + 6.0, y + 2.0));
        }

        // Render highlighted token runs
        let mut cur_x = code_x;
        for tok in line_tokens {
            let token_params = TextRenderParams {
                text: &tok.text,
                font_family: DEFAULT_MONO,
                font_size,
                font_weight: if tok.bold { 700 } else { 500 },
                font_style: if tok.italic {
                    Some(FontStyle::Italic)
                } else {
                    None
                },
                color: tok.color,
                text_align: skia_safe::textlayout::TextAlign::Left,
                ..Default::default()
            };

            let p = create_paragraph(&token_params, font_registry, 2000.0);
            render_text_paragraph(canvas, &p, Point::new(cur_x, y));
            cur_x += p.max_intrinsic_width();
        }
    }

    canvas.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_language_aliases_and_extensions() {
        assert_eq!(resolve_language("rust"), Language::Rust);
        assert_eq!(resolve_language("rs"), Language::Rust);
        assert_eq!(resolve_language("typescript"), Language::TypeScript);
        assert_eq!(resolve_language("ts"), Language::TypeScript);
        assert_eq!(resolve_language("tsx"), Language::Tsx);
        assert_eq!(resolve_language("jsx"), Language::JavaScript);
        assert_eq!(resolve_language("py"), Language::Python);
        assert_eq!(resolve_language("toml"), Language::Toml);
        assert_eq!(resolve_language("svelte"), Language::Svelte);
        assert_eq!(resolve_language("sh"), Language::Bash);
        assert_eq!(resolve_language(".rs"), Language::Rust);
        assert_eq!(resolve_language("COBOL-gibberish"), Language::PlainText);
    }

    #[test]
    fn test_parse_hex_color() {
        let c = parse_hex_color("#c678dd").unwrap();
        assert!((c.r - 0xc6 as f32 / 255.0).abs() < 1e-3);
        assert!((c.g - 0x78 as f32 / 255.0).abs() < 1e-3);
        assert!((c.b - 0xdd as f32 / 255.0).abs() < 1e-3);
        assert!(parse_hex_color("not-a-color").is_none());
        assert!(parse_hex_color("#12345").is_none());
    }

    #[test]
    fn test_highlight_code_multicolor_and_deterministic() {
        let theme = default_theme();
        let code = "fn main() {\n    println!(\"hi\"); // comment\n}\n";
        let a = highlight_code(code, Language::Rust, &theme);
        let b = highlight_code(code, Language::Rust, &theme);
        assert!(a.len() > 3, "expected multiple styled spans, got {}", a.len());
        let rejoined: String = a.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(rejoined, code, "spans must losslessly cover the source");
        assert!(a.iter().any(|t| t.color != DEFAULT_CODE_FG));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(x.text, y.text);
            assert_eq!(x.color, y.color);
        }
    }

    #[test]
    fn test_highlight_code_typescript_and_fallback() {
        let theme = default_theme();
        let ts = highlight_code("const x: number = 1;", Language::TypeScript, &theme);
        assert!(ts.len() > 1);
        let rejoined: String = ts.iter().map(|t| t.text.as_str()).collect();
        assert_eq!(rejoined, "const x: number = 1;");

        let plain = highlight_code("fn main() {}", Language::PlainText, &theme);
        assert!(!plain.is_empty());
        assert!(plain.iter().all(|t| t.color == DEFAULT_CODE_FG));
    }

    #[test]
    fn test_split_tokens_per_line_matches_str_lines() {
        let theme = default_theme();
        for code in [
            "fn main() {\n    let x = 1;\n}\n",
            "no trailing newline",
            "blank\n\nline",
            "a\n\n",
            "\n",
        ] {
            let lang = if code.contains("fn main") {
                Language::Rust
            } else {
                Language::PlainText
            };
            let tokens = highlight_code(code, lang, &theme);
            let lines = split_tokens_per_line(&tokens);
            assert_eq!(lines.len(), code.lines().count(), "code: {code:?}");
            for (line_tokens, expected) in lines.iter().zip(code.lines()) {
                let rejoined: String = line_tokens.iter().map(|t| t.text.as_str()).collect();
                assert_eq!(rejoined, expected, "code: {code:?}");
            }
        }
        assert!(split_tokens_per_line(&[]).is_empty());
    }
}
