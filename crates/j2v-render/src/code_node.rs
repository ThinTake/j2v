use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::OnceLock;

use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use j2v_types::style::Style;
use kurbo::Rect as KurboRect;
use lumis::highlight::highlight_iter;
use lumis::languages::Language;
use lumis::themes::{self, Theme};
use skia_safe::{
    textlayout::{Paragraph, RectHeightStyle, RectWidthStyle},
    Canvas, Color4f, Paint, PaintStyle, Point, RRect, Rect,
};

use crate::asset_fonts::{DEFAULT_MONO, DEFAULT_SANS};
use crate::fonts::FontRegistry;
use crate::text::{
    create_paragraph, hash_paragraph_key, render_cached_paragraph_or_create,
    render_text_paragraph, ParagraphCache, TextRenderParams,
};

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
/// Height of the editor title bar when `showFrame` is enabled.
const CODE_HEADER_HEIGHT: f32 = 44.0;
/// Padding between the body top (header bottom, if framed) and the first line.
const CODE_BODY_PAD_TOP: f32 = 16.0;
/// Padding below the last visible line before the node bottom.
const CODE_BODY_PAD_BOTTOM: f32 = 10.0;
/// Corner radius of the framed editor background.
const CODE_CORNER_RADIUS: f32 = 16.0;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodeFitMode {
    None,
    Width,
    Contain,
}

pub(crate) fn resolve_code_fit_mode(attrs: &HashMap<String, serde_json::Value>) -> CodeFitMode {
    if let Some(v) = attrs.get("fit") {
        if let Some(s) = v.as_str() {
            match s.trim().to_ascii_lowercase().as_str() {
                "contain" | "both" => return CodeFitMode::Contain,
                "width" | "auto" | "true" => return CodeFitMode::Width,
                "none" | "false" => return CodeFitMode::None,
                _ => {}
            }
        } else if let Some(b) = v.as_bool() {
            return if b { CodeFitMode::Width } else { CodeFitMode::None };
        }
    }
    if let Some(v) = attrs.get("autoFit").or_else(|| attrs.get("fitWidth")) {
        if let Some(b) = v.as_bool() {
            return if b { CodeFitMode::Width } else { CodeFitMode::None };
        }
        if let Some(s) = v.as_str() {
            match s.trim().to_ascii_lowercase().as_str() {
                "contain" | "both" => return CodeFitMode::Contain,
                "width" | "auto" | "true" => return CodeFitMode::Width,
                "none" | "false" => return CodeFitMode::None,
                _ => {}
            }
        }
    }
    CodeFitMode::None
}

fn style_font_size_pts(style: Option<&Style>) -> Option<f32> {
    style.and_then(|s| match s.font_size {
        Some(j2v_types::values::LengthPercentage::Points(p)) if p.is_finite() && p > 0.0 => Some(p),
        _ => None,
    })
}

pub(crate) fn style_line_height_mult(style: Option<&Style>, base_font_size: f32) -> Option<f32> {
    style.and_then(|s| match s.line_height {
        Some(j2v_types::values::LengthPercentage::Points(p)) if p.is_finite() && p > 0.0 => {
            if p <= 4.0 {
                Some(p)
            } else if base_font_size.is_finite() && base_font_size > 0.0 {
                Some(p / base_font_size)
            } else {
                None
            }
        }
        Some(j2v_types::values::LengthPercentage::Percent(p)) if p.is_finite() && p > 0.0 => {
            Some(p)
        }
        _ => None,
    })
}

pub(crate) fn resolve_code_line_height_mult(
    attrs: &HashMap<String, serde_json::Value>,
    style: Option<&Style>,
    base_font_size: f32,
) -> f32 {
    let from_attr = attrs.get("lineHeight").and_then(|v| {
        v.as_f64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<f64>().ok()))
            .map(|f| f as f32)
            .filter(|f| f.is_finite() && *f > 0.0)
            .and_then(|f| {
                if f <= 4.0 {
                    Some(f)
                } else if base_font_size.is_finite() && base_font_size > 0.0 {
                    Some(f / base_font_size)
                } else {
                    None
                }
            })
    });
    from_attr
        .or_else(|| style_line_height_mult(style, base_font_size))
        .unwrap_or(1.55)
        .max(1.0)
}

thread_local! {
    static MAX_LINE_WIDTH_CACHE: RefCell<HashMap<u64, f32>> = RefCell::new(HashMap::new());
}

fn measure_line_width(
    text: &str,
    font_family: &str,
    font_size: f32,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&ParagraphCache>,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let params = TextRenderParams {
        text,
        font_family,
        font_size,
        font_weight: 500,
        color: DEFAULT_CODE_FG,
        text_align: skia_safe::textlayout::TextAlign::Left,
        ..Default::default()
    };
    if let Some(cache) = paragraph_cache {
        let key = hash_paragraph_key("code_measure_line", &params, 100_000.0);
        cache.with_cached_or_create(key, &params, font_registry, 100_000.0, |p| {
            p.max_intrinsic_width()
        })
    } else {
        let p = create_paragraph(&params, font_registry, 100_000.0);
        p.max_intrinsic_width()
    }
}

fn max_clean_code_line_width(
    clean_code: &str,
    font_family: &str,
    base_font_size: f32,
    font_registry: &FontRegistry,
    paragraph_cache: Option<&ParagraphCache>,
) -> f32 {
    if clean_code.is_empty() {
        return 0.0;
    }
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    clean_code.hash(&mut hasher);
    font_family.hash(&mut hasher);
    base_font_size.to_bits().hash(&mut hasher);
    font_registry.generation().hash(&mut hasher);
    let cache_key = hasher.finish();

    if let Some(cached) = MAX_LINE_WIDTH_CACHE.with(|c| c.borrow().get(&cache_key).copied()) {
        return cached;
    }

    let max_w = clean_code
        .lines()
        .map(|line| measure_line_width(line, font_family, base_font_size, font_registry, paragraph_cache))
        .fold(0.0f32, f32::max);

    MAX_LINE_WIDTH_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= 512 {
            map.clear();
        }
        map.insert(cache_key, max_w);
    });
    max_w
}

#[allow(clippy::too_many_arguments)]
fn resolve_fitted_code_font_size(
    attrs: &HashMap<String, serde_json::Value>,
    fit_mode: CodeFitMode,
    base_font_size: f32,
    max_line_px_at_base: f32,
    total_lines: usize,
    rect_width: f32,
    body_height: f32,
    show_line_numbers: bool,
    line_height_mult: f32,
) -> f32 {
    if fit_mode == CodeFitMode::None {
        return base_font_size;
    }
    let min_font_size = attrs
        .get("minFontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(8.0)
        .clamp(4.0, base_font_size);
    let init_gutter = if show_line_numbers {
        gutter_width_for(total_lines, base_font_size)
    } else {
        20.0
    };
    let init_code_w = (rect_width - init_gutter - 14.0 - 16.0).max(40.0);
    let mut fs = if max_line_px_at_base > init_code_w && max_line_px_at_base > 0.0 {
        base_font_size * (init_code_w / max_line_px_at_base)
    } else {
        base_font_size
    };
    if fit_mode == CodeFitMode::Contain {
        let rows = total_lines.max(1) as f32;
        let max_fs_h = body_height.max(1.0) / (rows * line_height_mult);
        fs = fs.min(max_fs_h);
    }
    fs.clamp(min_font_size, base_font_size)
}

fn parse_scroll_x_endpoint(v: &serde_json::Value, max_overflow: f32) -> Option<f32> {
    if let Some(n) = v.as_f64() {
        return Some((n as f32).clamp(0.0, max_overflow));
    }
    if let Some(s) = v.as_str() {
        let t = s.trim().to_ascii_lowercase();
        if t == "end" || t == "max" {
            return Some(max_overflow);
        }
        if let Some(pct) = t.strip_suffix('%').and_then(|p| p.trim().parse::<f32>().ok()) {
            return Some((max_overflow * (pct / 100.0)).clamp(0.0, max_overflow));
        }
        if let Ok(px) = t.trim_end_matches("px").trim().parse::<f32>() {
            return Some(px.clamp(0.0, max_overflow));
        }
    }
    None
}

fn resolve_horizontal_scroll(
    attrs: &HashMap<String, serde_json::Value>,
    local_time: f64,
    max_overflow: f32,
) -> f32 {
    if max_overflow <= 0.0 {
        return 0.0;
    }
    let has_anim = attrs.contains_key("scrollXFrom") || attrs.contains_key("scrollXTo");
    let auto_horiz = attr_bool(attrs, "horizontalScroll", false);
    if has_anim || (auto_horiz && local_time.is_finite()) {
        let from = attrs
            .get("scrollXFrom")
            .and_then(|v| parse_scroll_x_endpoint(v, max_overflow))
            .unwrap_or(0.0);
        let to = attrs
            .get("scrollXTo")
            .and_then(|v| parse_scroll_x_endpoint(v, max_overflow))
            .unwrap_or(max_overflow);
        if !local_time.is_finite() {
            return to;
        }
        let delay = attr_secs(attrs, "scrollDelay", 0.0);
        let duration = attr_secs(attrs, "scrollDuration", DEFAULT_SCROLL_DURATION).max(0.001);
        let t = ((local_time - delay) / duration).clamp(0.0, 1.0) as f32;
        return from + (to - from) * t;
    }
    attrs
        .get("scrollX")
        .and_then(|v| parse_scroll_x_endpoint(v, max_overflow))
        .unwrap_or(0.0)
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

/// Bounding rect for 1-based inclusive source lines `[start_line, end_line]`
/// inside a `code` / `rich-code` node's scene-absolute rect.
///
/// Uses the exact same `line_height = font_size * 1.55`, header chrome height
/// (`showFrame`), top padding, and scroll-offset math as [`render_code_node`]
/// so `<presenter>` / `<cursor>` / `<callout>` lock onto the painted lines.
/// Returns `None` on `0` or out-of-bounds lines.
pub fn code_line_rect(
    node: &ResolvedNode,
    node_rect: KurboRect,
    start_line: usize,
    end_line: usize,
    local_time: f64,
) -> Option<KurboRect> {
    if start_line == 0 || end_line == 0 {
        return None;
    }
    let (lo, hi) = if start_line <= end_line {
        (start_line, end_line)
    } else {
        (end_line, start_line)
    };
    let attrs = &node.node.attrs;
    let font_size = attrs
        .get("fontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .or_else(|| style_font_size_pts(node.node.style.as_ref()))
        .unwrap_or(20.0)
        .max(1.0);
    let line_height_mult =
        resolve_code_line_height_mult(attrs, node.node.style.as_ref(), font_size);
    let line_height = font_size * line_height_mult;
    if !line_height.is_finite() || line_height <= 0.0 {
        return None;
    }
    let show_frame = attr_bool(attrs, "showFrame", false);
    let header_h = if show_frame { CODE_HEADER_HEIGHT } else { 0.0 };
    // Source text: `content` canonical, `code` attr fallback (mirrors painter).
    let raw = node
        .node
        .content
        .as_deref()
        .or_else(|| attrs.get("code").and_then(|v| v.as_str()))
        .unwrap_or("");
    let clean = preprocess_code(raw).clean_code;
    let total_lines = clean.lines().count().max(1);
    if lo > total_lines {
        return None;
    }
    let hi = hi.min(total_lines);
    let first = scroll_first_visible(attrs, local_time, total_lines);
    let skip_px = (first - 1.0).max(0.0) as f32 * line_height;
    let start_y_base = node_rect.y0 as f32 + header_h + CODE_BODY_PAD_TOP;
    let y0 = start_y_base + (lo - 1) as f32 * line_height - skip_px;
    let y1 = y0 + (hi - lo + 1) as f32 * line_height;
    if !y0.is_finite() || !y1.is_finite() || y1 <= y0 {
        return None;
    }
    Some(KurboRect::new(
        node_rect.x0,
        y0 as f64,
        node_rect.x1,
        y1 as f64,
    ))
}

/// Tight horizontal text bounds for 1-based inclusive source lines
/// `[start_line, end_line]`: same y-span as [`code_line_rect`] but `x0` at
/// the code text start (past the line-number gutter) and `x1` at the end of
/// the longest painted line.
///
/// Used by `<presenter>` trace so the tip travels the code text rather than
/// the full-bleed node width (which includes trailing blank space).
/// Falls back to the full-width [`code_line_rect`] for blank lines.
pub fn code_line_text_rect(
    node: &ResolvedNode,
    node_rect: KurboRect,
    start_line: usize,
    end_line: usize,
    local_time: f64,
    font_registry: &FontRegistry,
) -> Option<KurboRect> {
    let base = code_line_rect(node, node_rect, start_line, end_line, local_time)?;
    let attrs = &node.node.attrs;
    let font_size = attrs
        .get("fontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .unwrap_or(20.0);
    let raw = node
        .node
        .content
        .as_deref()
        .or_else(|| attrs.get("code").and_then(|v| v.as_str()))
        .unwrap_or("");
    let clean = preprocess_code(raw).clean_code;
    let lines: Vec<&str> = clean.lines().collect();
    let total = lines.len().max(1);
    let (lo, hi) = if start_line <= end_line {
        (start_line, end_line)
    } else {
        (end_line, start_line)
    };
    if lo == 0 || lo > total {
        return Some(base);
    }
    let hi = hi.min(total);
    // Same text x-origin as `render_code_node`: gutter + 14px pad.
    let show_numbers = attr_bool(attrs, "showLineNumbers", true);
    let gutter_w = if show_numbers {
        gutter_width_for(total, font_size)
    } else {
        20.0
    };
    let code_x = node_rect.x0 as f32 + gutter_w + 14.0;
    let mut widest = 0.0f32;
    for line in &lines[lo - 1..hi] {
        // Tabs render as 4 spaces; trailing spaces paint nothing.
        let expanded = line.replace('\t', "    ");
        let visible = expanded.trim_end();
        if visible.is_empty() {
            continue;
        }
        widest = widest.max(measure_text_width(visible, font_registry, font_size));
    }
    if widest <= 0.5 {
        return Some(base);
    }
    let x1 = (code_x + widest + 2.0).min(node_rect.x1 as f32);
    if x1 <= code_x + 1.0 {
        return Some(base);
    }
    Some(KurboRect::new(
        code_x as f64,
        base.y0,
        x1 as f64,
        base.y1,
    ))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Normal,
    Highlight,
    DiffAdd,
    DiffDelete,
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordHighlight {
    pub word: String,
    pub count: Option<usize>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineDirectives {
    pub kind: Option<LineKind>,
    pub focus: bool,
    pub word_highlights: Vec<WordHighlight>,
}

impl LineDirectives {
    pub fn merge_from(&mut self, other: LineDirectives) {
        if self.kind.is_none() {
            self.kind = other.kind;
        }
        if other.focus {
            self.focus = true;
        }
        self.word_highlights.extend(other.word_highlights);
    }

    pub fn is_empty(&self) -> bool {
        self.kind.is_none() && !self.focus && self.word_highlights.is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct ProcessedCode {
    pub clean_code: String,
    pub line_directives: Vec<LineDirectives>,
}

static DIRECTIVE_RE: OnceLock<regex::Regex> = OnceLock::new();

fn directive_regex() -> &'static regex::Regex {
    DIRECTIVE_RE.get_or_init(|| {
        regex::Regex::new(r"\[!code\s+([^\s\]]+)\]").expect("valid directive regex")
    })
}

fn strip_empty_comment(mut s: &str) -> &str {
    loop {
        let trimmed = s.trim_end();
        if let Some(stripped) = trimmed.strip_suffix("*/") {
            if let Some(idx) = stripped.rfind("/*") {
                let inner = &stripped[idx + 2..];
                if inner.trim().is_empty() {
                    s = &stripped[..idx];
                    continue;
                }
            }
        }
        if let Some(stripped) = trimmed.strip_suffix("-->") {
            if let Some(idx) = stripped.rfind("<!--") {
                let inner = &stripped[idx + 4..];
                if inner.trim().is_empty() {
                    s = &stripped[..idx];
                    continue;
                }
            }
        }
        if let Some(idx) = trimmed.rfind("//") {
            let inner = &trimmed[idx + 2..];
            if inner.trim().is_empty() {
                s = &trimmed[..idx];
                continue;
            }
        }
        if let Some(idx) = trimmed.rfind("--") {
            let inner = &trimmed[idx + 2..];
            if inner.trim().is_empty() {
                s = &trimmed[..idx];
                continue;
            }
        }
        if let Some(idx) = trimmed.rfind('#') {
            let inner = &trimmed[idx + 1..];
            if inner.trim().is_empty() {
                s = &trimmed[..idx];
                continue;
            }
        }
        break;
    }
    s
}

pub fn parse_line_directives(line: &str) -> (String, LineDirectives, bool) {
    if !line.contains("[!code") {
        return (line.to_string(), LineDirectives::default(), false);
    }

    let re = directive_regex();
    let mut dirs = LineDirectives::default();

    for cap in re.captures_iter(line) {
        let val = &cap[1];
        match val {
            "highlight" => dirs.kind = Some(LineKind::Highlight),
            "++" => dirs.kind = Some(LineKind::DiffAdd),
            "--" => dirs.kind = Some(LineKind::DiffDelete),
            "error" => dirs.kind = Some(LineKind::Error),
            "warning" => dirs.kind = Some(LineKind::Warning),
            "focus" => dirs.focus = true,
            _ if val.starts_with("word:") => {
                let rest = &val[5..];
                let parts: Vec<&str> = rest.split(':').collect();
                if parts.len() > 1 {
                    if let Ok(count) = parts.last().unwrap().parse::<usize>() {
                        let word = parts[..parts.len() - 1].join(":");
                        dirs.word_highlights.push(WordHighlight {
                            word,
                            count: Some(count),
                        });
                    } else {
                        dirs.word_highlights.push(WordHighlight {
                            word: rest.to_string(),
                            count: None,
                        });
                    }
                } else {
                    dirs.word_highlights.push(WordHighlight {
                        word: rest.to_string(),
                        count: None,
                    });
                }
            }
            _ => {}
        }
    }

    let stripped_directives = re.replace_all(line, "");
    let stripped_comments = strip_empty_comment(&stripped_directives);
    let cleaned = stripped_comments.trim_end().to_string();

    let is_directive_only = cleaned.trim().is_empty() && !dirs.is_empty();

    (cleaned, dirs, is_directive_only)
}

pub fn preprocess_code(raw_code: &str) -> ProcessedCode {
    let mut buffered_directives = LineDirectives::default();
    let mut clean_lines: Vec<String> = Vec::new();
    let mut line_directives: Vec<LineDirectives> = Vec::new();

    for line in raw_code.lines() {
        let (cleaned, mut dirs, is_directive_only) = parse_line_directives(line);
        if is_directive_only {
            buffered_directives.merge_from(dirs);
            continue;
        }

        if !buffered_directives.is_empty() {
            let mut merged = std::mem::take(&mut buffered_directives);
            merged.merge_from(dirs);
            dirs = merged;
        }

        clean_lines.push(cleaned);
        line_directives.push(dirs);
    }

    let clean_code = clean_lines.join("\n");
    ProcessedCode {
        clean_code,
        line_directives,
    }
}

use crate::code_morph::{
    enter_progress as morph_enter, layout_words, leave_progress as morph_leave, lerp_color4f,
    plan_morph, split_words, stagger_progress, WordToken, MORPH_SLIDE_PX,
};

fn build_step_word_markup(text: &str, color: Color4f, bold: bool, italic: bool) -> String {
    let mut markup = format!("<span color=\"{}\">", color_to_hex_alpha(color));
    if bold {
        markup.push_str("<b>");
    }
    if italic {
        markup.push_str("<i>");
    }
    markup.push_str(&escape_markup(text));
    if italic {
        markup.push_str("</i>");
    }
    if bold {
        markup.push_str("</b>");
    }
    markup.push_str("</span>");
    markup
}

fn measure_step_words(
    words: &[WordToken],
    font_family: &str,
    font_registry: &FontRegistry,
    font_size: f32,
    paragraph_cache: Option<&ParagraphCache>,
) -> HashMap<(String, bool, bool), f32> {
    let mut map: HashMap<(String, bool, bool), f32> = HashMap::new();
    for w in words {
        let key = (w.text.clone(), w.bold, w.italic);
        if map.contains_key(&key) || w.text == "\n" {
            continue;
        }
        let params = TextRenderParams {
            text: &w.text,
            font_family,
            font_size,
            font_weight: if w.bold { 700 } else { 500 },
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            ..Default::default()
        };
        let width = if let Some(cache) = paragraph_cache {
            let p_key = hash_paragraph_key("morph_word", &params, 100_000.0);
            cache.with_cached_or_create(p_key, &params, font_registry, 100_000.0, |p| {
                p.max_intrinsic_width()
            })
        } else {
            create_paragraph(&params, font_registry, 100_000.0).max_intrinsic_width()
        };
        map.insert(key, width);
    }
    map
}

/// Steps mode (`codeSteps`): token-level morph between highlighted steps with
/// humanized per-token stagger. Typing attrs are intentionally ignored here —
/// the typewriter reveal and the morph fight over the same entering tokens.
/// Always uses the manual word layout (even when settled) so morph boundaries
/// never pop.
#[allow(clippy::too_many_arguments)]
fn render_steps_mode(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    language: Language,
    theme: &Theme,
    font_registry: &FontRegistry,
    local_time: f64,
    base_font_size: f32,
    font_family: &str,
    line_height_mult: f32,
    fit_mode: CodeFitMode,
    highlight_lines: &[usize],
    show_line_numbers: bool,
    wrap: bool,
    show_scrollbar: bool,
    header_h: f32,
    paragraph_cache: Option<&ParagraphCache>,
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

    // Preprocess all steps once so autoFit stays stable across morph frames.
    let proc_steps: Vec<ProcessedCode> = steps.iter().map(|step| preprocess_code(step)).collect();
    let proc_from = &proc_steps[from_idx];
    let proc_to = &proc_steps[to_idx];
    let from_lines = split_tokens_per_line(&highlight_code(&proc_from.clean_code, language, theme));
    let to_lines = split_tokens_per_line(&highlight_code(&proc_to.clean_code, language, theme));

    // Word streams (no typewriter reveal in steps mode: morphs humanize
    // through per-token stagger instead).
    let from_words = split_words(&from_lines);
    let to_words = split_words(&to_lines);

    let plan = plan_morph(&from_words, &to_words);

    // Humanized stagger seed: morphSeed, else the typing seed, else default.
    let humanize = attrs
        .get("humanize")
        .and_then(|v| v.as_f64())
        .unwrap_or(j2v_animation::DEFAULT_HUMANIZE) as f32;
    let seed = attr_u64(attrs, "morphSeed")
        .or_else(|| attr_u64(attrs, "typingSeed"))
        .unwrap_or(j2v_animation::DEFAULT_TYPING_SEED as u64) as u32;

    let start_y = rect.top() + header_h + CODE_BODY_PAD_TOP;
    let avail_bottom = rect.bottom() - CODE_BODY_PAD_BOTTOM;
    let max_lines = from_lines.len().max(to_lines.len()).max(1);
    let fit_lines = proc_steps
        .iter()
        .map(|ps| ps.clean_code.lines().count().max(1))
        .max()
        .unwrap_or(max_lines);
    let max_line_px_at_base = if fit_mode != CodeFitMode::None {
        proc_steps
            .iter()
            .map(|ps| {
                max_clean_code_line_width(
                    &ps.clean_code,
                    font_family,
                    base_font_size,
                    font_registry,
                    paragraph_cache,
                )
            })
            .fold(0.0f32, f32::max)
    } else {
        0.0
    };
    let font_size = resolve_fitted_code_font_size(
        attrs,
        fit_mode,
        base_font_size,
        max_line_px_at_base,
        fit_lines,
        rect.width(),
        avail_bottom - start_y,
        show_line_numbers,
        line_height_mult,
    );

    let line_height = font_size * line_height_mult;
    let gutter_lines = fit_lines.max(max_lines);
    let gutter_w = if show_line_numbers {
        gutter_width_for(gutter_lines, font_size)
    } else {
        20.0
    };
    let gutter_pad = 14.0;
    let code_x = rect.left() + gutter_w + gutter_pad;
    let code_width = (rect.width() - gutter_w - gutter_pad - 16.0).max(40.0);
    let max_w = if wrap { code_width } else { 100_000.0 };
    let avail_h = (avail_bottom - start_y).max(line_height);

    // Measure + lay out both sides.
    let mut all_words = from_words.clone();
    all_words.extend(to_words.iter().cloned());
    let widths = measure_step_words(&all_words, font_family, font_registry, font_size, paragraph_cache);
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
    let first_row = to_rows
        .iter()
        .position(|&l| l + 1 >= first_line)
        .unwrap_or(0);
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
        let markup = build_step_word_markup(text, color, bold, italic);
        let params = TextRenderParams {
            text: &markup,
            font_family,
            font_size,
            font_weight: if bold { 700 } else { 500 },
            color,
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: Some(line_height_mult),
            ..Default::default()
        };
        if let Some(cache) = paragraph_cache {
            let key = hash_paragraph_key("step_word", &params, 100_000.0);
            cache.with_cached_or_create(key, &params, font_registry, 100_000.0, |para| {
                render_text_paragraph(canvas, para, Point::new(code_x + x, y));
            });
        } else {
            let para = create_paragraph(&params, font_registry, 100_000.0);
            render_text_paragraph(canvas, &para, Point::new(code_x + x, y));
        }
    };
    let visible = |y: f32| y + line_height > start_y && y < avail_bottom;

    // Movers glide position + color, each on its own staggered sub-window.
    // Row-split pieces zip in order; each side slices its own char range
    // (mover pairs share identical text).
    for (fi, ti) in &plan.movers {
        let pi = stagger_progress(p, *ti, seed, humanize);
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
            let y = start_y + (fy + (ty - fy) * pi) - skip_px;
            if !visible(y) {
                continue;
            }
            draw_word(
                canvas,
                &piece_text,
                lerp_color4f(from_w.color, to_w.color, pi),
                if pi < 0.5 { from_w.bold } else { to_w.bold },
                if pi < 0.5 { from_w.italic } else { to_w.italic },
                fx + (tx - fx) * pi,
                y,
            );
        }
    }
    // Leavers fade + slide down on staggered sub-windows.
    for fi in &plan.leavers {
        let lp = morph_leave(stagger_progress(p, *fi, seed, humanize));
        if lp <= 0.0 {
            continue;
        }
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
    // Enterers fade + slide up on staggered sub-windows.
    for ti in &plan.enterers {
        let ep = morph_enter(stagger_progress(p, *ti, seed, humanize));
        if ep <= 0.0 {
            continue;
        }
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

    // Line numbers + highlight bands from the target rows.
    let digits = gutter_lines.to_string().len();
    let mut prev_line = usize::MAX;
    for (r, &line_idx) in to_rows.iter().enumerate() {
        let y = start_y + row_top(r) - skip_px;
        if y + line_height <= start_y || y >= avail_bottom {
            continue;
        }
        let line_num = line_idx + 1;
        let is_dir_hl = proc_to.line_directives.get(line_idx).and_then(|d| d.kind).is_some();
        if highlight_lines.contains(&line_num) || is_dir_hl {
            let kind = proc_to.line_directives.get(line_idx).and_then(|d| d.kind).unwrap_or(LineKind::Highlight);
            let (bg_color, bar_color) = match kind {
                LineKind::Highlight => (
                    Color4f::new(0.22, 0.74, 0.97, 0.15),
                    Color4f::new(0.22, 0.74, 0.97, 1.0),
                ),
                LineKind::DiffAdd => (
                    Color4f::new(0.13, 0.77, 0.37, 0.18),
                    Color4f::new(0.13, 0.77, 0.37, 1.0),
                ),
                LineKind::DiffDelete => (
                    Color4f::new(0.94, 0.27, 0.27, 0.18),
                    Color4f::new(0.94, 0.27, 0.27, 1.0),
                ),
                LineKind::Error => (
                    Color4f::new(0.94, 0.27, 0.27, 0.22),
                    Color4f::new(0.94, 0.27, 0.27, 1.0),
                ),
                LineKind::Warning => (
                    Color4f::new(0.96, 0.62, 0.07, 0.20),
                    Color4f::new(0.96, 0.62, 0.07, 1.0),
                ),
                LineKind::Normal => (
                    Color4f::new(0.22, 0.74, 0.97, 0.15),
                    Color4f::new(0.22, 0.74, 0.97, 1.0),
                ),
            };
            let hl_rect = Rect::from_xywh(rect.left() + 2.0, y, rect.width() - 4.0, line_height);
            let mut hl_paint = Paint::default();
            hl_paint.set_style(PaintStyle::Fill);
            hl_paint.set_color4f(bg_color, None);
            canvas.draw_rect(hl_rect, &hl_paint);
            let bar_rect = Rect::from_xywh(rect.left() + 2.0, y, 3.5, line_height);
            let mut bar_paint = Paint::default();
            bar_paint.set_color4f(bar_color, None);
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
            let num_w = gutter_w - 6.0 - gutter_pad;
            if let Some(cache) = paragraph_cache {
                let key = hash_paragraph_key("steps_num", &num_params, num_w);
                cache.with_cached_or_create(key, &num_params, font_registry, num_w, |num_p| {
                    let num_y = y + ((line_height - num_p.height()).max(0.0)) / 2.0;
                    render_text_paragraph(canvas, num_p, Point::new(rect.left() + 6.0, num_y));
                });
            } else {
                let num_p = create_paragraph(&num_params, font_registry, num_w);
                let num_y = y + ((line_height - num_p.height()).max(0.0)) / 2.0;
                render_text_paragraph(canvas, &num_p, Point::new(rect.left() + 6.0, num_y));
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
    style: Option<&Style>,
    font_registry: &FontRegistry,
    active_state: Option<&ActiveNodeState>,
    paragraph_cache: Option<&ParagraphCache>,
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

    let show_line_numbers = attr_bool(attrs, "showLineNumbers", true);
    let fit_mode = resolve_code_fit_mode(attrs);
    let wrap = attrs
        .get("wrap")
        .and_then(|v| v.as_bool())
        .unwrap_or(fit_mode == CodeFitMode::None);
    let has_explicit_scroll = attrs.contains_key("startLine")
        || attrs.contains_key("scrollFrom")
        || attrs.contains_key("scrollTo");
    let typing = attr_bool(attrs, "typing", false);
    // Only draw an internal vertical scrollbar automatically when the node is
    // actively scrolling or typing; static frames omit browser-like scrollbars
    // unless `showScrollbar: true` is explicitly set.
    let show_scrollbar = attrs
        .get("showScrollbar")
        .and_then(|v| v.as_bool())
        .unwrap_or(has_explicit_scroll || typing);
    // The editor chrome (background, border, title bar) is opt-in. When it is
    // off, the node only paints code, so CSS backgrounds can supply a backdrop.
    let show_frame = attr_bool(attrs, "showFrame", false);
    let header_h = if show_frame { CODE_HEADER_HEIGHT } else { 0.0 };

    let base_font_size = attrs
        .get("fontSize")
        .and_then(|v| v.as_f64())
        .map(|f| f as f32)
        .or_else(|| style_font_size_pts(style))
        .unwrap_or(20.0)
        .max(1.0);
    let font_family = attrs
        .get("fontFamily")
        .and_then(|v| v.as_str())
        .or_else(|| style.and_then(|s| s.font_family.as_deref()))
        .unwrap_or(DEFAULT_MONO);
    let line_height_mult = resolve_code_line_height_mult(attrs, style, base_font_size);

    let highlight_lines: Vec<usize> = attrs
        .get("highlightLines")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_u64().map(|n| n as usize))
                .collect()
        })
        .unwrap_or_default();

    // 1. Draw outer code editor window (only when `showFrame` is enabled).
    let radius = CODE_CORNER_RADIUS;
    let rrect = RRect::new_rect_xy(rect, radius, radius);

    if show_frame {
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
    }

    canvas.save();
    if show_frame {
        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);
    } else {
        canvas.clip_rect(rect, skia_safe::ClipOp::Intersect, true);
    }

    if show_frame {
        // 2. Draw window title bar
        let header_rect = Rect::from_xywh(rect.left(), rect.top(), rect.width(), header_h);
        let mut header_paint = Paint::default();
        header_paint.set_style(PaintStyle::Fill);
        header_paint.set_color4f(Color4f::new(0.05, 0.06, 0.10, 0.98), None);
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
            Color4f::new(1.0, 0.37, 0.34, 1.0),  // Red
            Color4f::new(1.0, 0.74, 0.18, 1.0),  // Yellow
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

        // Window title text. `title`/`filename` is intentionally ignored when
        // the frame is hidden, so authors can keep one set of attrs either way.
        let title = attrs
            .get("title")
            .or_else(|| attrs.get("filename"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| default_title_for_lang(&lang_key).to_string());
        let title_params = TextRenderParams {
            text: &title,
            font_family: DEFAULT_SANS,
            font_size: 15.0,
            font_weight: 600,
            color: Color4f::new(0.6, 0.65, 0.75, 1.0),
            text_align: skia_safe::textlayout::TextAlign::Left,
            ..Default::default()
        };
        render_cached_paragraph_or_create(
            canvas,
            Point::new(rect.left() + 90.0, rect.top() + 12.0),
            "code_title",
            &title_params,
            font_registry,
            400.0,
            paragraph_cache,
        );
    }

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
            base_font_size,
            font_family,
            line_height_mult,
            fit_mode,
            &highlight_lines,
            show_line_numbers,
            wrap,
            show_scrollbar,
            header_h,
            paragraph_cache,
        );
        canvas.restore();
        return;
    }

    // 3. Preprocess inline control commands and tree-sitter highlight
    let processed = preprocess_code(code);
    let clean_code = &processed.clean_code;
    let line_directives = &processed.line_directives;
    let has_any_focus = line_directives.iter().any(|d| d.focus);

    let tokens = highlight_code(clean_code, language, &theme);
    let mut all_lines = split_tokens_per_line(&tokens);
    while all_lines.len() < line_directives.len() {
        all_lines.push(Vec::new());
    }
    let total_lines = all_lines.len();

    // 4. Human typing: seeded jitter + pauses (punctuation, word starts,
    // newlines); the last char lands exactly on time. Static renders
    // (no clock) show the final state.
    let code_chars: Vec<char> = clean_code.chars().collect();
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

    let gutter_pad = 14.0;
    let start_y = rect.top() + header_h + CODE_BODY_PAD_TOP;
    let avail_bottom = rect.bottom() - CODE_BODY_PAD_BOTTOM;

    // Auto-fit font size when requested so long lines scale to fit inside
    // narrow panels without mid-string wrapping or horizontal clipping.
    // Always measure the full pre-typing `clean_code` lines so typing does
    // not jump the font size mid-animation, and cache across frames.
    let max_line_px_at_base = if fit_mode != CodeFitMode::None
        || !wrap
        || attrs.contains_key("scrollX")
        || attrs.contains_key("scrollXFrom")
        || attrs.contains_key("scrollXTo")
        || attr_bool(attrs, "horizontalScroll", false)
    {
        max_clean_code_line_width(
            clean_code,
            font_family,
            base_font_size,
            font_registry,
            paragraph_cache,
        )
    } else {
        0.0
    };

    let font_size = resolve_fitted_code_font_size(
        attrs,
        fit_mode,
        base_font_size,
        max_line_px_at_base,
        total_lines,
        rect.width(),
        avail_bottom - start_y,
        show_line_numbers,
        line_height_mult,
    );

    let line_height = font_size * line_height_mult;
    let gutter_w = if show_line_numbers {
        gutter_width_for(total_lines, font_size)
    } else {
        20.0
    };
    // Numbers right-align 14px inside the gutter; code starts 14px after it.
    let code_x = rect.left() + gutter_w + gutter_pad;
    let code_width = (rect.width() - gutter_w - gutter_pad - 16.0).max(40.0);
    let layout_width = if wrap { code_width } else { 100_000.0 };
    let avail_h = (avail_bottom - start_y).max(line_height);
    let max_line_px = if base_font_size > 0.0 {
        max_line_px_at_base * (font_size / base_font_size)
    } else {
        max_line_px_at_base
    };
    let scroll_x = if !wrap {
        resolve_horizontal_scroll(attrs, local_time, (max_line_px - code_width).max(0.0))
    } else {
        0.0
    };
    let code_draw_x = code_x - scroll_x;

    // 5. Lay out every line (one paragraph each) for heights + scrollbar math.
    struct LaidLine {
        markup: String,
        height: f32,
        para: Option<Paragraph>,
    }
    let mut laid: Vec<LaidLine> = Vec::with_capacity(lines.len().max(1));
    for (line_idx, line_tokens) in lines.iter().enumerate() {
        let markup = line_markup(line_tokens);
        let params = TextRenderParams {
            text: &markup,
            font_family,
            font_size,
            font_weight: 500,
            color: DEFAULT_CODE_FG,
            text_align: skia_safe::textlayout::TextAlign::Left,
            line_height: Some(line_height_mult),
            ..Default::default()
        };
        let (height, para) = if let Some(cache) = paragraph_cache {
            let key = hash_paragraph_key(&format!("code_line_{}", line_idx), &params, layout_width);
            let h = cache.with_cached_or_create(key, &params, font_registry, layout_width, |p| p.height().max(line_height));
            (h, None)
        } else {
            let p = create_paragraph(&params, font_registry, layout_width);
            let h = p.height().max(line_height);
            (h, Some(p))
        };
        laid.push(LaidLine { markup, height, para });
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
        let dirs = line_directives.get(idx);
        let is_focused = dirs.map(|d| d.focus).unwrap_or(false);
        let is_dimmed = has_any_focus && !is_focused;

        if is_dimmed {
            let line_bounds = Rect::from_xywh(
                rect.left(),
                y,
                rect.width(),
                laid_line.height,
            );
            let mut dim_paint = Paint::default();
            dim_paint.set_alpha_f(0.32);
            let rec = skia_safe::canvas::SaveLayerRec::default()
                .bounds(&line_bounds)
                .paint(&dim_paint);
            canvas.save_layer(&rec);
        }

        let is_hl_attr = highlight_lines.contains(&line_num);
        let kind = dirs.and_then(|d| d.kind).unwrap_or_else(|| {
            if is_hl_attr {
                LineKind::Highlight
            } else {
                LineKind::Normal
            }
        });

        // Highlight/Diff/Error/Warning background band
        if kind != LineKind::Normal {
            let (bg_color, bar_color) = match kind {
                LineKind::Highlight => (
                    Color4f::new(0.22, 0.74, 0.97, 0.15),
                    Color4f::new(0.22, 0.74, 0.97, 1.0),
                ),
                LineKind::DiffAdd => (
                    Color4f::new(0.13, 0.77, 0.37, 0.18),
                    Color4f::new(0.13, 0.77, 0.37, 1.0),
                ),
                LineKind::DiffDelete => (
                    Color4f::new(0.94, 0.27, 0.27, 0.18),
                    Color4f::new(0.94, 0.27, 0.27, 1.0),
                ),
                LineKind::Error => (
                    Color4f::new(0.94, 0.27, 0.27, 0.22),
                    Color4f::new(0.94, 0.27, 0.27, 1.0),
                ),
                LineKind::Warning => (
                    Color4f::new(0.96, 0.62, 0.07, 0.20),
                    Color4f::new(0.96, 0.62, 0.07, 1.0),
                ),
                LineKind::Normal => unreachable!(),
            };
            let hl_rect = Rect::from_xywh(
                rect.left() + 2.0,
                y,
                rect.width() - 4.0,
                laid_line.height,
            );
            let mut hl_paint = Paint::default();
            hl_paint.set_style(PaintStyle::Fill);
            hl_paint.set_color4f(bg_color, None);
            canvas.draw_rect(hl_rect, &hl_paint);

            // Left highlight accent bar
            let bar_rect = Rect::from_xywh(rect.left() + 2.0, y, 3.5, laid_line.height);
            let mut bar_paint = Paint::default();
            bar_paint.set_color4f(bar_color, None);
            canvas.draw_rect(bar_rect, &bar_paint);
        }

        // Draw line number (true source number, even when scrolled).
        if show_line_numbers {
            let num_color = match kind {
                LineKind::Highlight => Color4f::new(0.8, 0.85, 0.95, 0.95),
                LineKind::DiffAdd => Color4f::new(0.3, 0.85, 0.45, 0.95),
                LineKind::DiffDelete => Color4f::new(0.95, 0.4, 0.4, 0.95),
                LineKind::Error => Color4f::new(0.95, 0.4, 0.4, 0.95),
                LineKind::Warning => Color4f::new(0.98, 0.75, 0.25, 0.95),
                LineKind::Normal => {
                    if is_dimmed {
                        Color4f::new(0.35, 0.4, 0.5, 0.3)
                    } else {
                        Color4f::new(0.35, 0.4, 0.5, 0.6)
                    }
                }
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
            let num_w = gutter_w - 6.0 - gutter_pad;
            if let Some(cache) = paragraph_cache {
                let key = hash_paragraph_key("code_num", &num_params, num_w);
                cache.with_cached_or_create(key, &num_params, font_registry, num_w, |num_p| {
                    let num_y = y + ((line_height - num_p.height()).max(0.0)) / 2.0;
                    render_text_paragraph(canvas, num_p, Point::new(rect.left() + 6.0, num_y));
                });
            } else {
                let num_p = create_paragraph(&num_params, font_registry, num_w);
                let num_y = y + ((line_height - num_p.height()).max(0.0)) / 2.0;
                render_text_paragraph(canvas, &num_p, Point::new(rect.left() + 6.0, num_y));
            }
        }

        // Diff gutter marker (+ / -)
        let diff_marker = match kind {
            LineKind::DiffAdd => Some(("+", Color4f::new(0.13, 0.77, 0.37, 0.95))),
            LineKind::DiffDelete => Some(("-", Color4f::new(0.94, 0.27, 0.27, 0.95))),
            _ => None,
        };
        if let Some((symbol, marker_color)) = diff_marker {
            let marker_params = TextRenderParams {
                text: symbol,
                font_family: DEFAULT_MONO,
                font_size: font_size * 0.9,
                font_weight: 700,
                color: marker_color,
                text_align: skia_safe::textlayout::TextAlign::Left,
                ..Default::default()
            };
            let marker_p = create_paragraph(&marker_params, font_registry, 20.0);
            let marker_y = y + ((line_height - marker_p.height()).max(0.0)) / 2.0;
            render_text_paragraph(canvas, &marker_p, Point::new(rect.left() + 8.0, marker_y));
        }

        // Draw word highlight pills and paragraph
        let draw_word_pills = |para: &Paragraph| {
            if let Some(d) = dirs {
                if !d.word_highlights.is_empty() {
                    let clean_line_text: String = lines
                        .get(idx)
                        .map(|toks| toks.iter().map(|t| t.text.as_str()).collect())
                        .unwrap_or_default();

                    for wh in &d.word_highlights {
                        if wh.word.is_empty() {
                            continue;
                        }
                        let mut count = 0;
                        let max_count = wh.count.unwrap_or(usize::MAX);
                        let mut start_search = 0;
                        while count < max_count {
                            if let Some(found_idx) = clean_line_text[start_search..].find(&wh.word) {
                                let byte_start = start_search + found_idx;
                                let byte_end = byte_start + wh.word.len();
                                start_search = byte_end;
                                count += 1;

                                let utf16_start = clean_line_text[..byte_start].encode_utf16().count();
                                let utf16_end = utf16_start + wh.word.encode_utf16().count();

                                let boxes = para.get_rects_for_range(
                                    utf16_start..utf16_end,
                                    RectHeightStyle::Tight,
                                    RectWidthStyle::Tight,
                                );
                                for b in boxes {
                                    let r = b.rect;
                                    if r.width() <= 0.0 || r.height() <= 0.0 {
                                        continue;
                                    }
                                    let pad_x = 3.0;
                                    let pad_y = 1.5;
                                    let pill_rect = Rect::from_ltrb(
                                        code_draw_x + r.left() - pad_x,
                                        y + r.top() - pad_y,
                                        code_draw_x + r.right() + pad_x,
                                        y + r.bottom() + pad_y,
                                    );
                                    let pill_rrect = RRect::new_rect_xy(pill_rect, 4.0, 4.0);

                                    let mut pill_paint = Paint::default();
                                    pill_paint.set_style(PaintStyle::Fill);
                                    pill_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.25), None);
                                    pill_paint.set_anti_alias(true);
                                    canvas.draw_rrect(pill_rrect, &pill_paint);

                                    let mut stroke_paint = Paint::default();
                                    stroke_paint.set_style(PaintStyle::Stroke);
                                    stroke_paint.set_stroke_width(1.0);
                                    stroke_paint.set_color4f(Color4f::new(0.22, 0.74, 0.97, 0.65), None);
                                    stroke_paint.set_anti_alias(true);
                                    canvas.draw_rrect(pill_rrect, &stroke_paint);
                                }
                            } else {
                                break;
                            }
                        }
                    }
                }
            }
        };

        canvas.save();
        if !wrap {
            let code_clip = Rect::from_ltrb(
                code_x,
                rect.top(),
                (rect.right() - 16.0).max(code_x + 1.0),
                rect.bottom(),
            );
            canvas.clip_rect(code_clip, skia_safe::ClipOp::Intersect, true);
        }
        if let Some(ref p) = laid_line.para {
            draw_word_pills(p);
            render_text_paragraph(canvas, p, Point::new(code_draw_x, y));
        } else if let Some(cache) = paragraph_cache {
            let params = TextRenderParams {
                text: &laid_line.markup,
                font_family,
                font_size,
                font_weight: 500,
                color: DEFAULT_CODE_FG,
                text_align: skia_safe::textlayout::TextAlign::Left,
                line_height: Some(line_height_mult),
                ..Default::default()
            };
            let key = hash_paragraph_key(&format!("code_line_{}", idx), &params, layout_width);
            cache.with_cached_or_create(key, &params, font_registry, layout_width, |para| {
                draw_word_pills(para);
                render_text_paragraph(canvas, para, Point::new(code_draw_x, y));
            });
        }
        canvas.restore();

        if is_dimmed {
            canvas.restore();
        }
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

    #[test]
    fn test_preprocess_trailing_directives() {
        let code = r#"const config = defineConfig({
    title: 'My Library' // [!code highlight]
});"#;
        let proc = preprocess_code(code);
        assert_eq!(proc.clean_code, "const config = defineConfig({\n    title: 'My Library'\n});");
        assert_eq!(proc.line_directives.len(), 3);
        assert_eq!(proc.line_directives[0].kind, None);
        assert_eq!(proc.line_directives[1].kind, Some(LineKind::Highlight));
        assert_eq!(proc.line_directives[2].kind, None);
    }

    #[test]
    fn test_preprocess_diff_markers() {
        let code = r#"export default {
    preprocess: [vitePreprocess()],             // [!code --]
    preprocess: [vitePreprocess(), docsmith()], // [!code ++]
};"#;
        let proc = preprocess_code(code);
        assert_eq!(
            proc.clean_code,
            "export default {\n    preprocess: [vitePreprocess()],\n    preprocess: [vitePreprocess(), docsmith()],\n};"
        );
        assert_eq!(proc.line_directives[1].kind, Some(LineKind::DiffDelete));
        assert_eq!(proc.line_directives[2].kind, Some(LineKind::DiffAdd));
    }

    #[test]
    fn test_preprocess_focus_error_warning() {
        let code = r#"function setup() {
    const ok = readFile('./page.md');
    const bad = readFile();                  // [!code error]
    const risky = readFileSync('./page.md'); // [!code warning]
    app.use(docsmith());                     // [!code focus]
}"#;
        let proc = preprocess_code(code);
        assert_eq!(proc.line_directives[2].kind, Some(LineKind::Error));
        assert_eq!(proc.line_directives[3].kind, Some(LineKind::Warning));
        assert!(proc.line_directives[4].focus);
    }

    #[test]
    fn test_preprocess_word_highlights() {
        let code = r#"const name = frontmatter.title; // [!code word:name]
const a = a + a; // [!code word:a:2]"#;
        let proc = preprocess_code(code);
        assert_eq!(
            proc.clean_code,
            "const name = frontmatter.title;\nconst a = a + a;"
        );
        assert_eq!(proc.line_directives[0].word_highlights.len(), 1);
        assert_eq!(proc.line_directives[0].word_highlights[0].word, "name");
        assert_eq!(proc.line_directives[0].word_highlights[0].count, None);

        assert_eq!(proc.line_directives[1].word_highlights.len(), 1);
        assert_eq!(proc.line_directives[1].word_highlights[0].word, "a");
        assert_eq!(proc.line_directives[1].word_highlights[0].count, Some(2));
    }

    #[test]
    fn test_preprocess_dedicated_comment_lines() {
        let code = r#"// [!code ++]
const x = 1;
// [!code focus]
// [!code --]
const y = 2;"#;
        let proc = preprocess_code(code);
        assert_eq!(proc.clean_code, "const x = 1;\nconst y = 2;");
        assert_eq!(proc.line_directives.len(), 2);
        assert_eq!(proc.line_directives[0].kind, Some(LineKind::DiffAdd));
        assert_eq!(proc.line_directives[1].kind, Some(LineKind::DiffDelete));
        assert!(proc.line_directives[1].focus);
    }

    #[test]
    fn test_preprocess_comment_formats() {
        let py = "print('hi') # [!code highlight]";
        let sql = "SELECT * FROM users; -- [!code ++]";
        let c = "int x = 0; /* [!code error] */";
        let html = "<div>hello</div> <!-- [!code warning] -->";

        let p_py = preprocess_code(py);
        assert_eq!(p_py.clean_code, "print('hi')");
        assert_eq!(p_py.line_directives[0].kind, Some(LineKind::Highlight));

        let p_sql = preprocess_code(sql);
        assert_eq!(p_sql.clean_code, "SELECT * FROM users;");
        assert_eq!(p_sql.line_directives[0].kind, Some(LineKind::DiffAdd));

        let p_c = preprocess_code(c);
        assert_eq!(p_c.clean_code, "int x = 0;");
        assert_eq!(p_c.line_directives[0].kind, Some(LineKind::Error));

        let p_html = preprocess_code(html);
        assert_eq!(p_html.clean_code, "<div>hello</div>");
        assert_eq!(p_html.line_directives[0].kind, Some(LineKind::Warning));
    }

    #[test]
    fn test_render_rich_code_with_all_directives() {
        let font_reg = FontRegistry::new();
        let mut surface = skia_safe::surfaces::raster_n32_premul((800, 600)).unwrap();
        let canvas = surface.canvas();

        let code = r#"// [!code focus]
const config = defineConfig({
    title: 'My Library' // [!code highlight]
});
export default {
    old: true, // [!code --]
    new: true, // [!code ++]
};
const err = bad(); // [!code error]
const warn = risk(); // [!code warning]
const word = "test"; // [!code word:test]"#;

        let attrs = HashMap::new();
        render_code_node(
            canvas,
            Rect::from_xywh(20.0, 20.0, 760.0, 560.0),
            code,
            &attrs,
            None,
            &font_reg,
            None,
            None,
        );
    }

    fn render_code_sample(
        attrs: &HashMap<String, serde_json::Value>,
        code: &str,
        rect: Rect,
    ) -> skia_safe::Surface {
        let font_reg = FontRegistry::new();
        let mut surface =
            skia_safe::surfaces::raster_n32_premul((rect.width() as i32, rect.height() as i32))
                .expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_code_node(
            surface.canvas(),
            rect,
            code,
            attrs,
            None,
            &font_reg,
            None,
            None,
        );
        surface
    }

    fn pixel_alpha(surface: &mut skia_safe::Surface, x: i32, y: i32) -> u8 {
        surface.peek_pixels().expect("pixels").get_color((x, y)).a()
    }

    fn first_bright_row(surface: &mut skia_safe::Surface, x_start: i32) -> i32 {
        let pixels = surface.peek_pixels().expect("pixels");
        for y in 0..pixels.height() {
            for x in x_start..pixels.width() {
                let color = pixels.get_color((x, y));
                // Code glyphs use bright theme foregrounds; chrome colors
                // (header, divider, traffic lights, gutter numbers) stay dark.
                if color.a() > 200 {
                    let sum = color.r() as u32 + color.g() as u32 + color.b() as u32;
                    if sum > 400 {
                        return y;
                    }
                }
            }
        }
        -1
    }

    #[test]
    fn test_show_frame_defaults_to_frameless() {
        let rect = Rect::from_wh(400.0, 240.0);
        let mut surface = render_code_sample(&HashMap::new(), "fn main() {}", rect);
        assert_eq!(
            pixel_alpha(&mut surface, 200, 5),
            0,
            "the default rich-code node must not paint editor chrome"
        );
    }

    #[test]
    fn test_show_frame_true_paints_chrome() {
        let mut attrs = HashMap::new();
        attrs.insert("showFrame".to_string(), serde_json::json!(true));
        attrs.insert("title".to_string(), serde_json::json!("main.rs"));
        let mut surface = render_code_sample(&attrs, "fn main() {}", Rect::from_wh(400.0, 240.0));
        assert!(
            pixel_alpha(&mut surface, 200, 5) > 0,
            "showFrame:true must paint the title bar"
        );
    }

    #[test]
    fn test_show_frame_false_is_inert_for_title() {
        let mut attrs = HashMap::new();
        attrs.insert("showFrame".to_string(), serde_json::json!(false));
        attrs.insert("title".to_string(), serde_json::json!("main.rs"));
        let mut surface = render_code_sample(&attrs, "fn main() {}", Rect::from_wh(400.0, 240.0));
        assert_eq!(
            pixel_alpha(&mut surface, 200, 5),
            0,
            "title/filename must not draw without a frame"
        );
    }

    #[test]
    fn test_show_frame_controls_body_top() {
        let rect = Rect::from_wh(400.0, 240.0);
        let code = "let message = \"frameless\";";
        let mut frameless = render_code_sample(&HashMap::new(), code, rect);

        let mut attrs = HashMap::new();
        attrs.insert("showFrame".to_string(), serde_json::json!(true));
        // Empty title keeps header text out of the bright-pixel scan.
        attrs.insert("title".to_string(), serde_json::json!(""));
        let mut framed = render_code_sample(&attrs, code, rect);

        let frameless_top = first_bright_row(&mut frameless, 100);
        let framed_top = first_bright_row(&mut framed, 100);

        assert!(
            (CODE_BODY_PAD_TOP as i32..CODE_HEADER_HEIGHT as i32).contains(&frameless_top),
            "frameless body should start right after the top padding, got {frameless_top}"
        );
        assert!(
            framed_top >= (CODE_HEADER_HEIGHT + CODE_BODY_PAD_TOP) as i32,
            "framed body should start below the header, got {framed_top}"
        );
    }

    #[test]
    fn test_steps_mode_respects_show_frame() {
        let rect = Rect::from_wh(400.0, 240.0);
        let mut attrs = HashMap::new();
        attrs.insert(
            "codeSteps".to_string(),
            serde_json::json!([
                "let step_value = compute(1);",
                "let step_value = compute(2);"
            ]),
        );
        attrs.insert("title".to_string(), serde_json::json!(""));

        let mut frameless = render_code_sample(&attrs, "", rect);
        let frameless_top = first_bright_row(&mut frameless, 100);
        assert_eq!(pixel_alpha(&mut frameless, 200, 5), 0);
        assert!(
            frameless_top < CODE_HEADER_HEIGHT as i32,
            "steps content should start in the body when frameless, got {frameless_top}"
        );

        attrs.insert("showFrame".to_string(), serde_json::json!(true));
        let mut framed = render_code_sample(&attrs, "", rect);
        assert!(pixel_alpha(&mut framed, 200, 5) > 0);
        assert!(
            first_bright_row(&mut framed, 100) >= (CODE_HEADER_HEIGHT + CODE_BODY_PAD_TOP) as i32,
            "steps content should start below the header when framed"
        );
    }

    #[test]
    fn test_rich_code_auto_fit_and_no_static_scrollbar() {
        let rect = Rect::from_wh(492.0, 140.0);
        let long_json = "{\"very_long_key\": \"this_is_a_very_long_json_value_that_would_wrap_mid_string_in_492px\"}\n{\"a\": 1}\n{\"b\": 2}\n{\"c\": 3}\n{\"d\": 4}\n{\"e\": 5}";
        let mut attrs = HashMap::new();
        attrs.insert("lang".to_string(), serde_json::json!("json"));
        attrs.insert("autoFit".to_string(), serde_json::json!(true));

        let mut surf = render_code_sample(&attrs, long_json, rect);
        // No scrollbar should be painted in a static non-scrolling frame.
        let track_x = (rect.right() - 10.0) as i32;
        let has_scrollbar = (20..120).any(|y| pixel_alpha(&mut surf, track_x, y) > 0);
        assert!(!has_scrollbar, "static rich-code frame must not paint an internal scrollbar");
    }

    #[test]
    fn test_rich_code_horizontal_scroll_shifts_output() {
        let rect = Rect::from_wh(300.0, 120.0);
        let line = "const veryLongIdentifierName = \"tail_marker_visible_when_scrolled_right\";";
        let mut attrs0 = HashMap::new();
        attrs0.insert("wrap".to_string(), serde_json::json!(false));
        attrs0.insert("scrollX".to_string(), serde_json::json!(0));
        let mut s0 = render_code_sample(&attrs0, line, rect);

        let mut attrs1 = HashMap::new();
        attrs1.insert("wrap".to_string(), serde_json::json!(false));
        attrs1.insert("scrollX".to_string(), serde_json::json!("end"));
        let mut s1 = render_code_sample(&attrs1, line, rect);

        let px0 = s0.peek_pixels().unwrap();
        let px1 = s1.peek_pixels().unwrap();
        let mut diffs = 0usize;
        for y in 0..px0.height() {
            for x in 0..px0.width() {
                if px0.get_color((x, y)) != px1.get_color((x, y)) {
                    diffs += 1;
                }
            }
        }
        assert!(diffs > 10, "scrollX=\"end\" must shift rendered pixels");
    }

    #[test]
    fn test_resolve_code_fit_mode_and_line_height_px_conversion() {
        let mut attrs = HashMap::new();
        attrs.insert("fit".to_string(), serde_json::json!(true));
        assert_eq!(resolve_code_fit_mode(&attrs), CodeFitMode::Width);

        attrs.insert("fit".to_string(), serde_json::json!("true"));
        assert_eq!(resolve_code_fit_mode(&attrs), CodeFitMode::Width);

        attrs.insert("fit".to_string(), serde_json::json!("none"));
        attrs.insert("autoFit".to_string(), serde_json::json!(true));
        assert_eq!(resolve_code_fit_mode(&attrs), CodeFitMode::None);

        let mut contain_attrs = HashMap::new();
        contain_attrs.insert("autoFit".to_string(), serde_json::json!("contain"));
        assert_eq!(resolve_code_fit_mode(&contain_attrs), CodeFitMode::Contain);

        let style_px = Style {
            line_height: Some(j2v_types::values::LengthPercentage::Points(36.0)),
            ..Default::default()
        };
        assert_eq!(style_line_height_mult(Some(&style_px), 20.0), Some(1.8));
        assert_eq!(
            resolve_code_line_height_mult(&HashMap::new(), Some(&style_px), 20.0),
            1.8
        );

        let mut attr_px = HashMap::new();
        attr_px.insert("lineHeight".to_string(), serde_json::json!(40.0));
        assert_eq!(resolve_code_line_height_mult(&attr_px, None, 20.0), 2.0);
    }

    #[test]
    fn test_typing_autofit_uses_full_clean_code_for_stable_font_size() {
        let font_reg = FontRegistry::new();
        let rect = Rect::from_wh(320.0, 140.0);
        // Blank line pushes line 3 below y=40 even at shrunk 8px font size so
        // scanning y in 16..38 isolates line 1 in both early and full frames.
        let code = "let a = 1;\n\nlet very_long_line_that_forces_autofit_shrink = \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\";";

        let mut attrs = HashMap::new();
        attrs.insert("autoFit".to_string(), serde_json::json!(true));
        attrs.insert("typing".to_string(), serde_json::json!(true));
        attrs.insert("caret".to_string(), serde_json::json!(false));
        attrs.insert("humanize".to_string(), serde_json::json!(0.0));
        attrs.insert("typingDuration".to_string(), serde_json::json!(2.0));

        // Measure at t=0.15s (only part of line 1 typed) vs final state (t=INFINITY):
        // font size for line 1 must stay identical across typing frames.
        let dummy_resolved = ResolvedNode {
            id: None,
            tag: "rich-code".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "rich-code".to_string(),
                attrs: attrs.clone(),
                content: Some(code.to_string()),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let active_early = ActiveNodeState {
            node: &dummy_resolved,
            local_time: 0.15,
            progress: 0.03,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };

        let mut early_surf = skia_safe::surfaces::raster_n32_premul((320, 140)).unwrap();
        render_code_node(
            early_surf.canvas(),
            rect,
            code,
            &attrs,
            None,
            &font_reg,
            Some(&active_early),
            None,
        );

        let mut full_surf = skia_safe::surfaces::raster_n32_premul((320, 140)).unwrap();
        render_code_node(
            full_surf.canvas(),
            rect,
            code,
            &attrs,
            None,
            &font_reg,
            None,
            None,
        );

        // Compare line 1 glyph vertical bounds in (x in 65..90, y in 16..38):
        // if font size jumped from 20px down to ~8px later, line 1 height/bounds would differ.
        let first_line_bounds = |surf: &mut skia_safe::Surface| -> (i32, i32) {
            let px = surf.peek_pixels().unwrap();
            let mut min_y = i32::MAX;
            let mut max_y = -1;
            for y in 16..38 {
                for x in 65..90 {
                    if px.get_color((x, y)).a() > 128 {
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
            }
            (min_y, max_y)
        };
        let early_bounds = first_line_bounds(&mut early_surf);
        let full_bounds = first_line_bounds(&mut full_surf);
        assert!(early_bounds.1 >= early_bounds.0);
        assert_eq!(
            early_bounds, full_bounds,
            "first line glyph vertical bounds must stay constant during typing when autoFit is enabled"
        );
    }

    #[test]
    fn test_steps_mode_honors_autofit_and_line_height() {
        let rect = Rect::from_wh(280.0, 160.0);
        let mut base_attrs = HashMap::new();
        base_attrs.insert(
            "codeSteps".to_string(),
            serde_json::json!([
                "let step_one_very_long_identifier = compute_value(1, 2, 3, 4);\nlet b = 2;",
                "let step_one_very_long_identifier = compute_value(1, 2, 3, 4);\nlet b = 3;"
            ]),
        );
        base_attrs.insert("lineHeight".to_string(), serde_json::json!(1.2));

        let mut fit_attrs = base_attrs.clone();
        fit_attrs.insert("autoFit".to_string(), serde_json::json!("contain"));

        let mut base_surf = render_code_sample(&base_attrs, "", rect);
        let mut fit_surf = render_code_sample(&fit_attrs, "", rect);

        let mut tall_attrs = base_attrs.clone();
        tall_attrs.insert("lineHeight".to_string(), serde_json::json!(2.6));
        let mut tall_surf = render_code_sample(&tall_attrs, "", rect);

        let diff_count = |a: &mut skia_safe::Surface, b: &mut skia_safe::Surface| -> usize {
            let pa = a.peek_pixels().unwrap();
            let pb = b.peek_pixels().unwrap();
            let mut diffs = 0usize;
            for y in 0..pa.height() {
                for x in 0..pa.width() {
                    if pa.get_color((x, y)) != pb.get_color((x, y)) {
                        diffs += 1;
                    }
                }
            }
            diffs
        };

        assert!(
            diff_count(&mut base_surf, &mut fit_surf) > 20,
            "steps mode must scale/fit differently when autoFit is enabled"
        );
        assert!(
            diff_count(&mut base_surf, &mut tall_surf) > 20,
            "steps mode must honor lineHeight multiplier"
        );
    }

    #[test]
    fn test_steps_mode_gutter_width_stays_stable_across_digit_boundary() {
        let font_reg = FontRegistry::new();
        let rect = Rect::from_wh(400.0, 260.0);
        // Step 0 has 2 lines (1 digit); Step 1 has 12 lines (2 digits).
        // Line 1 is identical in both steps, so its code x-position must not shift.
        let step0 = "const alpha = 1;\nconst beta = 2;";
        let step1 = "const alpha = 1;\nconst l2 = 2;\nconst l3 = 3;\nconst l4 = 4;\nconst l5 = 5;\nconst l6 = 6;\nconst l7 = 7;\nconst l8 = 8;\nconst l9 = 9;\nconst l10 = 10;\nconst l11 = 11;\nconst l12 = 12;";

        let mut attrs = HashMap::new();
        attrs.insert("codeSteps".to_string(), serde_json::json!([step0, step1]));
        attrs.insert("stepDuration".to_string(), serde_json::json!(1.0));
        attrs.insert("showLineNumbers".to_string(), serde_json::json!(true));

        let dummy_resolved = ResolvedNode {
            id: None,
            tag: "rich-code".to_string(),
            resolved_start: 0.0,
            resolved_end: 5.0,
            node: j2v_types::Node {
                tag: "rich-code".to_string(),
                attrs: attrs.clone(),
                ..Default::default()
            },
            children: Vec::new(),
            resolved_attr_times: Default::default(),
        };
        let render_at = |t: f64| {
            let state = ActiveNodeState {
                node: &dummy_resolved,
                local_time: t,
                progress: 0.0,
                enter_progress: 1.0,
                exit_progress: 0.0,
            };
            let mut surf = skia_safe::surfaces::raster_n32_premul((400, 260)).unwrap();
            render_code_node(
                surf.canvas(),
                rect,
                "",
                &attrs,
                None,
                &font_reg,
                Some(&state),
                None,
            );
            // Find leftmost high-alpha pixel in the code area (x >= 55) on line 1 (y in 16..46).
            let px = surf.peek_pixels().unwrap();
            let mut min_x = i32::MAX;
            for y in 16..46 {
                for x in 55..200 {
                    if px.get_color((x, y)).a() > 160 {
                        min_x = min_x.min(x);
                    }
                }
            }
            min_x
        };

        let x_step0 = render_at(0.0);
        let x_step1 = render_at(5.0);
        assert!(x_step0 < 200, "expected visible line-1 code glyph at step 0");
        assert_eq!(
            x_step0, x_step1,
            "code_x must stay identical when codeSteps crosses 9->10 lines (step0={x_step0}, step1={x_step1})"
        );
    }
}
