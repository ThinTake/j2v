use std::collections::HashMap;
use std::sync::OnceLock;

use j2v_timeline::query::ActiveNodeState;
use j2v_types::style::Style;
use lumis::highlight::highlight_iter;
use lumis::languages::Language;
use lumis::themes::{self, Theme};
use skia_safe::{
    textlayout::Paragraph, Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect,
};

use crate::asset_fonts::{DEFAULT_MONO, DEFAULT_SANS};
use crate::fonts::FontRegistry;
use crate::text::{create_paragraph, render_text_paragraph, TextRenderParams};

/// Neovim theme used for code tokens. Overridable per node via the `theme` attr.
pub const DEFAULT_CODE_THEME: &str = "onedark";
/// Foreground for unstyled spans (onedark `fg`).
const DEFAULT_CODE_FG: Color4f = Color4f::new(0xAB as f32 / 255.0, 0xB2 as f32 / 255.0, 0xBF as f32 / 255.0, 1.0);
/// Typing cursor color.
const CURSOR_FG: Color4f = Color4f::new(0.89, 0.91, 0.94, 1.0);
/// Default typewriter speed (chars per second).
const DEFAULT_TYPING_SPEED: f64 = 40.0;
/// Default animated-scroll duration (seconds).
const DEFAULT_SCROLL_DURATION: f64 = 3.0;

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

pub fn color_to_hex(c: Color4f) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// Escapes raw code text for embedding in the inline-markup understood by
/// `create_paragraph` (`<span>`, `<b>`, `<i>`).
pub fn escape_markup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
    out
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

/// Renders one source line's token runs as inline markup for `create_paragraph`.
pub fn line_markup(line_tokens: &[CodeToken]) -> String {
    let mut out = String::new();
    for tok in line_tokens {
        let mut open = String::new();
        let mut close = String::new();
        if tok.color != DEFAULT_CODE_FG {
            open.push_str(&format!("<span color=\"{}\">", color_to_hex(tok.color)));
            close = format!("</span>{}", close);
        }
        if tok.bold {
            open.push_str("<b>");
            close = format!("</b>{}", close);
        }
        if tok.italic {
            open.push_str("<i>");
            close = format!("</i>{}", close);
        }
        out.push_str(&open);
        out.push_str(&escape_markup(&tok.text));
        out.push_str(&close);
    }
    out
}

/// Gutter width for the line-number column: fits the widest number for
/// `total_lines` with breathing room, floored at the classic 56px so small
/// files look unchanged. Noto Sans Mono digit advance ≈ 0.62 × size.
pub fn gutter_width_for(total_lines: usize, font_size: f32) -> f32 {
    let digits = total_lines.max(1).to_string().len() as f32;
    let num_size = font_size * 0.85;
    (6.0 + digits * num_size * 0.62 + 14.0).max(56.0)
}

fn attr_secs(attrs: &HashMap<String, serde_json::Value>, key: &str, default: f64) -> f64 {
    attrs
        .get(key)
        .map(|v| {
            if let Some(n) = v.as_f64() {
                n
            } else if let Some(s) = v.as_str() {
                j2v_animation::interpolate::parse_time_secs(s, 30.0) as f64
            } else {
                default
            }
        })
        .unwrap_or(default)
}

fn attr_u64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<u64> {
    attrs.get(key).and_then(|v| {
        v.as_u64().or_else(|| {
            v.as_str()
                .and_then(|s| s.trim().parse::<u64>().ok())
        })
    })
}

fn attr_bool(attrs: &HashMap<String, serde_json::Value>, key: &str, default: bool) -> bool {
    attrs.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

/// First visible source line as a 1-based float (fraction = smooth Amos pixel
/// offset in nominal row units). Static `startLine` unless an animated scroll
/// (`scrollFrom`/`scrollTo` over `scrollDelay`/`scrollDuration`) is authored.
pub fn scroll_first_visible(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
    total_lines: usize,
) -> f32 {
    let total = total_lines.max(1) as f64;
    let start = attr_u64(attrs, "startLine").unwrap_or(1) as f64;
    let has_scroll = attrs.contains_key("scrollFrom") || attrs.contains_key("scrollTo");
    if !has_scroll {
        return start.clamp(1.0, total) as f32;
    }
    let from = attr_u64(attrs, "scrollFrom").map(|v| v as f64).unwrap_or(start);
    let to = attr_u64(attrs, "scrollTo").map(|v| v as f64).unwrap_or(from);
    let delay = attr_secs(attrs, "scrollDelay", 0.0);
    let duration = attr_secs(attrs, "scrollDuration", DEFAULT_SCROLL_DURATION).max(0.001);
    let t = ((local_time - delay) / duration).clamp(0.0, 1.0);
    (from + (to - from) * t).clamp(1.0, total) as f32
}

/// Truncates per-line token runs to a typewriter budget (chars). Returns the
/// visible lines plus the source-line index holding the cursor, if typing is
/// still in progress. Char-based (not byte-based) so multibyte text survives.
pub fn apply_typing(
    lines: Vec<Vec<CodeToken>>,
    budget_chars: f32,
) -> (Vec<Vec<CodeToken>>, Option<usize>) {
    let mut remaining = budget_chars.max(0.0);
    let total = lines.len();
    let mut out: Vec<Vec<CodeToken>> = Vec::with_capacity(total);
    for (idx, line) in lines.into_iter().enumerate() {
        if remaining <= 0.0 {
            // Budget exhausted: this and all following lines stay hidden,
            // and the cursor lives on this line.
            while out.len() < total {
                out.push(Vec::new());
            }
            return (out, Some(idx));
        }
        let mut kept: Vec<CodeToken> = Vec::new();
        let mut line_done = true;
        for tok in line {
            if remaining <= 0.0 {
                line_done = false;
                break;
            }
            let chars: Vec<char> = tok.text.chars().collect();
            if remaining >= chars.len() as f32 {
                remaining -= chars.len() as f32;
                kept.push(tok);
            } else {
                let take = remaining.floor() as usize;
                remaining = 0.0;
                line_done = false;
                if take > 0 {
                    kept.push(CodeToken {
                        text: chars[..take].iter().collect(),
                        color: tok.color,
                        bold: tok.bold,
                        italic: tok.italic,
                    });
                }
                break;
            }
        }
        // Trailing newline of a fully-revealed line costs one char of budget.
        if line_done {
            remaining -= 1.0;
        }
        out.push(kept);
        if !line_done {
            return (out, Some(idx));
        }
    }
    (out, None)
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
    active_state: Option<&ActiveNodeState>,
) {
    let lang_attr = attrs
        .get("language")
        .or_else(|| attrs.get("lang"))
        .and_then(|v| v.as_str())
        .unwrap_or("rust");
    let lang_key = lang_attr.trim().trim_start_matches('.').to_lowercase();
    let language = resolve_language(&lang_key);
    let theme = resolve_theme(attrs);

    // Without a clock (unit tests, static previews) render the final state:
    // typing fully revealed, animated scrolls settled.
    let local_time = active_state.map(|s| s.local_time).unwrap_or(f64::INFINITY);

    let title = attrs
        .get("title")
        .or_else(|| attrs.get("filename"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default_title_for_lang(&lang_key).to_string());

    let show_line_numbers = attr_bool(attrs, "showLineNumbers", true);
    let wrap = attr_bool(attrs, "wrap", true);
    let show_scrollbar = attr_bool(attrs, "showScrollbar", true);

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
    let all_lines = split_tokens_per_line(&tokens);
    let total_lines = all_lines.len();

    // 4. Typing animation: reveal chars over time, cursor on the active line.
    // Static renders (no clock) show the final state.
    let typing = attr_bool(attrs, "typing", false);
    let has_explicit_scroll = attrs.contains_key("startLine")
        || attrs.contains_key("scrollFrom")
        || attrs.contains_key("scrollTo");
    let (mut lines, mut cursor_line) = if typing && local_time.is_finite() {
        let delay = attr_secs(attrs, "typingDelay", 0.0);
        let speed = attrs
            .get("typingSpeed")
            .and_then(|v| v.as_f64())
            .unwrap_or(DEFAULT_TYPING_SPEED);
        let budget = ((local_time - delay) * speed) as f32;
        apply_typing(all_lines, budget)
    } else {
        (all_lines, None)
    };
    // Typing finished (or static): no cursor.
    if typing && local_time.is_finite() {
        let total_chars: f64 = lines
            .iter()
            .flatten()
            .map(|t| t.text.chars().count() as f64)
            .sum();
        let delay = attr_secs(attrs, "typingDelay", 0.0);
        let speed = attrs
            .get("typingSpeed")
            .and_then(|v| v.as_f64())
            .unwrap_or(DEFAULT_TYPING_SPEED);
        if (local_time - delay) * speed >= total_chars + total_lines as f64 {
            cursor_line = None;
        }
    } else {
        cursor_line = None;
    }
    // Blinking cursor: visible ~60% of each half-second cycle.
    let cursor_on = cursor_line.is_some() && (local_time * 2.0).fract() < 0.6;
    if cursor_on {
        if let Some(idx) = cursor_line {
            if let Some(line) = lines.get_mut(idx) {
                line.push(CodeToken {
                    text: "|".to_string(),
                    color: CURSOR_FG,
                    bold: true,
                    italic: false,
                });
            }
        }
    }

    let line_height = font_size * 1.55;
    let gutter_w = if show_line_numbers {
        gutter_width_for(total_lines, font_size)
    } else {
        20.0
    };
    // Numbers right-align 14px inside the gutter; code starts 14px after it.
    let gutter_pad = 14.0;
    let code_x = rect.left() + gutter_w + gutter_pad;
    let code_width = (rect.width() - gutter_w - gutter_pad - 16.0).max(40.0);
    let layout_width = if wrap { code_width } else { 100_000.0 };
    let start_y = rect.top() + header_h + 16.0;
    let avail_bottom = rect.bottom() - 10.0;
    let avail_h = (avail_bottom - start_y).max(line_height);

    // 5. Lay out every line (one paragraph each) for heights + scrollbar math.
    struct LaidLine {
        para: Paragraph,
        height: f32,
    }
    let mut laid: Vec<LaidLine> = Vec::with_capacity(lines.len().max(1));
    for line_tokens in &lines {
        let markup = line_markup(line_tokens);
        let params = TextRenderParams {
            text: &markup,
            font_family: DEFAULT_MONO,
            font_size,
            font_weight: 500,
            color: DEFAULT_CODE_FG,
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: Some(1.55),
            ..Default::default()
        };
        let para = create_paragraph(&params, font_registry, layout_width);
        let height = para.height().max(line_height);
        laid.push(LaidLine { para, height });
    }
    // Prefix sums of row tops for scroll math.
    let mut tops: Vec<f32> = Vec::with_capacity(laid.len() + 1);
    tops.push(0.0);
    for l in &laid {
        tops.push(tops.last().unwrap() + l.height);
    }
    let total_h = *tops.last().unwrap_or(&0.0);

    // 6. Scroll position (1-based float). Typing auto-follows the cursor when
    // the author didn't set an explicit scroll.
    let mut first = scroll_first_visible(attrs, local_time, total_lines.max(1));
    if !has_explicit_scroll {
        if let Some(cur) = cursor_line {
            if !laid.is_empty() {
                let first_idx = (first.floor() as usize).clamp(1, laid.len()).saturating_sub(1);
                let cursor_bottom = tops.get(cur + 1).copied().unwrap_or(total_h);
                let window_top = tops.get(first_idx).copied().unwrap_or(0.0);
                if cursor_bottom - window_top > avail_h {
                    // Advance just enough to bring the cursor into view.
                    let mut idx = first_idx;
                    while idx < cur && cursor_bottom - tops[idx] > avail_h {
                        idx += 1;
                    }
                    first = (idx + 1) as f32;
                }
            }
        }
    }
    let first_int = ((first.floor() as usize).clamp(1, laid.len().max(1))).saturating_sub(1);
    let frac = (first - first.floor()).clamp(0.0, 0.999);
    let mut skip_px = tops.get(first_int).copied().unwrap_or(0.0) + frac * line_height;

    // 7. Draw the visible window. Rows partially above the top clip cleanly
    // via the window rrect clip (smooth pixel scrolling).
    let digits = total_lines.max(1).to_string().len();
    let mut cur_y = start_y;
    let mut skip = skip_px;
    for (idx, laid_line) in laid.iter().enumerate() {
        if skip >= laid_line.height {
            skip -= laid_line.height;
            continue;
        }
        let y = cur_y - skip;
        skip = 0.0;
        if y >= avail_bottom {
            break;
        }
        let line_num = idx + 1;

        // Highlight background band for active lines (spans wrapped rows).
        if highlight_lines.contains(&line_num) {
            let hl_rect = Rect::from_xywh(
                rect.left() + 2.0,
                y - 4.0,
                rect.width() - 4.0,
                laid_line.height,
            );
            let mut hl_paint = Paint::default();
            hl_paint.set_style(PaintStyle::Fill);
            hl_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.15), None);
            canvas.draw_rect(hl_rect, &hl_paint);

            // Left highlight accent bar
            let bar_rect = Rect::from_xywh(rect.left() + 2.0, y - 4.0, 3.5, laid_line.height);
            let mut bar_paint = Paint::default();
            bar_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 1.0), None);
            canvas.draw_rect(bar_rect, &bar_paint);
        }

        // Draw line number (true source number, even when scrolled).
        if show_line_numbers {
            let num_color = if highlight_lines.contains(&line_num) {
                Color4f::new(0.8, 0.85, 0.95, 0.9)
            } else {
                Color4f::new(0.35, 0.4, 0.5, 0.6)
            };
            let num_str = format!("{:>width$}", line_num, width = digits);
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

        render_text_paragraph(canvas, &laid_line.para, Point::new(code_x, y));
        cur_y = y + laid_line.height;
    }

    // 8. Scrollbar when content overflows.
    if show_scrollbar && total_h > avail_h && avail_h > 0.0 {
        let track_x = rect.right() - 12.0;
        let track_w = 5.0;
        let track_rect = Rect::from_xywh(track_x, start_y, track_w, avail_h);
        let mut track_paint = Paint::default();
        track_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.12), None);
        track_paint.set_anti_alias(true);
        canvas.draw_round_rect(track_rect, 2.5, 2.5, &track_paint);

        let scrolled_px = tops.get(first_int).copied().unwrap_or(0.0) + frac * line_height;
        let thumb_h = (avail_h / total_h * avail_h).clamp(24.0, avail_h);
        let thumb_y = start_y + (scrolled_px / total_h * avail_h).min(avail_h - thumb_h);
        let thumb_rect = Rect::from_xywh(track_x, thumb_y, track_w, thumb_h);
        let mut thumb_paint = Paint::default();
        thumb_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.35), None);
        thumb_paint.set_anti_alias(true);
        canvas.draw_round_rect(thumb_rect, 2.5, 2.5, &thumb_paint);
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
    fn test_color_hex_roundtrip() {
        let c = parse_hex_color("#c678dd").unwrap();
        assert_eq!(color_to_hex(c), "#c678dd");
        assert_eq!(color_to_hex(DEFAULT_CODE_FG), "#abb2bf");
    }

    #[test]
    fn test_escape_markup() {
        assert_eq!(escape_markup("a<b>&c"), "a&lt;b&gt;&amp;c");
        assert_eq!(escape_markup("plain"), "plain");
    }

    #[test]
    fn test_line_markup_spans_and_escaping() {
        let toks = vec![
            CodeToken {
                text: "fn ".to_string(),
                color: parse_hex_color("#c678dd").unwrap(),
                bold: false,
                italic: false,
            },
            CodeToken {
                text: "<main>".to_string(),
                color: DEFAULT_CODE_FG,
                bold: true,
                italic: true,
            },
        ];
        let m = line_markup(&toks);
        assert!(m.contains("<span color=\"#c678dd\">fn </span>"));
        assert!(m.contains("&lt;main&gt;"));
        assert!(m.contains("<b><i>") || (m.contains("<b>") && m.contains("<i>")));
    }

    #[test]
    fn test_gutter_width_grows_with_digits() {
        assert_eq!(gutter_width_for(9, 20.0), 56.0, "single digit keeps the classic floor");
        // 3 digits at 20px still fit the 56px floor (6 + 3*17*0.62 + 14 ≈ 51.6).
        assert_eq!(gutter_width_for(150, 20.0), 56.0);
        let big = gutter_width_for(2500, 20.0);
        assert!(big > 56.0, "4 digits must widen the gutter");
        // ~0.62 advance per digit plus pads.
        let expected = 6.0 + 4.0 * 17.0 * 0.62 + 14.0;
        assert!((big - expected).abs() < 1e-3);
    }

    #[test]
    fn test_scroll_first_visible_static_and_animated() {
        let attrs = HashMap::new();
        assert_eq!(scroll_first_visible(&attrs, 5.0, 100), 1.0);

        let mut start = HashMap::new();
        start.insert("startLine".to_string(), serde_json::json!(40));
        assert_eq!(scroll_first_visible(&start, 0.0, 100), 40.0);
        // Clamped into range.
        assert_eq!(scroll_first_visible(&start, 0.0, 10), 10.0);

        let mut anim = HashMap::new();
        anim.insert("scrollFrom".to_string(), serde_json::json!(1));
        anim.insert("scrollTo".to_string(), serde_json::json!(11));
        anim.insert("scrollDuration".to_string(), serde_json::json!("10s"));
        assert_eq!(scroll_first_visible(&anim, 0.0, 100), 1.0);
        assert_eq!(scroll_first_visible(&anim, 5.0, 100), 6.0);
        assert_eq!(scroll_first_visible(&anim, 99.0, 100), 11.0);
    }

    #[test]
    fn test_apply_typing_reveals_in_order() {
        let mk = |t: &str| {
            vec![CodeToken {
                text: t.to_string(),
                color: DEFAULT_CODE_FG,
                bold: false,
                italic: false,
            }]
        };
        let lines = vec![mk("ab"), mk("cde"), mk("f")];
        // Budget 2.5 chars: "ab" + newline = 3 > 2.5, so line 0 partial.
        let (out, cursor) = apply_typing(lines.clone(), 2.5);
        let joined: String = out[0].iter().map(|t| t.text.as_str()).collect();
        assert_eq!(joined, "ab");
        assert_eq!(cursor, Some(1));

        // Budget covers line 0 + newline + 1 char of line 1.
        let (out, cursor) = apply_typing(lines.clone(), 4.0);
        let joined: String = out[1].iter().map(|t| t.text.as_str()).collect();
        assert_eq!(joined, "c");
        assert_eq!(cursor, Some(1));

        // Huge budget reveals everything, no cursor.
        let (out, cursor) = apply_typing(lines, 100.0);
        assert_eq!(out.len(), 3);
        assert_eq!(cursor, None);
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

    #[test]
    fn test_wrapped_line_produces_taller_paragraph() {
        let font_reg = FontRegistry::new();
        let long = "let some_extremely_long_variable_name = function_call(argument_one, argument_two, argument_three);";
        let narrow_params = TextRenderParams {
            text: long,
            font_family: DEFAULT_MONO,
            font_size: 20.0,
            font_weight: 500,
            color: DEFAULT_CODE_FG,
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: Some(1.55),
            ..Default::default()
        };
        let narrow = create_paragraph(&narrow_params, &font_reg, 300.0);
        let wide_params = TextRenderParams {
            text: long,
            ..narrow_params.clone()
        };
        let wide = create_paragraph(&wide_params, &font_reg, 2000.0);
        assert!(
            narrow.height() > wide.height() * 1.5,
            "narrow layout must wrap to multiple rows"
        );
    }
}
