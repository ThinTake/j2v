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

/// `#rrggbbaa` — the span-color parser honors the alpha byte, so this is
/// how per-token fades travel through inline markup.
pub fn color_to_hex_alpha(c: Color4f) -> String {
    format!(
        "#{:02x}{:02x}{:02x}{:02x}",
        (c.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (c.a.clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// Sanitizes raw code text for embedding in the inline-markup understood by
/// `create_paragraph` (`<span>`, `<b>`, `<i>`).
///
/// The span parser has no entity decoding and adds `<`-free text verbatim,
/// so `&` and `>` pass through untouched. Only `<` that would open a *known*
/// formatting tag (`b`, `i`, `span`, …) is neutralized — with a zero-width
/// space so the parser no longer recognizes it but nothing visible changes.
/// Any other `<` (generics, comparisons, HTML samples) round-trips literally
/// through the parser's unknown-tag path.
pub fn escape_markup(s: &str) -> String {
    const KNOWN: [&str; 12] = [
        "b", "strong", "i", "em", "u", "s", "del", "strike", "mark", "span", "br", "br/",
    ];
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            let mut j = i + 1;
            if j < chars.len() && chars[j] == '/' {
                j += 1;
            }
            let mut name = String::new();
            while j < chars.len() && chars[j].is_ascii_alphanumeric() {
                name.push(chars[j].to_ascii_lowercase());
                j += 1;
            }
            // Self-closing `<br/>`: allow one trailing slash.
            if name == "br" && j < chars.len() && chars[j] == '/' {
                name.push('/');
            }
            if KNOWN.contains(&name.as_str()) {
                out.push('<');
                out.push('\u{200B}'); // zero-width space: breaks tag recognition
                i += 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[derive(Debug, Clone)]
pub struct CodeToken {
    pub text: String,
    pub color: Color4f,
    pub bold: bool,
    pub italic: bool,
    /// Tree-sitter scope (e.g. `keyword.function`); used to key morph tokens.
    pub scope: String,
}

/// Highlights the whole block once via tree-sitter, returning flat styled spans.
/// Adjacent spans with identical style are merged to keep paragraph count low.
/// On highlighter failure, falls back to a single default-color span.
pub fn highlight_code(code: &str, lang: Language, theme: &Theme) -> Vec<CodeToken> {
    if code.is_empty() {
        return Vec::new();
    }
    let mut tokens: Vec<CodeToken> = Vec::new();
    let result = highlight_iter(code, lang, Some(theme.clone()), |text, _lang, _range, scope, style| {
        let color = style
            .fg
            .as_ref()
            .map(|c| c.to_string())
            .and_then(|s| parse_hex_color(&s))
            .unwrap_or(DEFAULT_CODE_FG);
        let bold = style.bold;
        let italic = style.italic;
        if let Some(last) = tokens.last_mut() {
            if last.color == color && last.bold == bold && last.italic == italic && last.scope == scope {
                last.text.push_str(text);
                return Ok::<(), std::io::Error>(());
            }
        }
        tokens.push(CodeToken {
            text: text.to_string(),
            color,
            bold,
            italic,
            scope: scope.to_string(),
        });
        Ok::<(), std::io::Error>(())
    });
    if result.is_err() || tokens.is_empty() {
        return vec![CodeToken {
            text: code.to_string(),
            color: DEFAULT_CODE_FG,
            bold: false,
            italic: false,
            scope: String::new(),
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
                    scope: tok.scope.clone(),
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
/// Newlines cost nothing here — pacing pauses live in the cost model driving
/// the budget (`j2v_animation::typing::typed_char_count`).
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
                        scope: tok.scope.clone(),
                    });
                }
                break;
            }
        }
        out.push(kept);
        if !line_done {
            return (out, Some(idx));
        }
    }
    (out, None)
}

/// Human-typing reveal count for a full source text: seeded jitter + pauses
/// after punctuation, at word starts, and on newlines; the last char lands
/// exactly at the effective duration. Static clocks (`INFINITY`) reveal all.
pub fn typing_shown_count(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
    text_chars: &[char],
) -> usize {
    if !local_time.is_finite() {
        return usize::MAX;
    }
    let total = text_chars.len();
    let delay = attr_secs(attrs, "typingDelay", 0.0);
    let speed = attrs.get("typingSpeed").and_then(|v| v.as_f64());
    let default_dur = total as f64 / DEFAULT_TYPING_SPEED;
    let nominal = attr_secs(attrs, "typingDuration", default_dur);
    let dur = j2v_animation::typing_duration(total, nominal, speed);
    let humanize = attrs
        .get("humanize")
        .and_then(|v| v.as_f64())
        .unwrap_or(j2v_animation::DEFAULT_HUMANIZE);
    let seed = attr_u64(attrs, "typingSeed")
        .unwrap_or(j2v_animation::DEFAULT_TYPING_SEED as u64) as u32;
    j2v_animation::typed_char_count(local_time - delay, dur, total, humanize, seed, text_chars)
}

/// Intrinsic width of a single text run (caret measurement, probes).
fn measure_text_width(text: &str, font_registry: &FontRegistry, font_size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let params = TextRenderParams {
        text,
        font_family: DEFAULT_MONO,
        font_size,
        font_weight: 500,
        color: Color4f::new(1.0, 1.0, 1.0, 1.0),
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    create_paragraph(&params, font_registry, 100_000.0).max_intrinsic_width()
}

/// Splits a word stream to a char budget (human-typing reveal). Returns the
/// visible words plus the caret position as (word index in the FULL stream,
/// at_end) — `at_end=false` means the caret sits at the word's start.
/// Newlines cost one char, matching the cost-model text.
pub fn reveal_words(
    words: Vec<crate::code_morph::WordToken>,
    budget_chars: usize,
) -> (Vec<crate::code_morph::WordToken>, Option<(usize, bool)>) {
    use crate::code_morph::WordToken;
    let total: usize = words.iter().map(|w| w.text.chars().count()).sum();
    if budget_chars >= total {
        return (words, None);
    }
    let mut remaining = budget_chars;
    let mut out: Vec<WordToken> = Vec::new();
    for (i, w) in words.into_iter().enumerate() {
        if remaining == 0 {
            return (out, Some((i, false)));
        }
        let len = w.text.chars().count();
        if remaining >= len {
            remaining -= len;
            out.push(w);
        } else {
            let text: String = w.text.chars().take(remaining).collect();
            out.push(WordToken { text, ..w });
            return (out, Some((i, true)));
        }
    }
    (out, None)
}

/// Float step selector for `codeSteps` morphs. Time-based
/// (`stepFrom`/`stepTo`/`stepDelay`/`stepDuration`, steps are 0-based) unless
/// an animated/static `step` value is authored — both settle exactly on
/// integers, where the morph degenerates to a plain render.
pub fn step_value(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
    step_count: usize,
) -> f64 {
    let max = step_count.saturating_sub(1) as f64;
    if attrs.contains_key("stepFrom") || attrs.contains_key("stepTo") {
        let from = attr_u64(attrs, "stepFrom")
            .map(|v| v as f64)
            .unwrap_or_else(|| attrs.get("step").and_then(|v| v.as_f64()).unwrap_or(0.0));
        let to = attr_u64(attrs, "stepTo").map(|v| v as f64).unwrap_or(from);
        let delay = attr_secs(attrs, "stepDelay", 0.0);
        let duration = attr_secs(attrs, "stepDuration", DEFAULT_STEP_DURATION).max(0.001);
        let t = ((local_time - delay) / duration).clamp(0.0, 1.0);
        return (from + (to - from) * t).clamp(0.0, max);
    }
    attrs
        .get("step")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, max)
}

/// Default step-morph duration (seconds).
const DEFAULT_STEP_DURATION: f64 = 0.8;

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

use crate::code_morph::{
    enter_progress as morph_enter, layout_words, leave_progress as morph_leave, lerp_color4f,
    measure_words, plan_morph, split_words, word_paragraph, MORPH_SLIDE_PX,
};

/// Steps mode (`codeSteps`): token-level morph between highlighted steps with
/// human-typing reveal gating the entering tokens. Always uses the manual
/// word layout (even when settled) so morph boundaries never pop.
#[allow(clippy::too_many_arguments)]
fn render_steps_mode(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    language: Language,
    theme: &Theme,
    font_registry: &FontRegistry,
    local_time: f64,
    font_size: f32,
    highlight_lines: &[usize],
    show_line_numbers: bool,
    wrap: bool,
    show_scrollbar: bool,
) {
    let steps: Vec<String> = attrs
        .get("codeSteps")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .map(|v| {
                    v.as_str()
                        .unwrap_or("")
                        .replace('\t', "    ")
                        .replace("\r\n", "\n")
                })
                .collect()
        })
        .unwrap_or_default();
    if steps.is_empty() {
        return;
    }
    let n = steps.len();

    // Step selector: float in [0, n-1]; integer == settled.
    let s = step_value(attrs, local_time, n);
    let from_idx = (s.floor() as usize).min(n - 1);
    let to_idx = (s.ceil() as usize).min(n - 1);
    let p = (s - s.floor()) as f32;

    // Highlight both Seiten.
    let from_lines = split_tokens_per_line(&highlight_code(&steps[from_idx], language, theme));
    let to_lines = if to_idx == from_idx {
        from_lines.clone()
    } else {
        split_tokens_per_line(&highlight_code(&steps[to_idx], language, theme))
    };

    // Human-typing reveal budgets over each step's full text.
    let typing = attr_bool(attrs, "typing", false);
    let to_chars: Vec<char> = steps[to_idx].chars().collect();
    let from_chars: Vec<char> = steps[from_idx].chars().collect();
    let shown_to = if typing {
        typing_shown_count(attrs, local_time, &to_chars)
    } else {
        usize::MAX
    };
    let shown_from = if typing {
        typing_shown_count(attrs, local_time, &from_chars)
    } else {
        usize::MAX
    };
    let (from_words, _) = reveal_words(split_words(&from_lines), shown_from);
    let (to_words, cursor_word) = reveal_words(split_words(&to_lines), shown_to);
    let typing_done = !typing || shown_to >= to_chars.len();

    let plan = plan_morph(&from_words, &to_words);

    let line_height = font_size * 1.55;
    let max_lines = from_lines.len().max(to_lines.len()).max(1);
    let gutter_w = if show_line_numbers {
        gutter_width_for(max_lines, font_size)
    } else {
        20.0
    };
    let gutter_pad = 14.0;
    let code_x = rect.left() + gutter_w + gutter_pad;
    let code_width = (rect.width() - gutter_w - gutter_pad - 16.0).max(40.0);
    let max_w = if wrap { code_width } else { 100_000.0 };
    let header_h = 44.0;
    let start_y = rect.top() + header_h + 16.0;
    let avail_bottom = rect.bottom() - 10.0;
    let avail_h = (avail_bottom - start_y).max(line_height);

    // Measure + lay out both sides.
    let mut all_words = from_words.clone();
    all_words.extend(to_words.iter().cloned());
    let widths = measure_words(&all_words, font_registry, font_size);
    let (from_placed, _) = layout_words(&from_words, &widths, max_w, line_height);
    let (to_placed, to_rows) = layout_words(&to_words, &widths, max_w, line_height);

    // Placement lookup by word index (a word may own several pieces when an
    // overlong token was row-split; pieces zip in order).
    let mut from_map: HashMap<usize, Vec<usize>> = HashMap::new();
    for (pi, pl) in from_placed.iter().enumerate() {
        from_map.entry(pl.word_idx).or_default().push(pi);
    }
    let mut to_map: HashMap<usize, Vec<usize>> = HashMap::new();
    for (pi, pl) in to_placed.iter().enumerate() {
        to_map.entry(pl.word_idx).or_default().push(pi);
    }

    // Row geometry comes from the target layout.
    let row_count = to_rows.len().max(1);
    let row_top = |r: usize| r as f32 * line_height;
    let total_h = row_count as f32 * line_height;

    // Scroll (line units -> rows via the target layout).
    let total_target_lines = to_lines.len().max(1);
    let first = scroll_first_visible(attrs, local_time, total_target_lines.max(1));
    let first_line = (first.floor() as usize).clamp(1, total_target_lines);
    let mut first_row = to_rows
        .iter()
        .position(|&l| l + 1 >= first_line)
        .unwrap_or(0);
    let has_explicit_scroll = attrs.contains_key("startLine")
        || attrs.contains_key("scrollFrom")
        || attrs.contains_key("scrollTo");
    if !has_explicit_scroll {
        if let Some((cw, _)) = cursor_word {
            if let Some(cp) = to_placed.iter().find(|pl| pl.word_idx == cw) {
                let cursor_bottom = cp.y + line_height;
                let window_top = row_top(first_row);
                if cursor_bottom - window_top > avail_h {
                    while first_row < cp.row
                        && cursor_bottom - row_top(first_row) > avail_h
                    {
                        first_row += 1;
                    }
                }
            }
        }
    }
    let frac = (first - first.floor()).clamp(0.0, 0.999);
    let skip_px = row_top(first_row) + frac * line_height;

    // Draw one token run.
    let draw_word = |canvas: &Canvas,
                     text: &str,
                     color: Color4f,
                     bold: bool,
                     italic: bool,
                     x: f32,
                     y: f32| {
        if text.is_empty() || text == "\n" {
            return;
        }
        let para = word_paragraph(text, color, bold, italic, font_size, font_registry);
        render_text_paragraph(canvas, &para, Point::new(code_x + x, y));
    };
    let visible = |y: f32| y + line_height > start_y && y < avail_bottom;

    // Movers glide position + color. Row-split pieces zip in order; each
    // side slices its own char range (mover pairs share identical text).
    for (fi, ti) in &plan.movers {
        let fp = from_map.get(fi).map(|v| v.as_slice()).unwrap_or(&[]);
        let tp = to_map.get(ti).map(|v| v.as_slice()).unwrap_or(&[]);
        let pieces = fp.len().max(tp.len()).max(1);
        let from_w = &from_words[*fi];
        let to_w = &to_words[*ti];
        for k in 0..pieces {
            let f = fp.get(k).copied().and_then(|pi| from_placed.get(pi));
            let t = tp.get(k).copied().and_then(|pi| to_placed.get(pi));
            let (fx, fy) = match f {
                Some(pl) => (pl.x, pl.y),
                None => continue,
            };
            let (tx, ty, trange) = match t {
                Some(pl) => (pl.x, pl.y, pl.chars),
                None => continue,
            };
            let frange = f.map(|pl| pl.chars).unwrap_or(trange);
            // Identical text both sides: slice from the target range.
            let ftext: String = from_w.text.chars().skip(frange.0).take(frange.1 - frange.0).collect();
            let ttext: String = to_w.text.chars().skip(trange.0).take(trange.1 - trange.0).collect();
            let piece_text = if p < 0.5 { ftext } else { ttext };
            if piece_text.is_empty() {
                continue;
            }
            let y = start_y + (fy + (ty - fy) * p) - skip_px;
            if !visible(y) {
                continue;
            }
            draw_word(
                canvas,
                &piece_text,
                lerp_color4f(from_w.color, to_w.color, p),
                if p < 0.5 { from_w.bold } else { to_w.bold },
                if p < 0.5 { from_w.italic } else { to_w.italic },
                fx + (tx - fx) * p,
                y,
            );
        }
    }
    // Leavers fade + slide down.
    let lp = morph_leave(p);
    for fi in &plan.leavers {
        if let Some(pieces) = from_map.get(fi) {
            let w = &from_words[*fi];
            for pi in pieces {
                if let Some(pl) = from_placed.get(*pi) {
                    let y = start_y + pl.y + MORPH_SLIDE_PX * lp - skip_px;
                    if !visible(y) {
                        continue;
                    }
                    let mut c = w.color;
                    c.a *= 1.0 - lp;
                    draw_word(canvas, &w.text, c, w.bold, w.italic, pl.x, y);
                }
            }
        }
    }
    // Enterers fade + slide up (typing reveal already gated them).
    let ep = morph_enter(p);
    if ep > 0.0 || p == 0.0 {
        for ti in &plan.enterers {
            if let Some(pieces) = to_map.get(ti) {
                let w = &to_words[*ti];
                for pi in pieces {
                    if let Some(pl) = to_placed.get(*pi) {
                        let y = start_y + pl.y - MORPH_SLIDE_PX * (1.0 - ep) - skip_px;
                        if !visible(y) {
                            continue;
                        }
                        let mut c = w.color;
                        c.a *= ep;
                        draw_word(canvas, &w.text, c, w.bold, w.italic, pl.x, y);
                    }
                }
            }
        }
    }

    // Line numbers + highlight bands from the target rows.
    let digits = max_lines.to_string().len();
    let mut prev_line = usize::MAX;
    for (r, &line_idx) in to_rows.iter().enumerate() {
        let y = start_y + row_top(r) - skip_px;
        if y + line_height <= start_y || y >= avail_bottom {
            continue;
        }
        let line_num = line_idx + 1;
        if highlight_lines.contains(&line_num) {
            let hl_rect = Rect::from_xywh(rect.left() + 2.0, y - 4.0, rect.width() - 4.0, line_height);
            let mut hl_paint = Paint::default();
            hl_paint.set_style(PaintStyle::Fill);
            hl_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.15), None);
            canvas.draw_rect(hl_rect, &hl_paint);
            let bar_rect = Rect::from_xywh(rect.left() + 2.0, y - 4.0, 3.5, line_height);
            let mut bar_paint = Paint::default();
            bar_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 1.0), None);
            canvas.draw_rect(bar_rect, &bar_paint);
        }
        if show_line_numbers && line_idx != prev_line {
            prev_line = line_idx;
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
            // Center the number block on the row: the smaller number face in
            // its own line box would otherwise float above the code glyphs.
            let num_y = y + ((line_height - num_p.height()).max(0.0)) / 2.0;
            render_text_paragraph(canvas, &num_p, Point::new(rect.left() + 6.0, num_y));
        }
    }

    // Typing block caret at the end of the last revealed word.
    let show_caret = attr_bool(attrs, "caret", true)
        && !typing_done
        && local_time.is_finite()
        && j2v_animation::caret_visible_at(local_time);
    if show_caret {
        if let Some((cw, at_end)) = cursor_word {
            // Caret sits at the start/end of a target-layout word; a newline
            // word resolves to the start of the next row.
            let caret_spot = to_placed.iter().find(|pl| pl.word_idx == cw).map(|pl| {
                if to_words.get(cw).map(|w| w.text.as_str()) == Some("\n") {
                    (0.0, (pl.row + 1) as f32 * line_height)
                } else {
                    (pl.x + if at_end { pl.width } else { 0.0 }, pl.y)
                }
            });
            if let Some((cx_rel, cy_rel)) = caret_spot {
                let y = start_y + cy_rel - skip_px;
                if y + line_height > start_y && y < avail_bottom {
                    let caret_color = attrs
                        .get("caretColor")
                        .and_then(|v| v.as_str())
                        .and_then(parse_hex_color)
                        .unwrap_or(CURSOR_FG);
                    let mut caret_paint = Paint::default();
                    caret_paint.set_color4f(caret_color, None);
                    let cw = (font_size * 0.55).max(2.0);
                    canvas.draw_rect(
                        Rect::from_xywh(code_x + cx_rel + 1.0, y, cw, line_height),
                        &caret_paint,
                    );
                }
            }
        }
    }

    // Scrollbar.
    if show_scrollbar && total_h > avail_h && avail_h > 0.0 {
        let track_x = rect.right() - 12.0;
        let track_w = 5.0;
        let track_rect = Rect::from_xywh(track_x, start_y, track_w, avail_h);
        let mut track_paint = Paint::default();
        track_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.12), None);
        track_paint.set_anti_alias(true);
        canvas.draw_round_rect(track_rect, 2.5, 2.5, &track_paint);
        let thumb_h = (avail_h / total_h * avail_h).clamp(24.0, avail_h);
        let thumb_y = start_y + (skip_px / total_h * avail_h).min(avail_h - thumb_h);
        let thumb_rect = Rect::from_xywh(track_x, thumb_y, track_w, thumb_h);
        let mut thumb_paint = Paint::default();
        thumb_paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.35), None);
        thumb_paint.set_anti_alias(true);
        canvas.draw_round_rect(thumb_rect, 2.5, 2.5, &thumb_paint);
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

    // Steps mode (`codeSteps` morph) branches here, inside the window clip.
    let has_steps = attrs
        .get("codeSteps")
        .and_then(|v| v.as_array())
        .map(|a| !a.is_empty())
        .unwrap_or(false);
    if has_steps {
        render_steps_mode(
            canvas,
            rect,
            attrs,
            language,
            &theme,
            font_registry,
            local_time,
            font_size,
            &highlight_lines,
            show_line_numbers,
            wrap,
            show_scrollbar,
        );
        canvas.restore();
        return;
    }

    // 3. Tree-sitter highlight (whole block, split into per-line runs)
    let tokens = highlight_code(code, language, &theme);
    let all_lines = split_tokens_per_line(&tokens);
    let total_lines = all_lines.len();

    // 4. Human typing: seeded jitter + pauses (punctuation, word starts,
    // newlines); the last char lands exactly on time. Static renders
    // (no clock) show the final state.
    let typing = attr_bool(attrs, "typing", false);
    let has_explicit_scroll = attrs.contains_key("startLine")
        || attrs.contains_key("scrollFrom")
        || attrs.contains_key("scrollTo");
    let code_chars: Vec<char> = code.chars().collect();
    let (lines, cursor_line) = if typing {
        let shown = typing_shown_count(attrs, local_time, &code_chars);
        if shown >= code_chars.len() {
            (all_lines, None)
        } else {
            apply_typing(all_lines, shown as f32)
        }
    } else {
        (all_lines, None)
    };
    let show_caret = attr_bool(attrs, "caret", true)
        && cursor_line.is_some()
        && local_time.is_finite()
        && j2v_animation::caret_visible_at(local_time);
    let caret_color = attrs
        .get("caretColor")
        .and_then(|v| v.as_str())
        .and_then(parse_hex_color)
        .unwrap_or(CURSOR_FG);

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
    let skip_px = tops.get(first_int).copied().unwrap_or(0.0) + frac * line_height;

    // 7. Draw the visible window. Rows partially above the top clip cleanly
    // via the window rrect clip (smooth pixel scrolling).
    let digits = total_lines.max(1).to_string().len();
    let mut cur_y = start_y;
    let mut skip = skip_px;
    let mut caret_y: Option<f32> = None;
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
            // Center the number block on the row: the smaller number face in
            // its own line box would otherwise float above the code glyphs.
            let num_y = y + ((line_height - num_p.height()).max(0.0)) / 2.0;
            render_text_paragraph(canvas, &num_p, Point::new(rect.left() + 6.0, num_y));
        }

        render_text_paragraph(canvas, &laid_line.para, Point::new(code_x, y));
        cur_y = y + laid_line.height;
        if cursor_line == Some(idx) {
            caret_y = Some(y);
        }
    }

    // Typing block caret at the end of the revealed text.
    if show_caret {
        if let (Some(cur), Some(y)) = (cursor_line, caret_y) {
            let revealed: String = lines
                .get(cur)
                .map(|l| l.iter().map(|t| t.text.as_str()).collect())
                .unwrap_or_default();
            let w = measure_text_width(&revealed, font_registry, font_size);
            let cw = (font_size * 0.55).max(2.0);
            let cx = code_x + w.min(code_width - cw - 2.0).max(0.0) + 3.0;
            let mut caret_paint = Paint::default();
            caret_paint.set_color4f(caret_color, None);
            canvas.draw_rect(Rect::from_xywh(cx, y, cw, line_height), &caret_paint);
        }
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
        // `&` and unknown tags pass through raw (no entity decoding downstream).
        assert_eq!(escape_markup("a&b"), "a&b");
        assert_eq!(escape_markup("a<T>&c"), "a<T>&c");
        assert_eq!(escape_markup("x < y > z"), "x < y > z");
        assert_eq!(escape_markup("plain"), "plain");
        // Known formatting tags are broken with a zero-width space.
        assert_eq!(escape_markup("a<b>c"), "a<\u{200B}b>c");
        assert_eq!(escape_markup("x</span>y"), "x<\u{200B}/span>y");
        assert_eq!(escape_markup("<BR>"), "<\u{200B}BR>");
        // `<br/>` self-closing is covered too; `<brave>` is not a tag.
        assert_eq!(escape_markup("<br/>"), "<\u{200B}br/>");
        assert_eq!(escape_markup("<brave>"), "<brave>");
    }

    #[test]
    fn test_line_markup_spans_and_escaping() {
        let toks = vec![
            CodeToken {
                text: "fn ".to_string(),
                color: parse_hex_color("#c678dd").unwrap(),
                bold: false,
                italic: false,
                scope: "keyword".to_string(),
            },
            CodeToken {
                text: "<main>".to_string(),
                color: DEFAULT_CODE_FG,
                bold: true,
                italic: true,
                scope: String::new(),
            },
        ];
        let m = line_markup(&toks);
        assert!(m.contains("<span color=\"#c678dd\">fn </span>"));
        assert!(m.contains("<main>"));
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
                scope: String::new(),
            }]
        };
        let lines = vec![mk("ab"), mk("cde"), mk("f")];
        // Budget 2 chars: line 0 complete, cursor on line 1 (no newline tax).
        let (out, cursor) = apply_typing(lines.clone(), 2.0);
        let joined: String = out[0].iter().map(|t| t.text.as_str()).collect();
        assert_eq!(joined, "ab");
        assert!(out[1].is_empty());
        assert_eq!(cursor, Some(1));

        // Budget 4: line 0 + "cd", cursor still on line 1.
        let (out, cursor) = apply_typing(lines.clone(), 4.0);
        let joined: String = out[1].iter().map(|t| t.text.as_str()).collect();
        assert_eq!(joined, "cd");
        assert_eq!(cursor, Some(1));

        // Zero budget: nothing revealed, cursor on line 0.
        let (out, cursor) = apply_typing(lines.clone(), 0.0);
        assert!(out.iter().all(|l| l.is_empty()));
        assert_eq!(cursor, Some(0));

        // Huge budget reveals everything, no cursor.
        let (out, cursor) = apply_typing(lines, 100.0);
        assert_eq!(out.len(), 3);
        assert_eq!(cursor, None);
    }

    #[test]
    fn test_typing_shown_count_uses_cost_model() {
        let attrs: HashMap<String, serde_json::Value> = HashMap::new();
        // Static clock reveals everything.
        let text: Vec<char> = "fn main() {}".chars().collect();
        assert_eq!(typing_shown_count(&attrs, f64::INFINITY, &text), usize::MAX);
        // Finite clock with explicit speed: monotonic and exact at the end.
        let mut speed_attrs = HashMap::new();
        speed_attrs.insert("typingSpeed".to_string(), serde_json::json!(1000.0));
        speed_attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        assert_eq!(typing_shown_count(&speed_attrs, 0.0, &text), 0);
        let total = text.len();
        let dur = total as f64 / 1000.0;
        assert_eq!(typing_shown_count(&speed_attrs, dur, &text), total);
        assert_eq!(typing_shown_count(&speed_attrs, dur + 5.0, &text), total);
    }

    #[test]
    fn test_step_value_static_and_timed() {
        let attrs = HashMap::new();
        assert_eq!(step_value(&attrs, 9.0, 4), 0.0);

        let mut step = HashMap::new();
        step.insert("step".to_string(), serde_json::json!(2));
        assert_eq!(step_value(&step, 0.0, 4), 2.0);
        step.insert("step".to_string(), serde_json::json!(1.5));
        assert_eq!(step_value(&step, 0.0, 4), 1.5);
        // Clamped into range.
        step.insert("step".to_string(), serde_json::json!(99));
        assert_eq!(step_value(&step, 0.0, 4), 3.0);

        let mut anim = HashMap::new();
        anim.insert("stepFrom".to_string(), serde_json::json!(0));
        anim.insert("stepTo".to_string(), serde_json::json!(2));
        anim.insert("stepDuration".to_string(), serde_json::json!("4s"));
        assert_eq!(step_value(&anim, 0.0, 4), 0.0);
        assert_eq!(step_value(&anim, 2.0, 4), 1.0);
        assert_eq!(step_value(&anim, 9.0, 4), 2.0);
    }

    #[test]
    fn test_reveal_words_slices_stream() {
        use crate::code_morph::WordToken;
        let mk = |t: &str| WordToken {
            text: t.to_string(),
            color: DEFAULT_CODE_FG,
            bold: false,
            italic: false,
            scope: String::new(),
            line_idx: 0,
        };
        let words = vec![mk("let"), mk(" "), mk("x"), mk("\n"), mk("ok")];
        let (out, cursor) = reveal_words(words, 5);
        let joined: String = out.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(joined, "let x");
        // Budget ends exactly at the "\n": caret at its start.
        assert_eq!(cursor, Some((3, false)));
        // Partial word: caret at the revealed end.
        let words2 = vec![mk("ab"), mk("cd")];
        let (out, cursor) = reveal_words(words2, 3);
        let joined: String = out.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(joined, "abc");
        assert_eq!(cursor, Some((1, true)));
        let (out, cursor) = reveal_words(vec![mk("ab"), mk("cd")], 100);
        assert_eq!(out.len(), 2);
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
