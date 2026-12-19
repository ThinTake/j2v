//! `<table>` and the rest of the HTML table family — real table layout.
//!
//! The TS node (`packages/core/src/nodes/table.ts`) is a thin wrapper: it
//! creates a real `HTMLTableElement` (plus `thead`/`tbody`/`tfoot`/`tr`/
//! `th`/`td`/`caption`/`colgroup`/`col`), copies camelCase styles onto
//! kebab-case CSS properties, writes `content` as sanitized HTML and sets
//! attrs like `colspan`/`rowspan`/`scope` as DOM attributes. Everything
//! else — column sizing, spanning, border collapsing, caption placement —
//! is the browser's table algorithm.
//!
//! This port reimplements that algorithm for the offline Skia renderer:
//!
//! - **Grid building** — sections → rows → cells, placed in document order
//!   into the first free slot, honouring `colspan`/`rowspan` occupancy
//!   (CSS 2.1 §17.2.1 anonymous table fixups are *not* applied; stray
//!   non-row/cell children are ignored).
//! - **Auto column widths** (§17.5.2.2) — per-column min/max content
//!   widths from shaped text (plus cell padding + borders), then either
//!   `table width` distribution or the max-content sum; leftover space is
//!   distributed proportionally to `max − min`, else equally.
//! - **`table-layout: fixed`** — widths come from `<col>`/`<colgroup>`
//!   widths and the first row's cell widths, remaining space split evenly.
//! - **Row heights** — tallest cell wins; row-spanning cells push their
//!   height into the spanned rows; a definite table/row height is
//!   distributed across rows proportionally to their natural heights.
//! - **Border collapsing** — `borderCollapse: collapse` removes cell
//!   spacing and clips the outer half-border at the table edge (wider/wider
//!   border priority resolution is not implemented; borders are painted
//!   per cell). `separate` (the HTML default) uses `borderSpacing` 2px.
//! - **Cell painting** — background/borders per cell, content-box text with
//!   `text-align`/`vertical-align`, safe inline HTML (`<strong>`, `<span>`,
//!   `<br>`, `<sub>`, …) shaped through the normal text pipeline, and block
//!   children stacked below the text.
//! - **Per-cell animation** — `animationIn`/`animationOut` on `tr`/`td`
//!   rows work exactly as on any other node (the JS demo staggers rows),
//!   and a row/cell without an active state at the current timestamp is
//!   skipped, matching the DOM where not-yet-started rows are absent.
//!
//! HTML user-agent defaults are reproduced verbatim: `th, td` get 1px
//! padding, the table defaults to `border-collapse: separate` with
//! `border-spacing: 2px`, `th` is bold + centered, `vertical-align` inherits
//! from the table (`middle`) and `text-align` inherits for `td` (`left`).

use std::collections::{BTreeMap, HashMap, HashSet};

use glam::Mat4;
use j2v_timeline::query::ActiveNodeState;
use j2v_timeline::types::ResolvedNode;
use j2v_types::style::{
    BorderCollapse, CaptionSide, EmptyCells, Style, TableLayout, TextAlign, VerticalAlign,
};
use j2v_types::values::{LengthPercentage, LengthPercentageAuto};
use kurbo::Rect as KurboRect;
use regex::Regex;
use skia_safe::{Canvas, Color4f, Point, Rect};

use crate::assets::ImageCache;
use crate::borders::{self, BorderSides};
use crate::fonts::FontRegistry;
use crate::lottie_node::LottieCache;
use crate::math_node::MathCache;
use crate::qrcode_node::QrMatrixCache;
use crate::shapes::{render_box_decoration, BoxStyle};
use crate::svg::SvgCache;
use crate::text::{create_paragraph, render_cached_paragraph_or_create, TextRenderParams};
use crate::video::VideoCache;

// ---------------------------------------------------------------------------
// Tags & UA constants
// ---------------------------------------------------------------------------

/// HTML table tags supported by the node family (`table.ts` `TableTags`).
pub const TABLE_TAGS: [&str; 10] = [
    "table", "thead", "tbody", "tfoot", "tr", "th", "td", "caption", "colgroup", "col",
];

/// `true` for any table-family tag.
pub fn is_table_tag(tag: &str) -> bool {
    let lower = tag.to_ascii_lowercase();
    TABLE_TAGS.contains(&lower.as_str())
}

/// Tags that only exist inside a `<table>`; the layout engine drops their
/// boxes (the table renderer positions them itself).
pub fn is_table_internal_tag(tag: &str) -> bool {
    matches!(
        tag.to_ascii_lowercase().as_str(),
        "thead" | "tbody" | "tfoot" | "tr" | "th" | "td" | "caption" | "colgroup" | "col"
    )
}

/// Predicate telling [`layout_table`] whether a `tr` exists at this timestamp.
type RowFilter<'a> = &'a dyn Fn(&ResolvedNode) -> bool;
/// Owned form of [`RowFilter`], used where the map has to outlive the borrow.
type BoxedRowFilter<'a> = Box<dyn Fn(&ResolvedNode) -> bool + 'a>;

/// HTML UA sheet: `th, td { padding: 1px }`.
pub const UA_CELL_PADDING: f32 = 1.0;
/// HTML UA sheet: `table { border-collapse: separate; border-spacing: 2px }`.
pub const UA_BORDER_SPACING: f32 = 2.0;
/// Engine default text size (matches the generic text node default).
pub const UA_FONT_SIZE: f32 = j2v_types::style::DEFAULT_TEXT_FONT_SIZE;

/// Inline tags kept by `sanitizeContent` (`table.ts` `SAFE_INLINE_TAGS`).
pub const SAFE_INLINE_TAGS: [&str; 12] = [
    "strong", "em", "b", "i", "u", "br", "code", "sub", "sup", "mark", "small", "span",
];

pub fn is_safe_inline_tag(tag: &str) -> bool {
    SAFE_INLINE_TAGS.contains(&tag.to_ascii_lowercase().as_str())
}

/// Port of `sanitizeContent`: strips every tag that is not in
/// [`SAFE_INLINE_TAGS`], keeping the safe markup (and its text) intact.
///
/// ```text
/// '<strong>Product</strong> <marquee>Name</marquee>' → '<strong>Product</strong> Name'
/// ```
pub fn sanitize_content(html: &str) -> String {
    static TAG: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = TAG.get_or_init(|| {
        Regex::new(r"(?i)</?([a-zA-Z][a-zA-Z0-9]*)\b[^>]*>").expect("valid table sanitize regex")
    });
    re.replace_all(html, |caps: &regex::Captures<'_>| {
        let name = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        if is_safe_inline_tag(name) {
            caps.get(0).unwrap().as_str().to_string()
        } else {
            String::new()
        }
    })
    .into_owned()
}

/// `true` when content contains `<script>`/`<style>` — the one thing the TS
/// plugin's `validate()` rejects with an error.
pub fn has_unsafe_content(html: &str) -> bool {
    static UNSAFE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = UNSAFE.get_or_init(|| {
        Regex::new(r"(?i)</?(script|style)\b[^>]*>").expect("valid table unsafe-content regex")
    });
    re.is_match(html)
}

// ---------------------------------------------------------------------------
// Attr helpers (attrs are matched case-insensitively: `colSpan` → `colspan`)
// ---------------------------------------------------------------------------

fn attr_value<'a>(
    attrs: &'a HashMap<String, serde_json::Value>,
    name: &str,
) -> Option<&'a serde_json::Value> {
    if let Some(v) = attrs.get(name) {
        return Some(v);
    }
    attrs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

fn attr_number(attrs: &HashMap<String, serde_json::Value>, name: &str) -> Option<f32> {
    match attr_value(attrs, name)? {
        serde_json::Value::Number(n) => n.as_f64().map(|v| v as f32),
        serde_json::Value::String(s) => {
            let t = s.trim().trim_end_matches("px").trim();
            t.parse::<f32>().ok()
        }
        _ => None,
    }
}

fn attr_span(attrs: &HashMap<String, serde_json::Value>, name: &str) -> usize {
    attr_number(attrs, name)
        .map(|v| if v.is_finite() && v >= 1.0 { v.round() as usize } else { 1 })
        .unwrap_or(1)
}

// ---------------------------------------------------------------------------
// Style helpers
// ---------------------------------------------------------------------------

fn len_px(lp: Option<LengthPercentage>, base: f32) -> Option<f32> {
    match lp {
        Some(LengthPercentage::Points(p)) => Some(p),
        Some(LengthPercentage::Percent(p)) => Some(p * base),
        Some(LengthPercentage::Calc(c)) => Some(c.evaluate(base)),
        Some(LengthPercentage::Relative(_)) => Some(0.0),
        None => None,
    }
}

fn len_auto_px(lp: Option<LengthPercentageAuto>, base: f32) -> Option<f32> {
    match lp {
        Some(LengthPercentageAuto::Points(p)) => Some(p),
        Some(LengthPercentageAuto::Percent(p)) => Some(p * base),
        Some(LengthPercentageAuto::Auto) | None => None,
        Some(LengthPercentageAuto::Calc(c)) => Some(c.evaluate(base)),
        Some(LengthPercentageAuto::Relative(_)) => None,
    }
}

/// Resolved padding (`[top, right, bottom, left]`) with CSS shorthand
/// precedence: `padding` first, then the `paddingTop/Right/Bottom/Left`
/// longhands, then `default_px` (the UA sheet value for the tag).
pub fn resolve_padding(style: Option<&Style>, default_px: f32, base_w: f32) -> [f32; 4] {
    let side = |longhand: Option<LengthPercentage>,
                shorthand: Option<LengthPercentage>,
                fallback: f32| {
        longhand
            .or(shorthand)
            .map(|lp| match lp {
                LengthPercentage::Points(p) => p,
                LengthPercentage::Percent(p) => p * base_w,
                LengthPercentage::Calc(c) => c.evaluate(base_w),
                LengthPercentage::Relative(_) => 0.0,
            })
            .unwrap_or(fallback)
    };
    let p = style.and_then(|s| s.padding.clone());
    [
        side(style.and_then(|s| s.padding_top.clone()), p.clone().map(|e| e.top), default_px),
        side(style.and_then(|s| s.padding_right.clone()), p.clone().map(|e| e.right), default_px),
        side(style.and_then(|s| s.padding_bottom.clone()), p.clone().map(|e| e.bottom), default_px),
        side(style.and_then(|s| s.padding_left.clone()), p.clone().map(|e| e.left), default_px),
    ]
}

/// Horizontal + vertical border thickness (used for spacing math).
fn border_axis(b: &BorderSides) -> (f32, f32) {
    (
        b.left.width.max(0.0) + b.right.width.max(0.0),
        b.top.width.max(0.0) + b.bottom.width.max(0.0),
    )
}

/// Inheritable text properties, resolved down the table/section/row/cell chain.
pub fn inherit_style(base: &Style, child: Option<&Style>) -> Style {
    let mut out = child.cloned().unwrap_or_default();
    macro_rules! inh {
        ($($field:ident),* $(,)?) => {
            $(
                if out.$field.is_none() {
                    out.$field = base.$field.clone();
                }
            )*
        };
    }
    inh!(
        font_family,
        font_size,
        font_weight,
        font_style,
        color,
        line_height,
        letter_spacing,
        word_spacing,
        text_align,
        vertical_align,
        white_space,
        text_transform,
        direction,
        font_variant_numeric,
        font_feature_settings,
        text_decoration,
        text_decoration_style,
        text_decoration_color,
        text_decoration_thickness,
        text_shadow,
        baseline_shift,
        visibility,
        word_break,
        overflow_wrap,
        empty_cells,
        image_rendering,
    );
    out
}

fn font_size_of(style: &Style) -> f32 {
    match style.font_size {
        Some(LengthPercentage::Points(p)) if p > 0.0 => p,
        Some(LengthPercentage::Percent(_)) => UA_FONT_SIZE,
        _ => UA_FONT_SIZE,
    }
}

fn font_weight_of(style: &Style) -> u16 {
    style.font_weight.map(|w| w.to_u16()).unwrap_or(400)
}

fn color_of(style: &Style) -> Color4f {
    style
        .color
        .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
        .unwrap_or(Color4f::new(1.0, 1.0, 1.0, 1.0))
}

fn skia_align(align: TextAlign) -> skia_safe::textlayout::TextAlign {
    match align {
        TextAlign::Center => skia_safe::textlayout::TextAlign::Center,
        TextAlign::Right => skia_safe::textlayout::TextAlign::Right,
        TextAlign::Justify => skia_safe::textlayout::TextAlign::Justify,
        TextAlign::Left => skia_safe::textlayout::TextAlign::Left,
        // `start`/`end` are resolved against `direction` in the computed
        // pass; LTR fallback here if a style bypassed it.
        TextAlign::Start => skia_safe::textlayout::TextAlign::Left,
        TextAlign::End => skia_safe::textlayout::TextAlign::Right,
    }
}

/// Legacy presentational attributes (`align`, `valign`) win over nothing but
/// are overridden by real CSS (`text-align`, `vertical-align`) — the browser
/// maps them into the same declaration.
fn cell_align(own: Option<&Style>, inherited: &Style, attrs: &HashMap<String, serde_json::Value>, header: bool) -> TextAlign {
    if let Some(a) = own.and_then(|s| s.text_align) {
        return a;
    }
    match attr_value(attrs, "align").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("center") | Some("middle") => return TextAlign::Center,
        Some("right") | Some("end") => return TextAlign::Right,
        Some("left") | Some("start") => return TextAlign::Left,
        _ => {}
    }
    if header {
        // UA sheet: `th { text-align: center }`.
        return TextAlign::Center;
    }
    inherited.text_align.unwrap_or(TextAlign::Left)
}

fn cell_valign(own: Option<&Style>, inherited: &Style, attrs: &HashMap<String, serde_json::Value>) -> VerticalAlign {
    if let Some(v) = own.and_then(|s| s.vertical_align) {
        return v;
    }
    match attr_value(attrs, "valign").and_then(|v| v.as_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("top") => return VerticalAlign::Top,
        Some("middle") | Some("center") => return VerticalAlign::Middle,
        Some("bottom") => return VerticalAlign::Bottom,
        Some("baseline") => return VerticalAlign::Baseline,
        _ => {}
    }
    // UA sheet: `td, th { vertical-align: inherit }`, `table { vertical-align: middle }`.
    inherited.vertical_align.unwrap_or(VerticalAlign::Middle)
}

// ---------------------------------------------------------------------------
// Text measurement
// ---------------------------------------------------------------------------

pub fn text_params<'a>(text: &'a str, style: &'a Style) -> TextRenderParams<'a> {
    TextRenderParams {
        text,
        font_family: style.font_family.as_deref().unwrap_or("Google Sans"),
        font_size: font_size_of(style),
        font_weight: font_weight_of(style),
        font_style: style.font_style,
        color: color_of(style),
        text_align: skia_align(style.text_align.unwrap_or(TextAlign::Left)),
        line_height: style.line_height_val(),
        letter_spacing: style.letter_spacing_px(),
        word_spacing: style.word_spacing_px(),
        direction: style.direction,
        text_decoration: style.text_decoration,
        text_decoration_style: style.text_decoration_style,
        text_decoration_color: style.text_decoration_color.map(|c| Color4f::new(c.r, c.g, c.b, c.a)),
        text_decoration_thickness: style.text_decoration_thickness_px(),
        text_shadow: style.text_shadow.as_deref(),
        font_variant_numeric: style.font_variant_numeric,
        font_stretch: style
            .font_stretch
            .as_ref()
            .and_then(|f| f.percent_value()),
        font_kerning: style.font_kerning,
        font_variant_caps: style.font_variant_caps,
        font_variant_ligatures: style.font_variant_ligatures,
        font_variation_settings: style.font_variation_settings.as_deref(),
        text_indent_px: style
            .text_indent
            .as_ref()
            .map(|ti| ti.length.to_points(0.0)),
        text_indent_hanging: style
            .text_indent
            .as_ref()
            .is_some_and(|ti| ti.hanging),
        text_indent_each_line: style
            .text_indent
            .as_ref()
            .is_some_and(|ti| ti.each_line),
        text_align_last: style.text_align_last,
        tab_size: style.tab_size.as_ref().map(|t| match t {
            j2v_types::style::TabSize::Number(n) => (false, *n),
            j2v_types::style::TabSize::Length(lp) => (true, lp.to_points(font_size_of(style))),
        }),
        text_decoration_line: style.text_decoration_line,
        text_underline_offset: style.text_underline_offset_px(font_size_of(style)),
        text_underline_position: style.text_underline_position,
        text_decoration_skip_ink: style.text_decoration_skip_ink,
        webkit_text_fill_color: style
            .webkit_text_fill_color
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a)),
        font_feature_settings: style.font_feature_settings.as_deref(),
        text_transform: style.text_transform,
        white_space: style.white_space,
        text_wrap: style.text_wrap,
        text_overflow: style.text_overflow,
        line_clamp: style.line_clamp.or(style.max_lines),
        baseline_shift: style.baseline_shift_px(),
        word_break: style.word_break,
        overflow_wrap: style.overflow_wrap,
        ..Default::default()
    }
}

/// Min/max content widths plus the laid-out height for one text run.
#[derive(Debug, Clone, Copy, Default)]
pub struct TextMetrics {
    pub min_w: f32,
    pub max_w: f32,
    pub height: f32,
    /// Ascent of the first line, i.e. the distance from the top of the laid-out
    /// text to its first baseline.
    pub ascent: f32,
}

/// (text hash, font size, weight, family, align, line height, avail width, font set)
type MeasureKey = (u64, u32, u16, String, u8, u64, u32, u64);

thread_local! {
    static TEXT_CACHE: std::cell::RefCell<HashMap<MeasureKey, TextMetrics>> =
        std::cell::RefCell::new(HashMap::new());
}

/// Measure a text run the way a table needs it: min-content = widest word,
/// max-content = widest unbreakable line, height = the wrapped layout at
/// `avail_w` (or at max-content when `None`).
///
/// Results are memoized per thread: the table layout runs on every frame (and
/// twice more while measuring), and shaping the same run over and over is the
/// dominant cost. The key includes the text itself, so animated content can
/// never read a stale measurement.
pub fn measure_text(text: &str, style: &Style, fonts: &FontRegistry, avail_w: Option<f32>) -> TextMetrics {
    let key = (
        hash_text(text),
        font_size_of(style).to_bits(),
        font_weight_of(style),
        style.font_family.clone().unwrap_or_default(),
        style.text_align.map(|a| a as u8).unwrap_or(0),
        style.line_height_val().map(|l| l.to_bits() as u64).unwrap_or(0),
        avail_w.unwrap_or(0.0).round().to_bits(),
        fonts.generation(),
    );
    if let Some(hit) = TEXT_CACHE.with(|c| c.borrow().get(&key).copied()) {
        return hit;
    }
    let metrics = measure_text_uncached(text, style, fonts, avail_w);
    TEXT_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() > 8192 {
            map.clear();
        }
        map.insert(key, metrics);
    });
    metrics
}

fn hash_text(text: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in text.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h ^ (text.len() as u64)
}

fn measure_text_uncached(text: &str, style: &Style, fonts: &FontRegistry, avail_w: Option<f32>) -> TextMetrics {
    if text.trim().is_empty() {
        let empty = create_paragraph(&text_params("", style), fonts, 100_000.0);
        return TextMetrics {
            min_w: 0.0,
            max_w: 0.0,
            height: empty.height(),
            ascent: first_line_ascent(&empty),
        };
    }
    let full = create_paragraph(&text_params(text, style), fonts, 100_000.0);
    // +1px: laying a run out at exactly its intrinsic width can spill the last
    // glyph onto a second line through float rounding (a column then wraps a
    // single character, which is what the table's own sizing would produce).
    let max_w = full.max_intrinsic_width() + 1.0;

    // Min-content: widest whitespace-separated token, measured per `<br>` line
    // so a token keeps the inline styling it carries.
    let mut min_w: f32 = 0.0;
    for line in split_on_br(text) {
        for token in split_words_preserving_tags(line) {
            let w = create_paragraph(&text_params(&token, style), fonts, 100_000.0)
                .max_intrinsic_width();
            if w > min_w {
                min_w = w;
            }
        }
    }
    if min_w <= 0.0 {
        min_w = max_w;
    }

    let layout_w = match avail_w {
        Some(w) if w > 1.0 => w,
        _ => (max_w + 8.0).max(8.0),
    };
    let laid_out = create_paragraph(&text_params(text, style), fonts, layout_w);
    TextMetrics {
        min_w,
        max_w,
        height: laid_out.height(),
        ascent: first_line_ascent(&laid_out),
    }
}

/// Distance from the top of a laid-out paragraph to its first baseline.
fn first_line_ascent(para: &skia_safe::textlayout::Paragraph) -> f32 {
    para.get_line_metrics()
        .first()
        .map(|lm| lm.ascent as f32)
        .unwrap_or(0.0)
}

/// Splits into words for min-content measurement **without** cutting inside a
/// tag: `<span style="color:#4ade80;">done</span>` is one word, not
/// `<span` + `style="color:#4ade80;">done</span>` (splitting there measures the
/// raw markup as text and inflates the column's minimum width).
fn split_words_preserving_tags(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => {
                in_tag = true;
                cur.push(c);
            }
            '>' => {
                in_tag = false;
                cur.push(c);
            }
            c if c.is_whitespace() && !in_tag => {
                if !cur.is_empty() {
                    words.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// Splits text on `<br>` / `<br/>` (case-insensitive) — each fragment is a
/// separate line for min/max-content measurement.
fn split_on_br(text: &str) -> Vec<&str> {
    let lower = text.to_ascii_lowercase();
    let mut out: Vec<&str> = Vec::new();
    let mut cursor = 0usize;
    let mut probe = 0usize;
    while let Some(lt) = lower[probe..].find('<') {
        let idx = probe + lt;
        if lower[idx + 1..].starts_with("br") {
            if let Some(gt) = text[idx..].find('>') {
                out.push(&text[cursor..idx]);
                cursor = idx + gt + 1;
                probe = cursor;
                continue;
            }
        }
        probe = idx + 1;
    }
    out.push(&text[cursor..]);
    out.into_iter().filter(|l| !l.trim().is_empty()).collect()
}

// ---------------------------------------------------------------------------
// Block children (block content inside a cell)
// ---------------------------------------------------------------------------

/// Intrinsic sizes the engine already assumes for media-ish tags
/// (`layout_bridge::build_taffy_node`).
pub fn intrinsic_size_for_tag(tag: &str) -> Option<(f32, f32)> {
    match tag.to_ascii_lowercase().as_str() {
        "chart" => Some((500.0, 320.0)),
        "rich-code" => Some((600.0, 350.0)),
        "lottie" | "skottie" => Some((300.0, 300.0)),
        "kpi" => Some((300.0, 180.0)),
        "qrcode" => Some((300.0, 300.0)),
        "video" => Some((640.0, 360.0)),
        "img" | "image" => Some((400.0, 300.0)),
        "math" | "typst" => Some((300.0, 80.0)),
        "3d" => Some((400.0, 400.0)),
        "terminal" => Some((700.0, 380.0)),
        "particles" => Some((600.0, 400.0)),
        "diagram" | "flow" => Some((800.0, 480.0)),
        _ => None,
    }
}

fn is_text_bearing(tag: &str, node: &j2v_types::Node) -> bool {
    let t = tag.to_ascii_lowercase();
    matches!(t.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "text" | "span" | "div")
        || (node.content.is_some() && intrinsic_size_for_tag(&t).is_none() && !is_table_tag(&t))
}

const MAX_BLOCK_DEPTH: usize = 6;

/// One laid-out block inside a cell (or inside another block).
#[derive(Debug, Clone, Copy)]
pub struct BlockBox {
    /// Index into the parent's `children`.
    pub index: usize,
    pub width: f32,
    pub height: f32,
    /// `y` offset from the top of the parent's content box.
    pub offset: f32,
}

/// Height a block needs for its own text (0 for media/empty blocks).
fn block_own_text_height(
    node: &ResolvedNode,
    content_w: f32,
    effective: &Style,
    fonts: &FontRegistry,
) -> f32 {
    let text = node
        .node
        .content
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            node.node
                .baked_frames
                .as_ref()
                .and_then(|b| b.frames.iter().find_map(|f| f.content.as_deref()))
        });
    match text {
        Some(text) if is_text_bearing(&node.tag, &node.node) => {
            measure_text(&sanitize_content(text), effective, fonts, Some(content_w)).height
        }
        _ => 0.0,
    }
}

/// Lays out a block's children as a vertical stack inside `avail_w`, mirroring
/// how the paint pass walks them, so measurement and rendering agree.
pub fn layout_block_children(
    node: &ResolvedNode,
    avail_w: f32,
    inherited: &Style,
    fonts: &FontRegistry,
    depth: usize,
) -> Vec<BlockBox> {
    if depth > MAX_BLOCK_DEPTH {
        return Vec::new();
    }
    let mut out: Vec<BlockBox> = Vec::with_capacity(node.children.len());
    let mut y = 0.0f32;
    for (index, child) in node.children.iter().enumerate() {
        let own = child.node.style.as_ref();
        let effective = inherit_style(inherited, own);
        let width = len_auto_px(own.and_then(|s| s.width.clone()), avail_w).unwrap_or(avail_w).max(0.0);
        let pad = resolve_padding(own, 0.0, avail_w);
        let cell_borders = borders::resolve_borders(own);
        let content_w = (width
            - pad[1]
            - pad[3]
            - cell_borders.left.width
            - cell_borders.right.width)
        .max(1.0);

        let inner_h = if let Some(h) = own.and_then(|s| s.height.clone()).and_then(|h| len_auto_px(Some(h), avail_w)) {
            h
        } else if child.tag.eq_ignore_ascii_case("table") {
            // Nested table: run the same grid algorithm inside the cell.
            nested_table_height(child, content_w, fonts)
        } else if let Some((nw, nh)) = crate::auto_size::table_natural_size(child, fonts) {
            // Content-driven leaf (rich-code, counter, ...): keep aspect when
            // the cell forces a narrower width.
            if content_w < nw && nw > 0.0 { nh * (content_w / nw) } else { nh }
        } else if let Some((iw, ih)) = intrinsic_size_for_tag(&child.tag) {
            // Media keeps its aspect ratio when the cell forces a narrower width.
            if content_w < iw { ih * (content_w / iw) } else { ih }
        } else {
            let text_h = block_own_text_height(child, content_w, &effective, fonts);
            let kids = layout_block_children(child, content_w, &effective, fonts, depth + 1);
            text_h + kids.iter().map(|k| k.offset + k.height).fold(0.0f32, f32::max)
        };
        let height = inner_h + pad[0] + pad[2] + cell_borders.top.width + cell_borders.bottom.width;
        out.push(BlockBox { index, width, height, offset: y });
        y += height;
    }
    out
}

/// Height a nested `<table>` needs inside a cell of the given width.
fn nested_table_height(table: &ResolvedNode, avail_w: f32, fonts: &FontRegistry) -> f32 {
    let style = table.node.style.as_ref();
    let b = borders::resolve_borders(style);
    let pad = resolve_padding(style, 0.0, avail_w);
    let grid = layout_table(table, style, avail_w.max(1.0), 0.0, fonts, None);
    grid.content_height + pad[0] + pad[2] + b.top.width + b.bottom.width
}

/// Total height a cell's block content needs.
fn measure_block_children(node: &ResolvedNode, avail_w: f32, inherited: &Style, fonts: &FontRegistry) -> f32 {
    layout_block_children(node, avail_w, inherited, fonts, 0)
        .iter()
        .map(|b| b.offset + b.height)
        .fold(0.0f32, f32::max)
}

// ---------------------------------------------------------------------------
// Layout model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableSection {
    Head,
    Body,
    Foot,
}

#[derive(Debug, Clone)]
pub struct TableCell<'a> {
    /// Structural path (`"2/0/1"`) — stable across clones, unlike pointers.
    pub key: String,
    pub node: &'a ResolvedNode,
    pub header: bool,
    pub section: TableSection,
    pub row: usize,
    pub col: usize,
    pub col_span: usize,
    pub row_span: usize,
    /// Cell style merged with the inherited table/section/row properties.
    pub effective: Style,
    pub own_style: Option<&'a Style>,
    pub attrs: &'a HashMap<String, serde_json::Value>,
    /// Sanitized inline HTML (safe tags only).
    pub text: Option<String>,
    pub padding: [f32; 4],
    pub borders: BorderSides,
    pub align: TextAlign,
    pub valign: VerticalAlign,
    pub min_w: f32,
    pub max_w: f32,
    pub content_h: f32,
    /// Ascent of the first text line (used by `vertical-align: baseline`).
    pub ascent: f32,
    /// Row baseline to align this cell's text to (`vertical-align: baseline`).
    pub baseline_y: f32,
    /// Border box in table-local coordinates.
    pub rect: Rect,
}

impl TableCell<'_> {
    /// Content box (border box minus borders and padding).
    pub fn content_rect(&self) -> Rect {
        Rect::from_xywh(
            self.rect.left + self.borders.left.width + self.padding[3],
            self.rect.top + self.borders.top.width + self.padding[0],
            (self.rect.width() - self.borders.left.width - self.borders.right.width
                - self.padding[1]
                - self.padding[3])
            .max(0.0),
            (self.rect.height() - self.borders.top.width - self.borders.bottom.width
                - self.padding[0]
                - self.padding[2])
            .max(0.0),
        )
    }
}

#[derive(Debug, Clone)]
pub struct TableRow<'a> {
    pub key: String,
    pub node: &'a ResolvedNode,
    pub section: TableSection,
    pub style: Option<&'a Style>,
    pub height: f32,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct TableSectionBox<'a> {
    pub node: &'a ResolvedNode,
    pub section: TableSection,
    pub style: Option<&'a Style>,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct TableCaption<'a> {
    pub node: &'a ResolvedNode,
    pub text: String,
    pub style: Style,
    pub height: f32,
    /// `true` for `caption-side: bottom`.
    pub below: bool,
    pub rect: Rect,
}

#[derive(Debug, Clone)]
pub struct TableGrid<'a> {
    pub columns: Vec<f32>,
    pub col_x: Vec<f32>,
    pub col_min: Vec<f32>,
    pub col_max: Vec<f32>,
    pub row_y: Vec<f32>,
    pub row_h: Vec<f32>,
    pub cells: Vec<TableCell<'a>>,
    pub rows: Vec<TableRow<'a>>,
    pub sections: Vec<TableSectionBox<'a>>,
    pub caption: Option<TableCaption<'a>>,
    pub grid_x: f32,
    pub grid_y: f32,
    pub grid_w: f32,
    pub grid_h: f32,
    pub spacing: f32,
    pub collapsed: bool,
    /// Grid + caption height — what an auto-height table should measure to.
    pub content_height: f32,
}

/// Legacy `<table border="1">`: borders on the table and every cell.
fn legacy_border_width(node: &ResolvedNode) -> Option<f32> {
    let raw = attr_value(&node.node.attrs, "border")?;
    let v = match raw {
        serde_json::Value::Number(n) => n.as_f64()? as f32,
        serde_json::Value::String(s) if s.trim().is_empty() => 1.0,
        serde_json::Value::String(s) => s.trim().parse::<f32>().unwrap_or(1.0),
        _ => return None,
    };
    Some(v.clamp(0.0, 10.0))
}

fn border_spacing_of(style: Option<&Style>, base_w: f32, collapsed: bool) -> f32 {
    if collapsed {
        return 0.0;
    }
    len_px(style.and_then(|s| s.border_spacing.clone()), base_w).unwrap_or(UA_BORDER_SPACING)
}

/// Lays out a whole `<table>` subtree inside a `width × height` border box.
/// Pass `height = 0.0` for auto height.
///
/// `active` filters rows: a `tr` whose predicate says `false` does not exist
/// at this timestamp, so it takes no grid slot, no row height and no column
/// width — exactly like a row that has not been mounted into the DOM yet.
pub fn layout_table<'a>(
    table: &'a ResolvedNode,
    table_style: Option<&'a Style>,
    width: f32,
    height: f32,
    fonts: &FontRegistry,
    active: Option<RowFilter<'_>>,
) -> TableGrid<'a> {
    // Intrinsic (max-content) sizing pass: Taffy calls the table measure
    // callback with an unconstrained width (`AvailableSpace::MaxContent`,
    // surfaced here as `INFINITY`). Percentages have no containing block to
    // resolve against in that pass, so per CSS they behave as `auto`: only
    // absolute lengths are definite. All measuring below stays on a large
    // but finite probe width so `%`-derived math cannot explode.
    let intrinsic = !width.is_finite();
    let width = if intrinsic { 100_000.0 } else { width };
    // Base for `%` resolution: indefinite in the intrinsic pass (forces
    // percentages to zero/`auto` at the seams below), the real width
    // otherwise.
    let pct_base = if intrinsic { 0.0 } else { width };
    let legacy_border = legacy_border_width(table);
    let table_base = inherit_style(&Style::default(), table_style);
    let collapsed = matches!(
        table_style.and_then(|s| s.border_collapse),
        Some(BorderCollapse::Collapse)
    );
    let fixed_layout = matches!(
        table_style.and_then(|s| s.table_layout),
        Some(TableLayout::Fixed)
    );

    // Table box insets: its own borders + padding surround the grid.
    let table_borders = borders::resolve_borders(table_style);
    if let Some(bw) = legacy_border {
        // `<table border>` draws on the table box too; the painter owns the
        // table box, so only the spacing math needs to know here.
        let _ = bw;
    }
    let table_pad = resolve_padding(table_style, 0.0, pct_base);
    let box_x = table_borders.left.width + table_pad[3];
    let box_y = table_borders.top.width + table_pad[0];
    let inner_w = (width - box_x - table_borders.right.width - table_pad[1]).max(0.0);
    let spacing = border_spacing_of(table_style, if intrinsic { 0.0 } else { inner_w }, collapsed);

    // --- Caption ------------------------------------------------------------
    let caption_node = table
        .children
        .iter()
        .find(|c| c.tag.eq_ignore_ascii_case("caption"));
    let caption_side = table_style
        .and_then(|s| s.caption_side)
        .or_else(|| {
            caption_node
                .and_then(|c| c.node.style.as_ref())
                .and_then(|s| s.caption_side)
        })
        .unwrap_or(CaptionSide::Top);
    let caption: Option<TableCaption<'a>> = caption_node.map(|node| {
        let style = inherit_style(&table_base, node.node.style.as_ref());
        let text = sanitize_content(node.node.content.as_deref().unwrap_or(""));
        let metrics = measure_text(&text, &style, fonts, Some(inner_w));
        let pad = resolve_padding(node.node.style.as_ref(), 0.0, inner_w);
        let cap_borders = borders::resolve_borders(node.node.style.as_ref());
        let height = metrics.height + pad[0] + pad[2] + cap_borders.top.width + cap_borders.bottom.width;
        TableCaption {
            node,
            text,
            style,
            height,
            below: caption_side == CaptionSide::Bottom,
            rect: Rect::from_xywh(0.0, 0.0, 0.0, 0.0),
        }
    });

    // --- Rows & cells -------------------------------------------------------
    let mut sections: Vec<TableSectionBox<'a>> = Vec::new();
    let mut row_refs: Vec<(&'a ResolvedNode, TableSection, Option<&'a Style>, String)> = Vec::new();

    for (ci, child) in table.children.iter().enumerate() {
        let tag = child.tag.to_ascii_lowercase();
        match tag.as_str() {
            "thead" | "tbody" | "tfoot" => {
                if let Some(pred) = active {
                    let visible = child.children.iter().any(pred);
                    if !visible {
                        continue;
                    }
                }
                let section = match tag.as_str() {
                    "thead" => TableSection::Head,
                    "tfoot" => TableSection::Foot,
                    _ => TableSection::Body,
                };
                sections.push(TableSectionBox {
                    node: child,
                    section,
                    style: child.node.style.as_ref(),
                    rect: Rect::from_xywh(0.0, 0.0, 0.0, 0.0),
                });
                for (ri, sub) in child.children.iter().enumerate() {
                    if !sub.tag.eq_ignore_ascii_case("tr") {
                        continue;
                    }
                    if active.map(|p| !p(sub)).unwrap_or(false) {
                        continue;
                    }
                    row_refs.push((sub, section, sub.node.style.as_ref(), format!("{ci}/{ri}")));
                }
            }
            "tr" => {
                if active.map(|p| !p(child)).unwrap_or(false) {
                    continue;
                }
                row_refs.push((child, TableSection::Body, child.node.style.as_ref(), format!("{ci}")));
            }
            _ => {}
        }
    }

    // Browsers render `thead` first and `tfoot` last no matter where the
    // source puts them (CSS 2.1 §17.2 `table-header-group`/`table-footer-group`),
    // so order the rows by section while keeping document order inside each.
    row_refs.sort_by_key(|(_, section, _, _)| match section {
        TableSection::Head => 0,
        TableSection::Body => 1,
        TableSection::Foot => 2,
    });

    // --- Grid placement (CSS 2.1 §17.2.1) ---------------------------------
    struct Draft<'a> {
        node: &'a ResolvedNode,
        key: String,
        header: bool,
        section: TableSection,
        row: usize,
        col: usize,
        col_span: usize,
        row_span: usize,
    }
    let mut drafts: Vec<Draft<'a>> = Vec::new();
    let mut occupancy: Vec<HashSet<usize>> = vec![HashSet::new(); row_refs.len()];
    let mut col_count = 0usize;

    for (ri, (row_node, section, _, row_key)) in row_refs.iter().enumerate() {
        for (ci, cell_node) in row_node.children.iter().enumerate() {
            let tag = cell_node.tag.to_ascii_lowercase();
            if tag != "td" && tag != "th" {
                continue;
            }
            let header = tag == "th";
            let col_span = attr_span(&cell_node.node.attrs, "colspan");
            let row_span = attr_span(&cell_node.node.attrs, "rowspan");
            let mut col = 0usize;
            while occupancy[ri].contains(&col) {
                col += 1;
            }
            for c in col..col + col_span {
                for r in ri..(ri + row_span).min(occupancy.len()) {
                    occupancy[r].insert(c);
                }
            }
            col_count = col_count.max(col + col_span);
            drafts.push(Draft {
                node: cell_node,
                key: format!("{row_key}/{ci}"),
                header,
                section: *section,
                row: ri,
                col,
                col_span,
                row_span,
            });
        }
    }

    // --- Per-cell metrics ---------------------------------------------------
    let mut cells: Vec<TableCell<'a>> = Vec::with_capacity(drafts.len());
    for draft in drafts {
        let node = draft.node;
        let own = node.node.style.as_ref();
        let row_style = row_refs[draft.row].2;
        let section_style = sections
            .iter()
            .find(|s| s.section == draft.section)
            .and_then(|s| s.style);
        let mut inherited = inherit_style(&table_base, section_style);
        inherited = inherit_style(&inherited, row_style);
        // HTML UA sheet: `th { font-weight: bold }` when the author is silent.
        let mut effective = inherit_style(&inherited, own);
        if draft.header && own.and_then(|s| s.font_weight).is_none() {
            effective.font_weight = Some(j2v_types::style::FontWeight::Numeric(700));
        }

        let padding = resolve_padding(own, UA_CELL_PADDING, inner_w);
        let mut cell_borders = borders::resolve_borders(own);
        if let Some(bw) = legacy_border {
            for side in [&mut cell_borders.top, &mut cell_borders.right, &mut cell_borders.bottom, &mut cell_borders.left] {
                if side.width <= 0.0 {
                    side.width = bw;
                    side.color = table_borders.left.color;
                }
            }
        }
        let bx = border_axis(&cell_borders).0;

        let text = node
            .node
            .content
            .as_deref()
            .map(sanitize_content)
            .filter(|t| !t.is_empty());

        let block_h = measure_block_children(node, inner_w - bx - padding[1] - padding[3], &effective, fonts);
        let (min_w, max_w, text_h, text_ascent) = match text.as_deref() {
            Some(t) if !t.trim().is_empty() => {
                let m = measure_text(t, &effective, fonts, None);
                (m.min_w, m.max_w, m.height, m.ascent)
            }
            _ => (0.0, 0.0, 0.0, 0.0),
        };
        let child_min = measure_block_min_width(node, &effective, fonts);
        let content_h = text_h + block_h;

        cells.push(TableCell {
            key: draft.key,
            node,
            header: draft.header,
            section: draft.section,
            row: draft.row,
            col: draft.col,
            col_span: draft.col_span,
            row_span: draft.row_span,
            effective,
            own_style: own,
            attrs: &node.node.attrs,
            text,
            padding,
            borders: cell_borders,
            align: cell_align(own, &inherited, &node.node.attrs, draft.header),
            valign: cell_valign(own, &inherited, &node.node.attrs),
            min_w: (min_w.max(child_min) + bx + padding[1] + padding[3]).max(0.0),
            max_w: (max_w.max(child_min) + bx + padding[1] + padding[3]).max(0.0),
            content_h,
            ascent: text_ascent,
            baseline_y: 0.0,
            rect: Rect::from_xywh(0.0, 0.0, 0.0, 0.0),
        });
    }

    // Explicit cell widths (`width` style or the legacy `width` attribute).
    // In the intrinsic pass percentages behave as `auto` (no containing
    // block); only absolute lengths apply.
    let cell_pct_base = if intrinsic { 0.0 } else { inner_w };
    for cell in cells.iter_mut() {
        let from_style = len_auto_px(cell.own_style.and_then(|s| s.width.clone()), cell_pct_base);
        // Legacy `width` attribute: pixels, or a percentage when written as one.
        let from_attr = attr_value(cell.attrs, "width").and_then(|v| legacy_width(v, cell_pct_base));
        if let Some(w) = from_style.or(from_attr) {
            if w > 0.0 {
                cell.max_w = cell.max_w.max(w);
                if cell.col_span == 1 {
                    cell.min_w = cell.min_w.max(w.min(cell.max_w));
                }
            }
        }
    }

    // --- Column widths ------------------------------------------------------
    let mut col_min = vec![0.0f32; col_count];
    let mut col_max = vec![0.0f32; col_count];
    let spacings_x = spacing * (col_count as f32 + 1.0);
    for cell in cells.iter() {
        if cell.col_span == 1 {
            let c = cell.col;
            col_min[c] = col_min[c].max(cell.min_w);
            col_max[c] = col_max[c].max(cell.max_w);
        } else {
            // Spanning cells spread their requirements over the spanned columns.
            let n = cell.col_span as f32;
            for c in cell.col..(cell.col + cell.col_span).min(col_count) {
                col_min[c] = col_min[c].max(cell.min_w / n);
                col_max[c] = col_max[c].max(cell.max_w / n);
            }
        }
    }

    // `<colgroup>` / `<col>` widths (style `width` or the legacy attr).
    // Intrinsic pass: percentages resolve against the zero base (ignored),
    // absolute lengths stand.
    let col_widths = collect_col_widths(table, cell_pct_base);
    for (c, w) in col_widths.iter().enumerate() {
        if c < col_count {
            col_min[c] = col_min[c].max(*w);
            col_max[c] = col_max[c].max(*w);
        }
    }

    // A definite table width (style `width` or the legacy `width` attribute)
    // becomes the column target; otherwise the grid is max-content wide.
    // In the intrinsic pass there is no definite width: percentage and
    // `auto` widths both fall back to content sizing.
    let definite_table_width = if intrinsic {
        None
    } else if table_style.and_then(|s| s.width.clone()).is_some() {
        Some(width)
    } else {
        attr_value(&table.node.attrs, "width")
            .and_then(|v| legacy_width(v, inner_w))
            .map(|w| w.max(width))
    };
    let content_target = definite_table_width.map(|w| (w - box_x - table_borders.right.width - table_pad[1] - spacings_x).max(0.0));

    let mut columns = if fixed_layout {
        if intrinsic {
            // Max-content of a fixed-layout table: specified absolute
            // widths stand, every other column sizes to its content.
            // (Percentage/first-row widths need a definite table width,
            // which does not exist in this pass.)
            (0..col_count)
                .map(|i| {
                    let spec = col_widths.get(i).copied().unwrap_or(0.0);
                    spec.max(col_max.get(i).copied().unwrap_or(0.0))
                        .max(col_min.get(i).copied().unwrap_or(0.0))
                })
                .collect()
        } else {
            fixed_columns(
                &col_widths,
                content_target.unwrap_or(inner_w - spacings_x).max(0.0),
                &cells,
                col_count,
            )
        }
    } else {
        auto_columns(col_min.clone(), col_max.clone(), content_target, col_count)
    };
    if columns.is_empty() {
        columns.push(0.0);
    }
    let grid_w = columns.iter().sum::<f32>() + spacings_x;

    // Second pass: now that the columns are known, re-measure each cell's
    // content at its real width. Content that only fits by wrapping (a long
    // value in a narrow column, or any wrapping under `table-layout: fixed`)
    // is what sets the row height, so this has to happen after width
    // resolution — the "no more than two passes" of CSS 2.1 §17.5.2.2.
    for cell in cells.iter_mut() {
        let border_box_w = columns[cell.col.min(columns.len() - 1)..]
            .iter()
            .take(cell.col_span)
            .sum::<f32>()
            + spacing * (cell.col_span.saturating_sub(1) as f32);
        let content_w = (border_box_w
            - cell.borders.left.width
            - cell.borders.right.width
            - cell.padding[1]
            - cell.padding[3])
        .max(1.0);
        let text_h = match cell.text.as_deref() {
            Some(t) if !t.trim().is_empty() => {
                measure_text(t, &cell.effective, fonts, Some(content_w)).height
            }
            _ => 0.0,
        };
        cell.content_h = text_h + measure_block_children(cell.node, content_w, &cell.effective, fonts);
    }

    // Column x offsets (table-local, from the grid origin).
    let mut col_x = Vec::with_capacity(columns.len());
    {
        let mut x = spacing * 0.5;
        for w in &columns {
            col_x.push(x);
            x += w + spacing;
        }
    }

    // --- Row heights --------------------------------------------------------
    let mut row_h = vec![0.0f32; row_refs.len()];
    for cell in cells.iter() {
        if cell.row_span == 1 {
            let need = cell.content_h + cell.padding[0] + cell.padding[2]
                + cell.borders.top.width
                + cell.borders.bottom.width;
            row_h[cell.row] = row_h[cell.row].max(need);
        }
    }
    // Row heights from `height` (style or legacy attr) win as a floor.
    for (ri, (_, _, style, _)) in row_refs.iter().enumerate() {
        let node_style_height = len_auto_px(style.and_then(|s| s.height.clone()), inner_w).unwrap_or(0.0);
        let row_node = row_refs[ri].0;
        let attr_height = attr_number(&row_node.node.attrs, "height").unwrap_or(0.0);
        row_h[ri] = row_h[ri].max(node_style_height).max(attr_height);
    }
    // Row-spanning cells grow the rows they cover.
    for cell in cells.iter() {
        if cell.row_span > 1 {
            let need = cell.content_h + cell.padding[0] + cell.padding[2]
                + cell.borders.top.width
                + cell.borders.bottom.width;
            let covered: Vec<f32> = (cell.row..(cell.row + cell.row_span).min(row_h.len()))
                .map(|r| row_h[r])
                .collect();
            let have: f32 = covered.iter().sum();
            if need > have && !covered.is_empty() {
                let mut deficit = need - have;
                for r in (cell.row..(cell.row + cell.row_span).min(row_h.len())).rev() {
                    let add = deficit;
                    row_h[r] += add;
                    deficit -= add;
                    if deficit <= 0.0 {
                        break;
                    }
                }
            }
        }
    }
    // A definite table height is distributed over rows by natural height.
    let inner_h = height - table_borders.top.width - table_borders.bottom.width - table_pad[0] - table_pad[2];
    let mut content_h = row_h.iter().sum::<f32>() + spacing * (row_h.len() as f32 + 1.0);
    if let Some(cap) = &caption {
        content_h += cap.height;
    }
    if inner_h > content_h && height > 0.0 {
        let natural: f32 = row_h.iter().sum();
        let extra = inner_h - content_h;
        if natural > 0.0 {
            for h in row_h.iter_mut() {
                *h += extra * (*h / natural);
            }
        } else if !row_h.is_empty() {
            let share = extra / row_h.len() as f32;
            for h in row_h.iter_mut() {
                *h += share;
            }
        }
    }

    // --- Row / cell rects ---------------------------------------------------
    let caption_h = caption.as_ref().map(|c| c.height).unwrap_or(0.0);
    let caption_above = caption.as_ref().map(|c| !c.below).unwrap_or(false);
    let grid_y = box_y + if caption_above { caption_h } else { 0.0 };
    let mut row_y = Vec::with_capacity(row_h.len());
    {
        let mut y = grid_y + spacing * 0.5;
        for h in &row_h {
            row_y.push(y);
            y += h + spacing;
        }
    }
    let grid_h = row_h.iter().sum::<f32>() + spacing * (row_h.len() as f32 + 1.0);

    for cell in cells.iter_mut() {
        let x = box_x + col_x[cell.col];
        let w: f32 = columns[cell.col..(cell.col + cell.col_span).min(columns.len())]
            .iter()
            .sum::<f32>()
            + spacing * (cell.col_span as f32 - 1.0);
        let y = row_y[cell.row];
        let h: f32 = row_h[cell.row..(cell.row + cell.row_span).min(row_h.len())]
            .iter()
            .sum::<f32>()
            + spacing * (cell.row_span as f32 - 1.0);
        cell.rect = Rect::from_xywh(x, y, w, h);
    }

    // Row baselines (CSS 2.1 §17.5.3): cells aligned on their baseline share
    // the row's, which is the deepest first-line ascent among them. Cells that
    // are not baseline-aligned do not move it.
    let mut row_baseline = vec![0.0f32; row_h.len()];
    for cell in cells.iter() {
        if cell.valign != VerticalAlign::Baseline || cell.text.is_none() {
            continue;
        }
        let inner_top = cell.rect.top + cell.borders.top.width + cell.padding[0];
        let b = inner_top + cell.ascent;
        if b > row_baseline[cell.row] {
            row_baseline[cell.row] = b;
        }
    }
    for cell in cells.iter_mut() {
        if cell.valign == VerticalAlign::Baseline && cell.text.is_some() {
            cell.baseline_y = row_baseline[cell.row];
        }
    }

    let mut out_rows: Vec<TableRow<'a>> = Vec::with_capacity(row_refs.len());
    for (ri, (node, section, style, key)) in row_refs.iter().enumerate() {
        out_rows.push(TableRow {
            key: key.clone(),
            node,
            section: *section,
            style: *style,
            height: row_h[ri],
            rect: Rect::from_xywh(
                box_x,
                row_y[ri],
                grid_w,
                row_h[ri] + spacing * 2.0,
            ),
        });
    }
    for section in sections.iter_mut() {
        let idxs: Vec<usize> = out_rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.section == section.section)
            .map(|(i, _)| i)
            .collect();
        if idxs.is_empty() {
            continue;
        }
        let top = row_y[idxs[0]];
        let bottom = row_y[idxs[idxs.len() - 1]] + row_h[idxs[idxs.len() - 1]];
        section.rect = Rect::from_xywh(box_x, top, grid_w, bottom - top);
    }

    let mut out_caption = caption;
    if let Some(cap) = &mut out_caption {
        let cap_y = if cap.below { grid_y + grid_h } else { box_y };
        cap.rect = Rect::from_xywh(box_x, cap_y, grid_w, cap.height);
    }

    TableGrid {
        columns,
        col_x,
        col_min,
        col_max,
        row_y,
        row_h,
        cells,
        rows: out_rows,
        sections,
        caption: out_caption,
        grid_x: box_x,
        grid_y,
        grid_w,
        grid_h,
        spacing,
        collapsed,
        content_height: content_h,
    }
}

fn measure_block_min_width(node: &ResolvedNode, inherited: &Style, fonts: &FontRegistry) -> f32 {
    let mut widest: f32 = 0.0;
    for child in &node.children {
        let own = child.node.style.as_ref();
        let effective = inherit_style(inherited, own);
        let w = if child.tag.eq_ignore_ascii_case("table") {
            // A nested grid asks the parent column for its natural width.
            let style = own.unwrap_or(&effective);
            measure_table(child, Some(style), f32::INFINITY, fonts).0
        } else {
            match child.node.content.as_deref() {
                Some(text) if is_text_bearing(&child.tag, &child.node) => {
                    measure_text(&sanitize_content(text), &effective, fonts, None).max_w
                }
                _ => crate::auto_size::table_natural_size(child, fonts)
                    .map(|(w, _)| w)
                    .or_else(|| intrinsic_size_for_tag(&child.tag).map(|(w, _)| w))
                    .unwrap_or(0.0),
            }
        };
        widest = widest.max(w);
    }
    widest
}

fn collect_col_widths(table: &ResolvedNode, table_w: f32) -> Vec<f32> {
    let mut out: Vec<f32> = Vec::new();
    for child in &table.children {
        let tag = child.tag.to_ascii_lowercase();
        let entries: Vec<&ResolvedNode> = match tag.as_str() {
            "col" => vec![child],
            "colgroup" => child.children.iter().collect(),
            _ => continue,
        };
        let group_span = attr_span(&child.node.attrs, "span");
        let group_w = width_of(child, table_w);
        let is_empty_group = entries.is_empty();
        let mut emitted = 0usize;
        for entry in entries {
            let span = if entry.node.attrs.is_empty() { group_span } else { attr_span(&entry.node.attrs, "span") };
            let w = width_of(entry, table_w).or(group_w);
            for _ in 0..span.max(1) {
                out.push(w.unwrap_or(0.0));
                emitted += 1;
            }
        }
        if is_empty_group {
            for _ in 0..group_span {
                out.push(group_w.unwrap_or(0.0));
                emitted += 1;
            }
        }
        let _ = emitted;
    }
    out
}

/// HTML legacy `width` attribute: `"240"` is 240px, `"50%"` a percentage.
fn legacy_width(v: &serde_json::Value, base: f32) -> Option<f32> {
    match v {
        serde_json::Value::Number(n) => n.as_f64().map(|f| f as f32).filter(|w| *w > 0.0),
        serde_json::Value::String(s) => {
            let t = s.trim();
            if let Some(p) = t.strip_suffix('%') {
                p.trim().parse::<f32>().ok().map(|v| v / 100.0 * base)
            } else {
                t.trim_end_matches("px").trim().parse::<f32>().ok().filter(|w| *w > 0.0)
            }
        }
        _ => None,
    }
}

fn width_of(node: &ResolvedNode, base: f32) -> Option<f32> {
    let from_style = len_auto_px(node.node.style.as_ref().and_then(|s| s.width.clone()), base);
    let from_attr = attr_value(&node.node.attrs, "width").and_then(|v| legacy_width(v, base));
    from_style.or(from_attr).filter(|w| *w > 0.0)
}

/// CSS 2.1 §17.5.2.2 auto layout: start from the max-content widths and
/// either fit the definite table width (distributing the surplus to columns
/// that can grow, proportionally to `max − min`, else evenly) or shrink to it
/// without going below min-content.
fn auto_columns(
    col_min: Vec<f32>,
    col_max: Vec<f32>,
    target: Option<f32>,
    col_count: usize,
) -> Vec<f32> {
    if col_count == 0 {
        return Vec::new();
    }
    let desired: f32 = col_max.iter().sum();
    let mut columns = col_max.clone();
    let target = match target {
        Some(t) => t,
        None => return columns,
    };
    if target > desired && desired > 0.0 {
        let growth: Vec<f32> = col_max
            .iter()
            .zip(col_min.iter())
            .map(|(mx, mn)| (mx - mn).max(0.0))
            .collect();
        let growth_total: f32 = growth.iter().sum();
        for (i, col) in columns.iter_mut().enumerate() {
            *col += if growth_total > 0.0 {
                (target - desired) * growth[i] / growth_total
            } else {
                (target - desired) / col_count as f32
            };
        }
    } else if target < desired {
        let total: f32 = columns.iter().sum();
        if total > 0.0 {
            let scale = target / total;
            for (i, col) in columns.iter_mut().enumerate() {
                *col = (*col * scale).max(col_min[i]);
            }
            let after: f32 = columns.iter().sum();
            if after > target && target > 0.0 {
                let excess = after - target;
                let shrinkable: f32 = columns
                    .iter()
                    .zip(col_min.iter())
                    .map(|(c, m)| (*c - m).max(0.0))
                    .sum();
                if shrinkable > 0.0 {
                    for (i, col) in columns.iter_mut().enumerate() {
                        *col -= excess * ((*col - col_min[i]).max(0.0)) / shrinkable;
                    }
                }
            }
        }
    }
    columns
}

/// CSS 2.1 §17.5.2.1 fixed layout: only `<col>`/`<colgroup>` widths and the
/// first row's cell widths matter; the rest splits the leftover space evenly.
fn fixed_columns(
    col_widths: &[f32],
    content_avail: f32,
    cells: &[TableCell<'_>],
    col_count: usize,
) -> Vec<f32> {
    let mut columns = vec![0.0f32; col_count];
    let mut fixed = vec![false; col_count];
    for (i, w) in col_widths.iter().enumerate() {
        if i < col_count && *w > 0.0 {
            columns[i] = *w;
            fixed[i] = true;
        }
    }
    // First-row cell widths (percentages resolve against the table width).
    let first_row_cells: Vec<&TableCell<'_>> = cells.iter().filter(|c| c.row == 0).collect();
    for cell in first_row_cells {
        let w = cell.own_style.and_then(|s| s.width.clone()).and_then(|lp| match lp {
            LengthPercentageAuto::Points(p) => Some(p),
            LengthPercentageAuto::Percent(p) => Some(p * content_avail),
            LengthPercentageAuto::Auto => None,
            LengthPercentageAuto::Calc(c) => Some(c.evaluate(content_avail)),
            LengthPercentageAuto::Relative(_) => None,
        });
        if let Some(w) = w.filter(|w| *w > 0.0) {
            for c in cell.col..(cell.col + cell.col_span).min(col_count) {
                columns[c] = w / cell.col_span as f32;
                fixed[c] = true;
            }
        }
    }
    let leftover = content_avail - columns.iter().sum::<f32>();
    let free: Vec<usize> = (0..col_count).filter(|i| !fixed[*i]).collect();
    if leftover > 0.0 && !free.is_empty() {
        let share = leftover / free.len() as f32;
        for i in free {
            columns[i] = share;
        }
    }
    columns
}

/// Intrinsic size of a table for the layout engine.
///
/// A `<table>` is a block-level box, so an `auto` width fills the offered
/// space (subject to flex/grid shrinking); a `%`/`px` width resolves against
/// the parent. The height is always the table algorithm's content height.
///
/// When the offered width is indefinite (Taffy `MaxContent`, `INFINITY`),
/// percentages behave as `auto` per CSS and the grid falls back to
/// content-based columns — a `width: "100%"` table inside a flex item then
/// reports its content width as max-content instead of exploding to the
/// unconstrained probe width.
pub fn measure_table(
    table: &ResolvedNode,
    table_style: Option<&Style>,
    avail_w: f32,
    fonts: &FontRegistry,
) -> (f32, f32) {
    if !avail_w.is_finite() {
        // Intrinsic max-content pass. Only an absolute (`px`) table width is
        // definite without a containing block.
        let explicit_px = match table_style.and_then(|s| s.width.clone()) {
            Some(LengthPercentageAuto::Points(p)) => Some(p),
            _ => None,
        };
        if let Some(w) = explicit_px.filter(|w| w.is_finite() && *w > 0.0) {
            let layout = layout_table(table, table_style, w, 0.0, fonts, None);
            return (w, layout.content_height);
        }
        let grid = layout_table(table, table_style, f32::INFINITY, 0.0, fonts, None);
        let w = natural_table_width(table_style, &grid);
        return (w, grid.content_height);
    }
    let explicit = len_auto_px(table_style.and_then(|s| s.width.clone()), avail_w);
    if let Some(w) = explicit.filter(|w| w.is_finite() && *w > 0.0) {
        let layout = layout_table(table, table_style, w, 0.0, fonts, None);
        return (w, layout.content_height);
    }
    // Natural (max-content) width, clamped to what the parent offers.
    let unconstrained = layout_table(table, table_style, 100_000.0, 0.0, fonts, None);
    let natural = natural_table_width(table_style, &unconstrained);
    let w = if avail_w.is_finite() && avail_w > 0.0 {
        natural.min(avail_w)
    } else {
        natural
    };
    let settled = layout_table(table, table_style, w, 0.0, fonts, None);
    (w, settled.content_height)
}

fn natural_table_width(table_style: Option<&Style>, layout: &TableGrid<'_>) -> f32 {
    let pad = resolve_padding(table_style, 0.0, 0.0);
    let b = borders::resolve_borders(table_style);
    let inset_x = pad[1] + pad[3] + b.left.width + b.right.width;
    let mut w = layout.grid_w + inset_x;
    if let Some(cap) = &layout.caption {
        w = w.max(cap.rect.width() + inset_x);
    }
    w
}

// ---------------------------------------------------------------------------
// Painting
// ---------------------------------------------------------------------------

fn box_style_for(
    style: Option<&Style>,
    width: f32,
    height: f32,
    image_cache: Option<&ImageCache>,
) -> BoxStyle {
    let (bg_layers, bg_color) = crate::shapes::collect_background_layers(style, image_cache);
    let bg_gradient = bg_layers.iter().find_map(|l| l.gradient.clone());
    let bg_image = bg_layers.iter().find_map(|l| l.image.clone());
    BoxStyle {
        bg_color,
        bg_gradient,
        bg_layers,
        bg_image,
        bg_size: style.and_then(|s| s.background_size.clone()),
        bg_position: style.and_then(|s| s.background_position.clone()),
        bg_repeat: style.map(|s| {
            crate::background::resolve_background_repeat(
                s.background_repeat.as_deref(),
                s.background.as_deref(),
            )
        }),
        bg_blend_mode: style
            .and_then(|s| s.background_blend_mode.as_deref())
            .and_then(crate::background::first_blend_mode),
        bg_clip: style
            .and_then(|s| s.background_clip.as_deref())
            .map(crate::background::first_background_clip),
        border_radius: style
            .and_then(|s| s.border_radius.clone())
            .map(|r| borders::resolve_radius(r, width, height))
            .unwrap_or(0.0),
        border_radii: borders::resolve_corner_radii_for_size(style, width, height),
        border_width: style.and_then(|s| s.border_width_px()).unwrap_or(0.0),
        border_color: style.and_then(|s| s.border_color).map(|c| Color4f::new(c.r, c.g, c.b, c.a)),
        borders: borders::resolve_borders(style),
        outline: borders::resolve_outline(style),
        shadows: style
            .and_then(|s| s.box_shadow.as_deref())
            .map(crate::shapes::parse_box_shadows)
            .unwrap_or_default(),
        image_rendering: style.and_then(|s| s.image_rendering),
        ..Default::default()
    }
}

/// The table's own box decoration. `paint_node` skips its generic pass for
/// `<table>` (see the "table" arm) so the box can hug the visible grid.
fn table_box_style(
    style: Option<&Style>,
    width: f32,
    height: f32,
    image_cache: Option<&ImageCache>,
) -> Option<BoxStyle> {
    let s = style?;
    let table_box = box_style_for(Some(s), width, height, image_cache);
    let has_bg = table_box.bg_color.is_some()
        || table_box.bg_gradient.is_some()
        || !table_box.bg_layers.is_empty()
        || table_box.bg_image.is_some();
    if has_bg || table_box.borders.has_border() || !table_box.shadows.is_empty() || table_box.outline.is_some() {
        Some(table_box)
    } else {
        None
    }
}

fn clip_rounded(canvas: &Canvas, rect: Rect, radii: [f32; 4]) {
    let [tl, tr, br, bl] = radii;
    if tl == 0.0 && tr == 0.0 && br == 0.0 && bl == 0.0 {
        canvas.clip_rect(rect, skia_safe::ClipOp::Intersect, true);
        return;
    }
    canvas.clip_rrect(
        skia_safe::RRect::new_rect_radii(
            rect,
            &[
                Point::new(tl, tl),
                Point::new(tr, tr),
                Point::new(br, br),
                Point::new(bl, bl),
            ],
        ),
        skia_safe::ClipOp::Intersect,
        true,
    );
}

/// Renders a `<table>` subtree. The table's own box (background, border,
/// radius, shadow, overflow clip, opacity/transform) is already handled by
/// the painter — this paints sections, rows, cells and the caption inside it.
#[allow(clippy::too_many_arguments)]
pub fn render_table_node(
    canvas: &Canvas,
    rect: Rect,
    table: &ResolvedNode,
    style: Option<&Style>,
    active_state: &ActiveNodeState<'_>,
    active_nodes: Option<&HashMap<String, &ActiveNodeState<'_>>>,
    fonts: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &j2v_audio::AudioCache,
    math_cache: &MathCache,
    keyframes: Option<&BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    scene_start: f64,
) {
    let w = rect.width();
    let h = rect.height();
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    // Table-level baked frame scripts (`={{ ... }}` / `onFrame`): O(1)
    // lookup by node progress. `style` already carries baked style patches
    // (applied by `paint_node`); content/attrs are materialized here since
    // this renderer reads the node directly. Cell internals (`tr`/`td`/...)
    // cannot carry frame scripts (rejected at bake time with guidance).
    let mut baked_attrs: Option<HashMap<String, serde_json::Value>> = None;
    let mut baked_content: Option<String> = None;
    if let Some(baked) = table.node.baked_frames.as_ref() {
        if let Some(ov) =
            baked.for_progress(active_state.progress as f64)
        {
            if ov.content.is_some() || !ov.attr_patches.is_empty() {
                let mut a = table.node.attrs.clone();
                let mut c = table.node.content.clone();
                let mut style_tmp = style.cloned().unwrap_or_default();
                j2v_types::apply_frame_override(&mut style_tmp, &mut a, &mut c, ov);
                baked_attrs = Some(a);
                baked_content = c;
            }
        }
    }
    let table_attrs: &HashMap<String, serde_json::Value> =
        baked_attrs.as_ref().unwrap_or(&table.node.attrs);
    let table_content: Option<&String> = baked_content.as_ref().or(table.node.content.as_ref());
    // Patched node for layout: legacy `attrs.width`/`height` participate in
    // the grid algorithm, so feed it the baked attrs when present.
    let patched_table: Option<ResolvedNode> = baked_attrs.as_ref().map(|a| {
        let mut patched = table.clone();
        patched.node.attrs = a.clone();
        if let Some(c) = &baked_content {
            patched.node.content = Some(c.clone());
        }
        patched
    });
    let layout_source: &ResolvedNode = patched_table.as_ref().unwrap_or(table);
    // Rows that are not active at this timestamp do not exist yet, so they
    // take no grid slot (and the table shrinks to its visible rows, like a
    // DOM whose rows are appended one by one).
    let active_row: Option<BoxedRowFilter<'_>> = active_nodes.map(|map| {
        Box::new(move |n: &ResolvedNode| map.contains_key(&crate::layout_bridge::get_node_key(n)))
            as BoxedRowFilter<'_>
    });
    // An explicit table `height` (style or legacy attr) is what makes the grid
    // stretch; otherwise the box height taffy measured is just the "all rows
    // active" maximum and the grid must hug the rows that exist right now.
    let definite_h = if style.and_then(|s| s.height.clone()).is_some()
        || attr_value(table_attrs, "height").is_some()
    {
        h
    } else {
        0.0
    };
    let layout = layout_table(
        layout_source,
        style,
        w,
        definite_h,
        fonts,
        active_row.as_deref(),
    );
    if layout.cells.is_empty() {
        // JS parity: `content` on a childless `<table>` becomes its innerHTML.
        if let Some(content) = table_content {
            let text = sanitize_content(content);
            if !text.trim().is_empty() {
                let effective = inherit_style(&Style::default(), style);
                let pad = resolve_padding(style, 0.0, w);
                let b = borders::resolve_borders(style);
                let box_w = (w - pad[1] - pad[3] - b.left.width - b.right.width).max(1.0);
                let params = text_params(&text, &effective);
                render_cached_paragraph_or_create(
                    canvas,
                    Point::new(pad[3] + b.left.width, pad[0] + b.top.width),
                    &format!("table_content_{}", crate::layout_bridge::get_node_key(table)),
                    &params,
                    fonts,
                    box_w,
                    paragraph_cache,
                );
            }
        }
        return;
    }

    // 0. The table's own box is drawn here (not by `paint_node`) because the
    //    grid height depends on which rows exist at this timestamp: a table
    //    whose rows arrive one by one must not paint an empty bordered box
    //    around rows that have not started yet.
    // Caption on top sits above the grid; on bottom it already extends past
    // it — take whichever reaches further down.
    let grid_bottom = layout.grid_y + layout.grid_h;
    let box_h = layout
        .caption
        .as_ref()
        .map(|c| c.rect.bottom().max(grid_bottom))
        .unwrap_or(grid_bottom)
        .max(0.0);
    if let Some(table_box) = table_box_style(style, w, box_h, Some(image_cache)) {
        let content_rect = Rect::from_xywh(0.0, 0.0, w, box_h);
        render_box_decoration(canvas, content_rect, &table_box);
        if style.and_then(|s| s.overflow).is_some() {
            clip_rounded(canvas, content_rect, table_box.border_radii);
        }
    }

    // 1. Resolve which rows exist at this timestamp. A `tr` that has not started
    //    yet (or already ended) is simply not in the DOM, so neither its
    //    background/borders nor its cells are painted — and the sections it
    //    belongs to shrink to the rows that are.
    struct ActiveRow<'a> {
        index: usize,
        row: &'a TableRow<'a>,
        state: &'a ActiveNodeState<'a>,
        alpha: f32,
        m: Mat4,
    }
    let mut active_rows: Vec<ActiveRow<'_>> = Vec::with_capacity(layout.rows.len());
    for (index, row) in layout.rows.iter().enumerate() {
        let state = match active_nodes {
            Some(map) => match map.get(&crate::layout_bridge::get_node_key(row.node)) {
                Some(st) => *st,
                None => continue,
            },
            None => active_state,
        };
        let (alpha, m) = crate::painter::eval_node_anim_with_keyframes(
            &row.node.node,
            row.style,
            state,
            row.rect.width(),
            row.rect.height(),
            keyframes,
            fps,
        );
        if alpha <= 0.001 {
            continue;
        }
        active_rows.push(ActiveRow { index, row, state, alpha, m });
    }
    if active_rows.is_empty() {
        return;
    }

    // 2. Section backgrounds (thead/tbody/tfoot), then row backgrounds and
    //    borders, then the cells themselves (HTML paint order).
    for section in &layout.sections {
        let style = match section.style {
            Some(s) => s,
            None => continue,
        };
        let rows: Vec<&TableRow<'_>> = active_rows
            .iter()
            .map(|r| r.row)
            .filter(|r| r.section == section.section)
            .collect();
        if rows.is_empty() {
            continue;
        }
        let top = rows.first().unwrap().rect.top;
        let bottom = rows.last().unwrap().rect.bottom;
        let rect = Rect::from_xywh(section.rect.left, top, section.rect.width(), bottom - top);
        if style.background_color.is_none()
            && style.background.is_none()
            && style.background_image.is_none()
            && !borders::resolve_borders(Some(style)).has_border()
        {
            continue;
        }
        render_box_decoration(
            canvas,
            rect,
            &box_style_for(Some(style), rect.width(), rect.height(), Some(image_cache)),
        );
    }

    for row in active_rows.iter().map(|r| r.row) {
        let row_style = match row.style {
            Some(s) => s,
            None => continue,
        };
        let row_borders = borders::resolve_borders(Some(row_style));
        if row_style.background_color.is_none()
            && row_style.background.is_none()
            && row_style.background_image.is_none()
            && !row_borders.has_border()
        {
            continue;
        }
        // Row borders/background span the full grid width, like a browser row box.
        render_box_decoration(
            canvas,
            row.rect,
            &box_style_for(
                Some(row_style),
                row.rect.width(),
                row.rect.height(),
                Some(image_cache),
            ),
        );
    }

    // 3. Cells, row by row: a `tr`'s own opacity/transform wraps the cells it
    //    contains (that is what animating a row does in the DOM), and each
    //    cell then applies its own animation on top.
    for active in &active_rows {
        // Pivot the row transform around the row box, like the browser does.
        let row_m = j2v_animation::apply_transform_origin(
            active.m,
            active.row.rect.center_x(),
            active.row.rect.center_y(),
        );
        for cell in layout.cells.iter().filter(|c| c.row == active.index) {
            let cell_state = match active_nodes {
                Some(map) => match map.get(&crate::layout_bridge::get_node_key(cell.node)) {
                    Some(st) => *st,
                    None => continue,
                },
                None => active.state,
            };
            paint_cell(
                canvas,
                cell,
                cell_state,
                active.alpha,
                row_m,
                layout.collapsed,
                active_nodes,
                fonts,
                image_cache,
                video_cache,
                lottie_cache,
                svg_cache,
                qr_cache,
                paragraph_cache,
                audio_cache,
                math_cache,
                keyframes,
                fps,
                scene_start,
            );
        }
    }

    // 4. Caption (drawn last: it never overlaps the grid).
    if let Some(caption) = &layout.caption {
        let caption_state = match active_nodes {
            Some(map) => map
                .get(&crate::layout_bridge::get_node_key(caption.node))
                .copied()
                .unwrap_or(active_state),
            None => active_state,
        };
        paint_caption(
            canvas,
            caption,
            caption_state,
            fonts,
            image_cache,
            paragraph_cache,
            keyframes,
            fps,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_cell(
    canvas: &Canvas,
    cell: &TableCell<'_>,
    state: &ActiveNodeState<'_>,
    row_alpha: f32,
    row_m: Mat4,
    collapsed: bool,
    active_nodes: Option<&HashMap<String, &ActiveNodeState<'_>>>,
    fonts: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &j2v_audio::AudioCache,
    math_cache: &MathCache,
    keyframes: Option<&BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    scene_start: f64,
) {
    let rect = cell.rect;
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let w = rect.width();
    let h = rect.height();

    let (alpha, transform) = crate::painter::eval_node_anim_with_keyframes(
        &cell.node.node,
        cell.own_style,
        state,
        w,
        h,
        keyframes,
        fps,
    );
    let alpha = (alpha * row_alpha).clamp(0.0, 1.0);
    if alpha <= 0.001 {
        return;
    }

    canvas.save();
    canvas.translate((rect.left, rect.top));

    // Row transform first (table space), then the cell's own (row space).
    let final_m = row_m * j2v_animation::apply_transform_origin(transform, w * 0.5, h * 0.5);
    if final_m != Mat4::IDENTITY {
        canvas.concat_44(&crate::painter::mat4_to_m44(&final_m));
    }

    if alpha < 0.999 {
        let mut layer = skia_safe::Paint::default();
        layer.set_alpha_f(alpha);
        let layer_rect = Rect::from_wh(w, h);
        let mut rec = skia_safe::canvas::SaveLayerRec::default();
        rec = rec.bounds(&layer_rect).paint(&layer);
        canvas.save_layer(&rec);
    }

    let local = Rect::from_wh(w, h);
    let own = cell.own_style;
    let box_style = box_style_for(own, w, h, Some(image_cache));
    // `empty-cells: hide` (separate borders only): empty cells paint no
    // background or border.
    let cell_empty = cell
        .text
        .as_deref()
        .is_none_or(|t| t.trim().is_empty())
        && cell.node.children.is_empty();
    let hide_empty = !collapsed
        && matches!(cell.effective.empty_cells, Some(EmptyCells::Hide))
        && cell_empty;
    if !hide_empty
        && (box_style.bg_color.is_some()
            || box_style.bg_gradient.is_some()
            || !box_style.bg_layers.is_empty()
            || box_style.bg_image.is_some()
            || box_style.borders.has_border())
    {
        render_box_decoration(canvas, local, &box_style);
    }
    // `overflow: visible` must not clip (only hidden/clip do).
    if matches!(
        own.and_then(|s| s.overflow),
        Some(j2v_types::style::Overflow::Hidden) | Some(j2v_types::style::Overflow::Clip)
    ) {
        clip_rounded(canvas, local, box_style.border_radii);
    }

    let content = cell.content_rect();
    let inner_x = cell.borders.left.width + cell.padding[3];
    let inner_y = cell.borders.top.width + cell.padding[0];

    // Text first, then block children underneath (anonymous block order).
    let mut used_h = 0.0f32;
    if let Some(text) = cell.text.as_deref() {
        if !text.trim().is_empty() && content.width() > 0.5 {
            let metrics = measure_text(text, &cell.effective, fonts, Some(content.width()));
            let text_h = metrics.height;
            let offset = match cell.valign {
                VerticalAlign::Top => 0.0,
                VerticalAlign::Bottom => (content.height() - text_h).max(0.0),
                // CSS: `sub`/`super`/`text-top`/`text-bottom` do not apply to
                // cells — the cell is aligned on its baseline instead.
                VerticalAlign::Baseline
                | VerticalAlign::Sub
                | VerticalAlign::Super
                | VerticalAlign::TextTop
                | VerticalAlign::TextBottom
                | VerticalAlign::Mathematical => (cell.baseline_y - (rect.top + inner_y) - cell.ascent)
                    .clamp(0.0, (content.height() - text_h).max(0.0)),
                VerticalAlign::Middle | VerticalAlign::Central => (content.height() - text_h) * 0.5,
            };
            let mut params = text_params(text, &cell.effective);
            params.text_align = skia_align(cell.align);
            render_cached_paragraph_or_create(
                canvas,
                Point::new(inner_x, inner_y + offset),
                &format!("td_{}", cell.key),
                &params,
                fonts,
                content.width().max(1.0),
                paragraph_cache,
            );
            used_h = text_h;
        }
    }

    // Block children stacked below the text (recursively, like nested block
    // boxes in a browser cell).
    if !cell.node.children.is_empty() && content.width() > 0.5 {
        paint_block_children(
            canvas,
            cell.node,
            Rect::from_xywh(inner_x, inner_y + used_h, content.width(), 0.0),
            &cell.effective,
            active_nodes,
            fonts,
            image_cache,
            video_cache,
            lottie_cache,
            svg_cache,
            qr_cache,
            paragraph_cache,
            audio_cache,
            math_cache,
            keyframes,
            fps,
            scene_start,
            0,
        );
    }

    if alpha < 0.999 {
        canvas.restore();
    }
    canvas.restore();
}

/// Paints a block's children as a vertical stack inside `area`, recursing so
/// nested blocks lay out (and animate) like they do outside a table.
#[allow(clippy::too_many_arguments)]
fn paint_block_children(
    canvas: &Canvas,
    parent: &ResolvedNode,
    area: Rect,
    inherited: &Style,
    active_nodes: Option<&HashMap<String, &ActiveNodeState<'_>>>,
    fonts: &FontRegistry,
    image_cache: &ImageCache,
    video_cache: &VideoCache,
    lottie_cache: &LottieCache,
    svg_cache: &SvgCache,
    qr_cache: &QrMatrixCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    audio_cache: &j2v_audio::AudioCache,
    math_cache: &MathCache,
    keyframes: Option<&BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
    scene_start: f64,
    depth: usize,
) {
    if depth > MAX_BLOCK_DEPTH || area.width() <= 0.5 {
        return;
    }
    let boxes = layout_block_children(parent, area.width(), inherited, fonts, depth);
    for b in boxes {
        let child = &parent.children[b.index];
        let child_rect = Rect::from_xywh(
            area.left,
            area.top + b.offset,
            b.width.min(area.width()),
            b.height,
        );
        if child_rect.width() <= 0.5 || child_rect.height() <= 0.0 {
            continue;
        }
        let state = match active_nodes {
            Some(map) => match map.get(&crate::layout_bridge::get_node_key(child)) {
                Some(st) => *st,
                None => {
                    continue;
                }
            },
            None => continue,
        };
        if child.tag.eq_ignore_ascii_case("table") {
            // Nested table: same algorithm, clipped to the box we just sized.
            render_table_node(
                canvas,
                child_rect,
                child,
                child.node.style.as_ref(),
                state,
                active_nodes,
                fonts,
                image_cache,
                video_cache,
                lottie_cache,
                svg_cache,
                qr_cache,
                paragraph_cache,
                audio_cache,
                math_cache,
                keyframes,
                fps,
                scene_start,
            );
            continue;
        }
        crate::painter::paint_node_with_keyframes_and_errors(
            canvas,
            child,
            state,
            KurboRect::new(
                child_rect.left as f64,
                child_rect.top as f64,
                child_rect.right as f64,
                child_rect.bottom as f64,
            ),
            None,
            None,
            fonts,
            image_cache,
            video_cache,
            lottie_cache,
            svg_cache,
            qr_cache,
            paragraph_cache,
            audio_cache,
            math_cache,
            keyframes,
            fps,
            None,
            None,
            scene_start,
        );
        // Nested blocks continue below this block's own text.
        if !child.children.is_empty() && !child.tag.eq_ignore_ascii_case("table") {
            let own = child.node.style.as_ref();
            let effective = inherit_style(inherited, own);
            let pad = resolve_padding(own, 0.0, area.width());
            let child_borders = borders::resolve_borders(own);
            let inner_w = (child_rect.width()
                - pad[1]
                - pad[3]
                - child_borders.left.width
                - child_borders.right.width)
                .max(1.0);
            let text_h = block_own_text_height(child, inner_w, &effective, fonts);
            let inner = Rect::from_xywh(
                child_rect.left + pad[3] + child_borders.left.width,
                child_rect.top + pad[0] + child_borders.top.width + text_h,
                inner_w,
                0.0,
            );
            paint_block_children(
                canvas,
                child,
                inner,
                &effective,
                active_nodes,
                fonts,
                image_cache,
                video_cache,
                lottie_cache,
                svg_cache,
                qr_cache,
                paragraph_cache,
                audio_cache,
                math_cache,
                keyframes,
                fps,
                scene_start,
                depth + 1,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_caption(
    canvas: &Canvas,
    caption: &TableCaption<'_>,
    state: &ActiveNodeState<'_>,
    fonts: &FontRegistry,
    image_cache: &ImageCache,
    paragraph_cache: Option<&crate::text::ParagraphCache>,
    keyframes: Option<&BTreeMap<String, j2v_types::animation::KeyframesRule>>,
    fps: f32,
) {
    if caption.text.trim().is_empty() || caption.rect.width() <= 0.0 {
        return;
    }
    let rect = caption.rect;
    let w = rect.width();
    let h = rect.height();
    let (alpha, transform) = crate::painter::eval_node_anim_with_keyframes(
        &caption.node.node,
        caption.node.node.style.as_ref(),
        state,
        w,
        h,
        keyframes,
        fps,
    );
    if alpha <= 0.001 {
        return;
    }
    canvas.save();
    canvas.translate((rect.left, rect.top));
    if transform != Mat4::IDENTITY {
        canvas.concat_44(&crate::painter::mat4_to_m44(&j2v_animation::apply_transform_origin(
            transform,
            w * 0.5,
            h * 0.5,
        )));
    }
    if alpha < 0.999 {
        let mut layer = skia_safe::Paint::default();
        layer.set_alpha_f(alpha);
        let layer_rect = Rect::from_wh(w, h);
        let mut rec = skia_safe::canvas::SaveLayerRec::default();
        rec = rec.bounds(&layer_rect).paint(&layer);
        canvas.save_layer(&rec);
    }
    let box_style = box_style_for(caption.node.node.style.as_ref(), w, h, Some(image_cache));
    if box_style.bg_color.is_some()
        || box_style.bg_gradient.is_some()
        || !box_style.bg_layers.is_empty()
        || box_style.bg_image.is_some()
        || box_style.borders.has_border()
    {
        render_box_decoration(canvas, Rect::from_wh(w, h), &box_style);
    }
    // Captions are block-level: full width, left aligned unless overridden.
    let mut params = text_params(&caption.text, &caption.style);
    if caption.style.text_align.is_none() {
        params.text_align = skia_safe::textlayout::TextAlign::Center;
    }
    render_cached_paragraph_or_create(
        canvas,
        Point::new(0.0, 0.0),
        &format!("caption_{}", caption.node.id.clone().unwrap_or_else(|| "x".into())),
        &params,
        fonts,
        w.max(1.0),
        paragraph_cache,
    );
    if alpha < 0.999 {
        canvas.restore();
    }
    canvas.restore();
}

/// Bounding rect for a 1-based table row (`row`, `0` = header) or a 1-based
/// `(row, col)` cell inside `table`'s scene-absolute `node_rect`.
///
/// Rows are collected in document order (`thead` → `tbody`/`tfoot` → direct
/// `tr` children); columns divide `node_rect` evenly. Returns `None` when the
/// tag is not `table`, when `row`/`col` is `0` (except `row == 0` header
/// lookup), or when indices are out of bounds.
pub fn table_cell_rect(
    table: &ResolvedNode,
    node_rect: KurboRect,
    row: usize,
    col: Option<usize>,
) -> Option<KurboRect> {
    if !table.tag.eq_ignore_ascii_case("table") {
        return None;
    }
    // Collect rows in document order: (is_header, cell_count).
    let mut rows: Vec<(bool, usize)> = Vec::new();
    for child in &table.children {
        let tag = child.tag.to_ascii_lowercase();
        match tag.as_str() {
            "tr" => {
                let n = child
                    .children
                    .iter()
                    .filter(|c| {
                        c.tag.eq_ignore_ascii_case("td") || c.tag.eq_ignore_ascii_case("th")
                    })
                    .count()
                    .max(1);
                rows.push((false, n));
            }
            "thead" | "tbody" | "tfoot" => {
                let is_head = tag == "thead";
                for sub in &child.children {
                    if !sub.tag.eq_ignore_ascii_case("tr") {
                        continue;
                    }
                    let n = sub
                        .children
                        .iter()
                        .filter(|c| {
                            c.tag.eq_ignore_ascii_case("td")
                                || c.tag.eq_ignore_ascii_case("th")
                        })
                        .count()
                        .max(1);
                    rows.push((is_head, n));
                }
            }
            _ => {}
        }
    }
    if rows.is_empty() {
        return None;
    }
    // Resolve the row index: `0` means the header row (first thead row).
    let row_idx = if row == 0 {
        rows.iter().position(|(h, _)| *h)?
    } else {
        row.checked_sub(1)?
    };
    if row_idx >= rows.len() {
        return None;
    }
    let total_rows = rows.len();
    let max_cols = rows.iter().map(|(_, n)| *n).max().unwrap_or(1).max(1);
    let w = node_rect.width();
    let h = node_rect.height();
    if !w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let row_h = h / total_rows as f64;
    let col_w = w / max_cols as f64;
    let y0 = node_rect.y0 + row_idx as f64 * row_h;
    let y1 = y0 + row_h;
    match col {
        None => Some(KurboRect::new(node_rect.x0, y0, node_rect.x1, y1)),
        Some(c) => {
            if c == 0 {
                return None;
            }
            let cells_in_row = rows[row_idx].1;
            if c > cells_in_row {
                return None;
            }
            let x0 = node_rect.x0 + (c - 1) as f64 * col_w;
            Some(KurboRect::new(x0, y0, x0 + col_w, y1))
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use j2v_types::values::Color as J2vColor;
    use skia_safe::surfaces;

    // -- helpers ------------------------------------------------------------

    fn node(json: serde_json::Value) -> ResolvedNode {
        let parsed: j2v_types::Node =
            serde_json::from_value(json).expect("valid node json");
        resolve(parsed)
    }

    fn resolve(parsed: j2v_types::Node) -> ResolvedNode {
        let children: Vec<ResolvedNode> = parsed.children.clone().into_iter().map(resolve).collect();
        ResolvedNode {
            id: parsed.id.clone(),
            tag: parsed.tag.clone(),
            resolved_start: 0.0,
            resolved_end: 10.0,
            node: parsed,
            children,
            resolved_attr_times: Default::default(),
        }
    }

    fn fonts() -> FontRegistry {
        FontRegistry::new()
    }

    fn style_of(n: &ResolvedNode) -> Option<&Style> {
        n.node.style.as_ref()
    }

    fn read_rgba(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let (w, h) = (surface.width(), surface.height());
        let info = skia_safe::ImageInfo::new(
            (w, h),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        let row_bytes = (w * 4) as usize;
        let mut buf = vec![0u8; (w * h * 4) as usize];
        assert!(surface.read_pixels(&info, &mut buf, row_bytes, (0, 0)));
        buf
    }

    fn px_at(buf: &[u8], w: i32, x: i32, y: i32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [buf[i], buf[i + 1], buf[i + 2], buf[i + 3]]
    }

    /// Ink bounding box of everything drawn.
    fn ink_bbox(buf: &[u8], w: i32, h: i32) -> Option<(i32, i32, i32, i32)> {
        let mut out: Option<(i32, i32, i32, i32)> = None;
        for y in 0..h {
            for x in 0..w {
                if buf[((y * w + x) * 4 + 3) as usize] > 8 {
                    out = Some(match out {
                        None => (x, y, x, y),
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    });
                }
            }
        }
        out
    }

    /// Paints a table through the real `paint_node` dispatch.
    fn render_table(
        table_json: serde_json::Value,
        w: i32,
        h: i32,
        local_time: f64,
        with_children: bool,
    ) -> Vec<u8> {
        let resolved = node(table_json);
        let mut surface = surfaces::raster_n32_premul((w, h)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);

        let f = fonts();
        let images = crate::ImageCache::new();
        let videos = crate::VideoCache::new();
        let lotties = crate::LottieCache::new();
        let svgs = crate::SvgCache::new();
        let qrs = crate::QrMatrixCache::new();

        let root_state = ActiveNodeState {
            node: &resolved,
            local_time,
            progress: 0.5,
            enter_progress: 1.0,
            exit_progress: 0.0,
        };
        let mut map: HashMap<String, &ActiveNodeState<'_>> = HashMap::new();
        map.insert(crate::layout_bridge::get_node_key(&resolved), &root_state);
        // Every descendant shares the table's clock, like a row-staggered
        // table where all rows are already active.
        let states: Vec<ActiveNodeState<'_>> = descendants(&resolved)
            .iter()
            .map(|n| ActiveNodeState {
                node: n,
                local_time,
                progress: 0.5,
                enter_progress: 1.0,
                exit_progress: 0.0,
            })
            .collect();
        if with_children {
            for st in &states {
                map.insert(crate::layout_bridge::get_node_key(st.node), st);
            }
        }
        let layout = crate::layout_bridge::ComputedSceneLayout {
            root_bounds: KurboRect::new(0.0, 0.0, w as f64, h as f64),
            node_bounds: HashMap::new(),
            abs_node_bounds: HashMap::new(),
            inline_runs: HashMap::new(),
            inline_block_bounds: HashMap::new(),
        };
        crate::painter::paint_node(
            canvas,
            &resolved,
            &root_state,
            KurboRect::new(0.0, 0.0, w as f64, h as f64),
            Some(&layout),
            Some(&map),
            &f,
            &images,
            &videos,
            &lotties,
            &svgs,
            &qrs,
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
        read_rgba(&mut surface)
    }

    fn descendants(n: &ResolvedNode) -> Vec<&ResolvedNode> {
        let mut out = Vec::new();
        for c in &n.children {
            out.push(c);
            out.extend(descendants(c));
        }
        out
    }

    fn simple_table(style: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "tag": "table",
            "style": style,
            "children": [{
                "tag": "tr",
                "children": [
                    {"tag": "th", "content": "Alpha", "style": {"padding": "10px", "backgroundColor": "#ff0000"}},
                    {"tag": "th", "content": "Beta",  "style": {"padding": "10px", "backgroundColor": "#00ff00"}}
                ]
            }, {
                "tag": "tr",
                "children": [
                    {"tag": "td", "content": "One", "style": {"padding": "10px"}},
                    {"tag": "td", "content": "A much wider cell value", "style": {"padding": "10px"}}
                ]
            }]
        })
    }

    // -- sanitization -------------------------------------------------------

    #[test]
    fn test_sanitize_content_matches_js_allowlist() {
        // Same assertion as the TS test: <marquee> is stripped, <strong> kept.
        assert_eq!(
            sanitize_content("<strong>Product</strong> <marquee>Name</marquee>"),
            "<strong>Product</strong> Name"
        );
        // Every SAFE_INLINE_TAGS member survives, casing-insensitively.
        for tag in SAFE_INLINE_TAGS {
            let kept = sanitize_content(&format!("<{t}>x</{t}>", t = tag));
            assert!(kept.contains(&format!("<{tag}>")), "{tag} stripped: {kept}");
        }
        // Everything else is dropped, attributes included.
        assert_eq!(sanitize_content("<div class=\"x\">y</div>"), "y");
        assert_eq!(sanitize_content("<a href=\"#\">link</a>"), "link");
        assert_eq!(sanitize_content("plain text"), "plain text");
        // Unsafe content detection (the only thing the JS validate() rejects).
        assert!(has_unsafe_content("<script>evil()</script>"));
        assert!(has_unsafe_content("<style>a{}</style>"));
        assert!(!has_unsafe_content("<span style=\"color:#fff\">safe</span>"));
    }

    // -- grid building ------------------------------------------------------

    #[test]
    fn test_grid_places_colspan_and_rowspan() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "600px", "borderCollapse": "collapse"},
            "children": [{
                "tag": "tr", "children": [
                    {"tag": "td", "content": "a"},
                    {"tag": "td", "content": "span2", "attrs": {"colspan": 2}},
                    {"tag": "td", "content": "d"}
                ]
            }, {
                "tag": "tr", "children": [
                    {"tag": "td", "content": "tall", "attrs": {"rowspan": 2}},
                    {"tag": "td", "content": "x"},
                    {"tag": "td", "content": "y"},
                    {"tag": "td", "content": "z"}
                ]
            }, {
                "tag": "tr", "children": [
                    {"tag": "td", "content": "x2"},
                    {"tag": "td", "content": "y2"},
                    {"tag": "td", "content": "z2"}
                ]
            }]
        }));
        let g = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), None);
        assert_eq!(g.columns.len(), 4, "4 grid columns");

        let cell_at = |row: usize, col: usize| {
            g.cells.iter().find(|c| c.row == row && c.col == col).expect("cell")
        };

        // Row 0: plain, colspan-2, plain.
        assert_eq!(cell_at(0, 0).col_span, 1);
        assert_eq!(cell_at(0, 1).col_span, 2);
        assert_eq!(cell_at(0, 3).col_span, 1);
        // Row 1: the rowspan cell owns column 0, so the rest shift by one.
        let r0c0 = cell_at(0, 0).rect;
        let r1c0 = cell_at(1, 0).rect;
        assert_eq!(r1c0.left, r0c0.left);
        assert!(r1c0.bottom > r0c0.top, "rowspan cell covers row 0 and 1");
        let row2_first = g.cells.iter().find(|c| c.row == 2).expect("row 2 cell");
        assert_eq!(row2_first.col, 1, "row 2 skips the occupied column");

        // No two cells in the same row overlap.
        for r in 0..3 {
            let mut row_cells: Vec<&TableCell<'_>> = g.cells.iter().filter(|c| c.row == r).collect();
            row_cells.sort_by(|a, b| a.rect.left.partial_cmp(&b.rect.left).unwrap());
            for pair in row_cells.windows(2) {
                assert!(
                    pair[0].rect.right <= pair[1].rect.left + 0.01,
                    "row {r}: {:?} overlaps {:?}",
                    pair[0].rect,
                    pair[1].rect
                );
            }
        }
    }

    #[test]
    fn test_case_insensitive_colspan_attrs() {
        // The JS demo writes `colSpan`; the browser lowercases attribute names.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "a", "attrs": {"colSpan": 3}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        assert_eq!(g.cells[0].col_span, 3);
        assert_eq!(g.columns.len(), 3);
    }

    // -- UA defaults & style resolution -------------------------------------

    #[test]
    fn test_ua_defaults_match_browser() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "th", "content": "Head"},
                {"tag": "td", "content": "Body"}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        // th, td { padding: 1px } and border-spacing 2px.
        assert_eq!(g.spacing, UA_BORDER_SPACING);
        assert!(g.cells.iter().all(|c| c.padding == [1.0, 1.0, 1.0, 1.0]));
        // th is bold + centered; td inherits vertical-align middle.
        let th = g.cells.iter().find(|c| c.header).unwrap();
        let td = g.cells.iter().find(|c| !c.header).unwrap();
        assert_eq!(th.align, TextAlign::Center);
        assert_eq!(th.effective.font_weight.map(|w| w.to_u16()), Some(700));
        assert_eq!(td.align, TextAlign::Left);
        assert_eq!(td.valign, VerticalAlign::Middle);
        // Half a spacing sits outside the first column, one gap between them.
        assert!((g.col_x[1] - (g.col_x[0] + g.columns[0]) - UA_BORDER_SPACING).abs() < 0.01);
        assert!((g.col_x[0] - UA_BORDER_SPACING / 2.0).abs() < 0.01);
    }

    #[test]
    fn test_border_collapse_removes_spacing() {
        let table = node(simple_table(serde_json::json!({"width": "400px", "borderCollapse": "collapse"})));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        assert!(g.collapsed);
        assert_eq!(g.spacing, 0.0);
        assert!((g.col_x[0]).abs() < 0.01, "collapse: no outer half-spacing");
        // Columns still fill the table exactly.
        let total: f32 = g.columns.iter().sum();
        assert!((total - 400.0).abs() < 0.5, "columns {total} vs 400");
    }

    #[test]
    fn test_padding_shorthand_resolves_all_css_forms() {
        let s: Style = serde_json::from_str(r#"{"padding": "20px 24px"}"#).unwrap();
        assert_eq!(resolve_padding(Some(&s), 0.0, 0.0), [20.0, 24.0, 20.0, 24.0]);
        let s: Style = serde_json::from_str(r#"{"padding": "10px 20px 5px"}"#).unwrap();
        assert_eq!(resolve_padding(Some(&s), 0.0, 0.0), [10.0, 20.0, 5.0, 20.0]);
        let s: Style = serde_json::from_str(r#"{"padding": "1px 2px 3px 4px"}"#).unwrap();
        assert_eq!(resolve_padding(Some(&s), 0.0, 0.0), [1.0, 2.0, 3.0, 4.0]);
        let s: Style = serde_json::from_str(r#"{"padding": 12}"#).unwrap();
        assert_eq!(resolve_padding(Some(&s), 0.0, 0.0), [12.0; 4]);
        // Longhands win over the shorthand; percentages use the table width.
        let s: Style = serde_json::from_str(r#"{"padding": "5px", "paddingLeft": "10%"}"#).unwrap();
        assert_eq!(resolve_padding(Some(&s), 0.0, 400.0), [5.0, 5.0, 5.0, 40.0]);
        // Cell UA padding when nothing is set.
        assert_eq!(resolve_padding(None, UA_CELL_PADDING, 0.0), [1.0; 4]);
    }

    // -- column width algorithms -------------------------------------------

    #[test]
    fn test_auto_width_prefers_content_and_fills_definite_width() {
        // No explicit table width: columns take their max-content widths.
        let table = node(simple_table(serde_json::json!({})));
        let natural = layout_table(&table, style_of(&table), 100_000.0, 0.0, &fonts(), None);
        assert!(
            natural.columns[1] > natural.columns[0],
            "longer content → wider column: {:?}",
            natural.columns
        );

        // A definite table width distributes the surplus over the columns.
        let table = node(simple_table(serde_json::json!({"width": "800px"})));
        let filled = layout_table(&table, style_of(&table), 800.0, 0.0, &fonts(), None);
        let total: f32 = filled.columns.iter().sum();
        let spacing = filled.spacing * (filled.columns.len() as f32 + 1.0);
        assert!((total + spacing - 800.0).abs() < 0.5, "fills the table: {}", total + spacing);
        // Surplus goes to the column that can grow (the wider-content one).
        assert!(filled.columns[1] > filled.columns[0]);
    }

    #[test]
    fn test_col_widths_and_table_layout_fixed() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "600px", "tableLayout": "fixed", "borderCollapse": "collapse"},
            "children": [{
                "tag": "colgroup", "children": [
                    {"tag": "col", "style": {"width": "300px"}},
                    {"tag": "col", "style": {"width": "50%"}}
                ]
            }, {
                "tag": "tr", "children": [
                    {"tag": "th", "content": "Wide"},
                    {"tag": "th", "content": "Rest"}
                ]
            }]
        }));
        let g = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), None);
        assert!((g.columns[0] - 300.0).abs() < 0.5, "{:?}", g.columns);
        assert!((g.columns[1] - 300.0).abs() < 0.5, "50% of 600: {:?}", g.columns);
        // Fixed layout ignores content width entirely.
        let cols = g.cells.len();
        assert_eq!(cols, 2);
    }

    #[test]
    fn test_cell_width_hint_feeds_columns() {
        let table = node(serde_json::json!({
            "tag": "table",
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "small"},
                {"tag": "td", "content": "small", "style": {"width": "500px"}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 100_000.0, 0.0, &fonts(), None);
        assert!(g.columns[1] >= 500.0, "explicit cell width honored: {:?}", g.columns);

        // HTML legacy `width`: plain numbers are pixels, `"50%"` is a percentage.
        let table = node(serde_json::json!({
            "tag": "table",
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "small", "attrs": {"width": "240"}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 100_000.0, 0.0, &fonts(), None);
        assert!((g.columns[0] - 240.0).abs() < 1.0, "240px: {:?}", g.columns);

        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "small", "attrs": {"width": "50%"}}
            ]}]
        }));
        // Auto layout still fills the table: the percentage is a lower bound.
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        assert!(g.columns[0] >= 200.0, "50% floor: {:?}", g.columns);
        assert!((g.grid_w - 400.0).abs() < 1.0, "fills the table: {}", g.grid_w);
    }

    // -- rows ---------------------------------------------------------------

    #[test]
    fn test_row_height_follows_tallest_cell_and_rowspan() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "500px"},
            "children": [
                {"tag": "tr", "children": [
                    {"tag": "td", "content": "short", "style": {"padding": "8px"}},
                    {"tag": "td", "content": "a much taller cell with more text that wraps", "style": {"padding": "8px"}}
                ]},
                {"tag": "tr", "children": [
                    {"tag": "td", "content": "another tall cell with plenty of words to wrap here", "style": {"padding": "8px"}}
                ]}
            ]
        }));
        let g = layout_table(&table, style_of(&table), 500.0, 0.0, &fonts(), None);
        assert_eq!(g.row_h.len(), 2);
        assert!(g.row_h.iter().all(|h| *h > 0.0), "rows measured: {:?}", g.row_h);
        // Row 0 holds the longer cell, so it is at least as tall.
        assert!(g.row_h[0] >= g.row_h[1], "{:?}", g.row_h);

        // A rowspan cell with tall content grows the rows it covers.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "300px"},
            "children": [
                {"tag": "tr", "children": [
                    {"tag": "td", "content": "tall spanning cell with a good deal of text", "attrs": {"rowspan": 3}, "style": {"padding": "10px"}},
                    {"tag": "td", "content": "a"}
                ]},
                {"tag": "tr", "children": [{"tag": "td", "content": "b"}]},
                {"tag": "tr", "children": [{"tag": "td", "content": "c"}]}
            ]
        }));
        let g = layout_table(&table, style_of(&table), 300.0, 0.0, &fonts(), None);
        let span_cell = g.cells.iter().find(|c| c.row_span == 3).unwrap();
        let spanned: f32 = g.row_h[..3].iter().sum();
        assert!(
            spanned >= span_cell.content_h + span_cell.padding[0] + span_cell.padding[2] - 0.5,
            "span {spanned} must cover content {}",
            span_cell.content_h
        );
    }

    #[test]
    fn test_thead_and_tfoot_order_rows_regardless_of_source_order() {
        // Browsers always draw thead first and tfoot last, even when the
        // source puts <tfoot> before <tbody>.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px"},
            "children": [
                {"tag": "tfoot", "children": [{"tag": "tr", "content": null, "children": [{"tag": "td", "content": "footer"}]}]},
                {"tag": "tbody", "children": [{"tag": "tr", "children": [{"tag": "td", "content": "body"}]}]},
                {"tag": "thead", "children": [{"tag": "tr", "children": [{"tag": "th", "content": "head"}]}]}
            ]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        let text_in_order: Vec<&str> = g
            .cells
            .iter()
            .map(|c| c.text.as_deref().unwrap_or(""))
            .collect();
        assert_eq!(text_in_order, vec!["head", "body", "footer"]);
        // And the geometry follows that order.
        assert!(g.cells[0].rect.top < g.cells[1].rect.top);
        assert!(g.cells[1].rect.top < g.cells[2].rect.top);
    }

    #[test]
    fn test_vertical_align_baseline_shares_the_row_baseline() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "500px", "fontSize": "20px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "tall cell text", "attrs": {"valign": "baseline"},
                 "style": {"padding": "10px", "fontSize": "40px"}},
                {"tag": "td", "content": "small", "attrs": {"valign": "baseline"},
                 "style": {"padding": "10px", "fontSize": "20px"}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 500.0, 0.0, &fonts(), None);
        let big = &g.cells[0];
        let small = &g.cells[1];
        assert!(big.ascent > small.ascent, "bigger font has a deeper ascent");
        // Both align to the row baseline, i.e. their text tops differ by the
        // ascent difference (the small cell sits lower).
        assert!(big.baseline_y > 0.0 && small.baseline_y > 0.0);
        assert!((big.baseline_y - small.baseline_y).abs() < 0.01, "one shared baseline");
        let big_top = big.baseline_y - big.ascent;
        let small_top = small.baseline_y - small.ascent;
        assert!(small_top > big_top, "smaller text starts lower on the shared baseline");

        // `middle` (the UA default) centers each cell instead.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "500px", "fontSize": "20px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "tall cell text", "style": {"padding": "10px", "fontSize": "40px"}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 500.0, 0.0, &fonts(), None);
        assert_eq!(g.cells[0].valign, VerticalAlign::Middle);
    }

    #[test]
    fn test_definite_row_and_table_height_distribute() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px", "height": "300px"},
            "children": [{"tag": "tr", "children": [{"tag": "td", "content": "a"}]},
                         {"tag": "tr", "children": [{"tag": "td", "content": "b"}]}]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 300.0, &fonts(), None);
        let total: f32 = g.row_h.iter().sum::<f32>() + g.spacing * 3.0;
        assert!((total - 300.0).abs() < 1.0, "explicit table height fills: {total}");

        // A row-level height acts as a floor.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px"},
            "children": [
                {"tag": "tr", "style": {"height": "90px"}, "children": [{"tag": "td", "content": "a"}]},
                {"tag": "tr", "children": [{"tag": "td", "content": "b"}]}
            ]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        assert!(g.row_h[0] >= 90.0, "{:?}", g.row_h);
    }

    // -- caption ------------------------------------------------------------

    #[test]
    fn test_caption_side_and_geometry() {
        let with_caption = |side: Option<&str>| {
            let mut cap_style = serde_json::json!({});
            if let Some(s) = side {
                cap_style = serde_json::json!({ "captionSide": s });
            }
            serde_json::json!({
                "tag": "table",
                "style": {"width": "400px"},
                "children": [
                    {"tag": "caption", "content": "Quarterly results", "style": cap_style},
                    {"tag": "tr", "children": [{"tag": "td", "content": "a"}]}
                ]
            })
        };
        let top = node(with_caption(None));
        let g = layout_table(&top, style_of(&top), 400.0, 0.0, &fonts(), None);
        let cap = g.caption.as_ref().expect("caption");
        assert!(!cap.below);
        assert!(cap.rect.bottom <= g.grid_y + 0.01, "caption sits above the grid");
        assert!(cap.rect.height() > 0.0);

        let bottom = node(with_caption(Some("bottom")));
        let g = layout_table(&bottom, style_of(&bottom), 400.0, 0.0, &fonts(), None);
        let cap = g.caption.as_ref().expect("caption");
        assert!(cap.below);
        assert!(cap.rect.top >= g.grid_y + g.grid_h - 0.01, "caption sits below the grid");
    }

    // -- inheritance & alignment -------------------------------------------

    #[test]
    fn test_style_inheritance_and_legacy_align_attrs() {
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {
                "width": "600px", "color": "#123456", "fontSize": "28px",
                "fontFamily": "Inter", "textAlign": "right", "verticalAlign": "top"
            },
            "children": [
                {"tag": "thead", "style": {"backgroundColor": "#222222"}, "children": [
                    {"tag": "tr", "children": [{"tag": "th", "content": "H"}]}
                ]},
                {"tag": "tbody", "children": [
                    {"tag": "tr", "style": {"height": "60px"}, "children": [
                        {"tag": "td", "content": "inherits"},
                        {"tag": "td", "content": "legacy", "attrs": {"align": "center", "valign": "bottom"}}
                    ]}
                ]}
            ]
        }));
        let g = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), None);
        let inherits = g.cells.iter().find(|c| c.text.as_deref() == Some("inherits")).unwrap();
        assert_eq!(inherits.effective.font_size, Some(LengthPercentage::Points(28.0)));
        assert_eq!(inherits.effective.font_family.as_deref(), Some("Inter"));
        assert_eq!(inherits.effective.color, Some(J2vColor::parse("#123456").unwrap()));
        // td inherits text-align from the table (th would be centered by UA).
        assert_eq!(inherits.align, TextAlign::Right);
        assert_eq!(inherits.valign, VerticalAlign::Top);

        let legacy = g.cells.iter().find(|c| c.text.as_deref() == Some("legacy")).unwrap();
        assert_eq!(legacy.align, TextAlign::Center);
        assert_eq!(legacy.valign, VerticalAlign::Bottom);

        // Sections keep their own rows for background painting.
        assert_eq!(g.sections.len(), 2);
        assert!(g.sections[0].rect.height() > 0.0);
        assert!(g.rows[1].height >= 60.0, "tr height applied: {:?}", g.row_h);
    }

    #[test]
    fn test_legacy_table_border_attr() {
        let table = node(serde_json::json!({
            "tag": "table",
            "attrs": {"border": "1"},
            "children": [{"tag": "tr", "children": [{"tag": "td", "content": "a"}]}]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        assert!(g.cells[0].borders.left.width >= 1.0, "cells inherit the border attribute");
    }

    // -- measurement for the layout engine ---------------------------------

    #[test]
    fn test_measure_table_reports_content_height() {
        let table = node(simple_table(serde_json::json!({"width": "600px"})));
        let (w, h) = measure_table(&table, style_of(&table), 100_000.0, &fonts());
        assert!((w - 600.0).abs() < 0.5, "explicit width: {w}");
        assert!(h > 40.0, "two padded rows: {h}");

        // Auto width shrink-wraps to the content.
        let table = node(simple_table(serde_json::json!({})));
        let (w, h) = measure_table(&table, style_of(&table), 100_000.0, &fonts());
        assert!(w > 100.0 && w < 1000.0, "natural width: {w}");
        assert!(h > 40.0, "height: {h}");
        // Never wider than the space it was offered.
        let (_, _) = measure_table(&table, style_of(&table), 200.0, &fonts());
        let (w2, _) = measure_table(&table, style_of(&table), 200.0, &fonts());
        assert!(w2 <= 200.0, "clamped to the parent: {w2}");
    }

    #[test]
    fn test_measure_table_percent_width_intrinsic_is_content_based() {
        // Regression: a `width: "100%"` + `table-layout: fixed` table inside
        // a flex item (Taffy `MaxContent` → `INFINITY` avail) must report its
        // content width as max-content — never the ~100k unconstrained probe
        // width, which used to blow the flex ancestor off-canvas.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "100%", "tableLayout": "fixed"},
            "children": [{"tag": "tr", "children": [
                {"tag": "th", "content": "Name"},
                {"tag": "td", "content": "Value"}
            ]}]
        }));
        let (w, h) = measure_table(&table, style_of(&table), f32::INFINITY, &fonts());
        assert!(w.is_finite() && w > 40.0, "content-based: {w}");
        assert!(w < 5000.0, "must not explode to the probe width: {w}");
        assert!(h > 20.0, "height: {h}");

        // Same for automatic table layout: percentages behave as auto.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "100%"},
            "children": [{"tag": "tr", "children": [
                {"tag": "th", "content": "Name"},
                {"tag": "td", "content": "Value"}
            ]}]
        }));
        let (w, _) = measure_table(&table, style_of(&table), f32::INFINITY, &fonts());
        assert!(w.is_finite() && w > 40.0 && w < 5000.0, "content-based: {w}");

        // An absolute table width stays definite even without a container.
        let table = node(simple_table(serde_json::json!({"width": "600px"})));
        let (w, _) = measure_table(&table, style_of(&table), f32::INFINITY, &fonts());
        assert!((w - 600.0).abs() < 0.5, "explicit px width: {w}");
    }

    // -- rendering ----------------------------------------------------------

    #[test]
    fn test_table_renders_cells_backgrounds_and_text() {
        let px = render_table(
            simple_table(serde_json::json!({"width": "600px"})),
            640,
            240,
            1.0,
            true,
        );
        let bbox = ink_bbox(&px, 640, 240).expect("table paints");
        // Header cells are red/green, painted at the top of the table.
        assert_eq!(px_at(&px, 640, 60, 20)[0], 255, "th background red");
        assert_eq!(px_at(&px, 640, 540, 20)[1], 255, "th background green");
        assert!(bbox.2 - bbox.0 > 300, "spans the table width: {bbox:?}");
        assert!(bbox.3 - bbox.1 > 60, "two rows: {bbox:?}");
    }

    #[test]
    fn test_colspan_cell_paints_across_columns() {
        let table = serde_json::json!({
            "tag": "table",
            "style": {"width": "600px", "borderCollapse": "collapse"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "left", "style": {"backgroundColor": "#ff0000", "padding": "12px"}},
                {"tag": "td", "content": "spans two", "attrs": {"colspan": 2}, "style": {"backgroundColor": "#0000ff", "padding": "12px"}}
            ]}]
        });
        let px = render_table(table, 640, 120, 1.0, true);
        // Inside the colspan cell's own width the blue background wins.
        assert_eq!(px_at(&px, 640, 500, 20)[2], 255, "blue across the span: {:?}", px_at(&px, 640, 500, 20));
        // The first column stays red.
        assert_eq!(px_at(&px, 640, 40, 20)[0], 255, "red in column 0");
    }

    #[test]
    fn test_empty_cells_hide_skips_empty_cell_background() {
        let make = |empty_cells: &str| {
            serde_json::json!({
                "tag": "table",
                "style": {"width": "600px", "borderCollapse": "separate", "emptyCells": empty_cells},
                "children": [{"tag": "tr", "children": [
                    {"tag": "td", "content": "x", "style": {"backgroundColor": "#ff0000", "padding": "12px"}},
                    {"tag": "td", "content": "", "style": {"backgroundColor": "#ff0000", "padding": "12px"}}
                ]}]
            })
        };
        // Shown (default): the empty cell paints its red background.
        // (Layout gives the empty cell the narrow second column.)
        let shown = render_table(make("show"), 640, 120, 1.0, true);
        assert_eq!(px_at(&shown, 640, 625, 20)[0], 255, "shown empty cell paints bg");
        // Hidden: no background/border for the empty cell; the filled
        // sibling still paints.
        let hidden = render_table(make("hide"), 640, 120, 1.0, true);
        assert_eq!(px_at(&hidden, 640, 625, 20)[3], 0, "hidden empty cell paints nothing: {:?}", px_at(&hidden, 640, 625, 20));
        assert_eq!(px_at(&hidden, 640, 40, 20)[0], 255, "filled cell still paints");
    }

    #[test]
    fn test_row_animation_hides_then_reveals() {
        // A row with `animationIn` must be fully transparent at enter_progress 0
        // while a static row next to it paints normally.
        let resolved = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "500px"},
            "children": [
                {"tag": "tr", "children": [
                    {"tag": "td", "content": "always", "style": {"padding": "10px", "backgroundColor": "#ff0000"}}
                ]},
                {"tag": "tr", "animationIn": {"preset": "fadeIn", "duration": "1s"}, "children": [
                    {"tag": "td", "content": "animated", "style": {"padding": "10px", "backgroundColor": "#00ff00"}}
                ]}
            ]
        }));
        let mut surface = surfaces::raster_n32_premul((520, 160)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let f = fonts();
        let root = ActiveNodeState { node: &resolved, local_time: 0.2, progress: 0.2, enter_progress: 1.0, exit_progress: 0.0 };
        let plain_row = &resolved.children[0];
        let animated_row = &resolved.children[1];
        let plain = ActiveNodeState { node: plain_row, local_time: 0.2, progress: 0.2, enter_progress: 1.0, exit_progress: 0.0 };
        let mid = ActiveNodeState { node: animated_row, local_time: 0.2, progress: 0.2, enter_progress: 0.0, exit_progress: 0.0 };
        let mut map: HashMap<String, &ActiveNodeState<'_>> = HashMap::new();
        map.insert(crate::layout_bridge::get_node_key(&resolved), &root);
        map.insert(crate::layout_bridge::get_node_key(plain_row), &plain);
        map.insert(crate::layout_bridge::get_node_key(animated_row), &mid);
        // Cells inherit their row's clock, like `collect_active_nodes` does.
        let plain_cells: Vec<ActiveNodeState<'_>> = plain_row
            .children
            .iter()
            .map(|n| ActiveNodeState { node: n, ..plain })
            .collect();
        let animated_cells: Vec<ActiveNodeState<'_>> = animated_row
            .children
            .iter()
            .map(|n| ActiveNodeState { node: n, ..mid })
            .collect();
        for st in plain_cells.iter().chain(animated_cells.iter()) {
            map.insert(crate::layout_bridge::get_node_key(st.node), st);
        }
        let layout = crate::layout_bridge::ComputedSceneLayout {
            root_bounds: KurboRect::new(0.0, 0.0, 520.0, 160.0),
            node_bounds: HashMap::new(),
            abs_node_bounds: HashMap::new(),
            inline_runs: HashMap::new(),
            inline_block_bounds: HashMap::new(),
        };
        crate::painter::paint_node(
            canvas,
            &resolved,
            &root,
            KurboRect::new(0.0, 0.0, 520.0, 160.0),
            Some(&layout),
            Some(&map),
            &f,
            &crate::ImageCache::new(),
            &crate::VideoCache::new(),
            &crate::LottieCache::new(),
            &crate::SvgCache::new(),
            &crate::QrMatrixCache::new(),
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
        let buf = read_rgba(&mut surface);
        // Row 0 paints, row 1 is still transparent at enter_progress 0.
        let painted = ink_bbox(&buf, 520, 160).expect("static row paints");
        assert_eq!(px_at(&buf, 520, 40, 20)[0], 255, "red cell background");
        let g = layout_table(&resolved, style_of(&resolved), 520.0, 160.0, &f, None);
        let animated_top = g.cells.iter().find(|c| c.row == 1).unwrap().rect.top as i32;
        assert!(
            painted.3 < animated_top,
            "animated row hidden at progress 0 (ink to {} vs row top {})",
            painted.3,
            animated_top
        );
    }

    #[test]
    fn test_inactive_rows_take_no_grid_space() {
        // A row that has not started yet is absent from the DOM: it gets no
        // grid row, no height, and no say in the column widths.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "600px", "borderCollapse": "collapse"},
            "children": [{"tag": "tbody", "children": [
                {"tag": "tr", "id": "r1", "children": [{"tag": "td", "content": "first", "style": {"padding": "10px"}}]},
                {"tag": "tr", "id": "r2", "children": [{"tag": "td", "content": "a much wider second row", "style": {"padding": "10px"}}]},
                {"tag": "tr", "id": "r3", "children": [{"tag": "td", "content": "third", "style": {"padding": "10px"}}]}
            ]}]
        }));
        let all = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), None);
        let only_first = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), Some(&|_n: &ResolvedNode| false));
        // No rows visible at all → empty grid.
        assert!(only_first.rows.is_empty());

        let first_row_only = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), Some(&|n: &ResolvedNode| n.id.as_deref() == Some("r1")));
        assert_eq!(first_row_only.rows.len(), 1);
        assert!(first_row_only.content_height < all.content_height, "shrinks with fewer rows");
        // The wide second row no longer influences the column's content width.
        assert!(
            first_row_only.col_max[0] < all.col_max[0],
            "{:?} vs {:?}",
            first_row_only.col_max,
            all.col_max
        );
    }

    #[test]
    fn test_min_content_never_splits_inside_a_tag() {
        // Regression: splitting `<span style="color:…">done</span>` on the space
        // inside the tag measured the raw markup (~260px) as the widest word,
        // which inflated min-content and starved the other columns.
        let style = Style { font_size: Some(LengthPercentage::Points(20.0)), ..Default::default() };
        let m = measure_text("<span style=\"color:#4ade80;\">done</span>", &style, &fonts(), None);
        assert!(m.min_w <= m.max_w + 0.5, "min {} must not exceed max {}", m.min_w, m.max_w);
        assert!(m.min_w < 120.0, "widest word is 'done': {}", m.min_w);

        assert_eq!(split_words_preserving_tags("a <b>b</b> c").len(), 3);
        // A space *inside* the tag does not split; a space in the text does.
        assert_eq!(split_words_preserving_tags("<span style=\"color: red\">done</span>").len(), 1);
        assert_eq!(split_words_preserving_tags("<span style=\"color: red\">x y</span>").len(), 2);
        assert_eq!(split_words_preserving_tags("  spaced   out  ").len(), 2);

        // And a table whose only styled cell has a space in its tag keeps
        // sensible column widths.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "820px", "fontSize": "20px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "Deploy", "style": {"padding": "14px 20px"}},
                {"tag": "td", "content": "<span style=\"color:#4ade80;\">done</span>", "style": {"padding": "14px 20px"}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 820.0, 0.0, &fonts(), None);
        // Neither column is starved (the bug made this 705px vs 114px).
        assert!(
            (g.columns[0] - g.columns[1]).abs() < 40.0 && g.columns[1] > g.columns[0] * 0.85,
            "comparable content ⇒ comparable columns: {:?}",
            g.columns
        );
    }

    #[test]
    fn test_table_box_hugs_visible_rows() {
        // Regression: an empty bordered box used to surround rows that had not
        // started yet. Only the active row (and its box) may paint.
        let resolved = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "400px", "backgroundColor": "#123456", "border": "2px solid #ffffff"},
            "children": [
                {"tag": "tr", "children": [{"tag": "td", "content": "visible", "style": {"padding": "10px"}}]},
                {"tag": "tr", "children": [{"tag": "td", "content": "hidden", "style": {"padding": "10px"}}]}
            ]
        }));
        let mut surface = surfaces::raster_n32_premul((420, 200)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        let f = fonts();
        let root = ActiveNodeState { node: &resolved, local_time: 1.0, progress: 0.5, enter_progress: 1.0, exit_progress: 0.0 };
        let row = &resolved.children[0];
        let cell = &row.children[0];
        let row_state = ActiveNodeState { node: row, local_time: 1.0, progress: 0.5, enter_progress: 1.0, exit_progress: 0.0 };
        let cell_state = ActiveNodeState { node: cell, local_time: 1.0, progress: 0.5, enter_progress: 1.0, exit_progress: 0.0 };
        let mut map: HashMap<String, &ActiveNodeState<'_>> = HashMap::new();
        map.insert(crate::layout_bridge::get_node_key(&resolved), &root);
        map.insert(crate::layout_bridge::get_node_key(row), &row_state);
        map.insert(crate::layout_bridge::get_node_key(cell), &cell_state);
        let layout = crate::layout_bridge::ComputedSceneLayout {
            root_bounds: KurboRect::new(0.0, 0.0, 420.0, 200.0),
            node_bounds: HashMap::new(),
            abs_node_bounds: HashMap::new(),
            inline_runs: HashMap::new(),
            inline_block_bounds: HashMap::new(),
        };
        crate::painter::paint_node(
            canvas,
            &resolved,
            &root,
            KurboRect::new(0.0, 0.0, 420.0, 200.0),
            Some(&layout),
            Some(&map),
            &f,
            &crate::ImageCache::new(),
            &crate::VideoCache::new(),
            &crate::LottieCache::new(),
            &crate::SvgCache::new(),
            &crate::QrMatrixCache::new(),
            None,
            &j2v_audio::AudioCache::new(),
            &crate::math_node::MathCache::new(),
        );
        let buf = read_rgba(&mut surface);
        let painted = ink_bbox(&buf, 420, 200).expect("active row paints");
        let only_visible = layout_table(&resolved, style_of(&resolved), 420.0, 0.0, &f, Some(&|n: &ResolvedNode| {
            n.children.first().and_then(|c| c.node.content.as_deref()) == Some("visible")
        }));
        let one_row_h = only_visible.content_height;
        assert_eq!(only_visible.rows.len(), 1);
        let every_row = layout_table(&resolved, style_of(&resolved), 420.0, 0.0, &f, None);
        assert!(
            every_row.content_height > one_row_h,
            "two rows are taller than one: {} vs {one_row_h}",
            every_row.content_height
        );
        // The box must end with the visible row, not with the full table.
        assert!(
            painted.3 < (one_row_h + 6.0) as i32,
            "box painted to {} but only one row (~{one_row_h}px) exists",
            painted.3
        );
    }

    #[test]
    fn test_inactive_row_is_skipped() {
        // A row whose node has no active state (not started yet) must not paint.
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "400px"},
                "children": [{"tag": "tr", "children": [
                    {"tag": "td", "content": "x", "style": {"padding": "10px", "backgroundColor": "#ff0000"}}
                ]}]
            }),
            420,
            80,
            1.0,
            false, // children states are not registered
        );
        assert!(ink_bbox(&px, 420, 80).is_none(), "cells without a state are skipped");
    }

    #[test]
    fn test_caption_and_childless_table_content_render() {
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "500px", "borderCollapse": "collapse"},
                "children": [
                    {"tag": "caption", "content": "Table caption text"},
                    {"tag": "tr", "children": [{"tag": "td", "content": "row"}]}
                ]
            }),
            520,
            160,
            1.0,
            true,
        );
        assert!(ink_bbox(&px, 520, 160).is_some(), "caption + row paint");

        // JS parity: `content` on a childless table becomes its innerHTML.
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "content": "Loose table content",
                "style": {"width": "400px"}
            }),
            420,
            80,
            1.0,
            true,
        );
        assert!(ink_bbox(&px, 420, 80).is_some(), "content renders inside the table box");
    }

    #[test]
    fn test_cell_block_child_renders() {
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "500px"},
                "children": [{"tag": "tr", "children": [
                    {"tag": "td", "style": {"padding": "10px"}, "children": [
                        {"tag": "div", "content": "block child one", "style": {"color": "#ff00ff", "fontSize": "18px"}},
                        {"tag": "div", "content": "block child two", "style": {"color": "#ff00ff", "fontSize": "18px"}}
                    ]},
                    {"tag": "td", "content": "plain"}
                ]}]
            }),
            520,
            140,
            1.0,
            true,
        );
        let bbox = ink_bbox(&px, 520, 140).expect("cell children paint");
        // Two stacked block children → ink spans more than one 18px line.
        assert!(bbox.3 - bbox.1 > 30, "two block children stack: {bbox:?}");
    }

    #[test]
    fn test_nested_block_children_stack_recursively() {
        // A div with text *and* children: the text renders first, then the
        // nested block below it (mirroring a block container's inline content).
        let resolved = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "500px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "style": {"padding": "10px"}, "children": [
                    {"tag": "div", "content": "outer title", "style": {"color": "#ff0000", "fontSize": "18px"}, "children": [
                        {"tag": "div", "content": "nested body", "style": {"color": "#00ff00", "fontSize": "18px"}}
                    ]}
                ]},
                {"tag": "td", "content": "x"}
            ]}]
        }));
        let boxes = layout_block_children(&resolved.children[0].children[0], 480.0, &Style::default(), &fonts(), 0);
        assert_eq!(boxes.len(), 1);
        let outer = &resolved.children[0].children[0];
        let outer_boxes = layout_block_children(outer, 480.0, &Style::default(), &fonts(), 1);
        assert_eq!(outer_boxes.len(), 1);
        // The outer block is tall enough for its own text *and* the nested one
        // (offsets are relative to the block's content box, below its text).
        let at_18px = Style { font_size: Some(LengthPercentage::Points(18.0)), ..Default::default() };
        let text_h = measure_text("outer title", &at_18px, &fonts(), Some(480.0)).height;
        let nested_h = measure_text("nested body", &at_18px, &fonts(), Some(480.0)).height;
        assert!(
            boxes[0].height >= text_h + nested_h - 0.5,
            "outer height {} vs text {text_h} + nested {nested_h}",
            boxes[0].height
        );
        assert_eq!(outer_boxes[0].offset, 0.0, "first nested block sits at the top");

        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "500px"},
                "children": [{"tag": "tr", "children": [
                    {"tag": "td", "style": {"padding": "10px"}, "children": [
                        {"tag": "div", "content": "outer title", "style": {"color": "#ff0000", "fontSize": "18px"}, "children": [
                            {"tag": "div", "content": "nested body", "style": {"color": "#00ff00", "fontSize": "18px"}}
                        ]}
                    ]},
                    {"tag": "td", "content": "x"}
                ]}]
            }),
            520,
            140,
            1.0,
            true,
        );
        let bbox = ink_bbox(&px, 520, 140).expect("nested blocks paint");
        assert!(bbox.3 - bbox.1 > 30, "two text lines stacked: {bbox:?}");
    }

    #[test]
    fn test_nested_table_is_laid_out_and_painted() {
        // A `<table>` inside a `<td>` runs the same grid algorithm, and asks the
        // parent column for its natural width.
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "600px", "borderCollapse": "collapse"},
                "children": [{"tag": "tr", "children": [
                    {"tag": "td", "content": "outer", "style": {"padding": "10px"}},
                    {"tag": "td", "style": {"padding": "10px"}, "children": [
                        {"tag": "table", "style": {"width": "200px", "borderCollapse": "collapse"}, "children": [
                            {"tag": "tr", "children": [
                                {"tag": "td", "content": "in1", "style": {"padding": "8px", "backgroundColor": "#ff0000"}},
                                {"tag": "td", "content": "in2", "style": {"padding": "8px", "backgroundColor": "#00ff00"}}
                            ]}
                        ]}
                    ]}
                ]}]
            }),
            640,
            200,
            1.0,
            true,
        );
        // Both nested cells paint (the outer table has no red/green of its own).
        let (mut red, mut green) = (0, 0);
        for y in 0..200 {
            for x in 0..640 {
                let [r, g, b, a] = px_at(&px, 640, x, y);
                if a > 200 && r > 200 && g < 60 && b < 60 {
                    red += 1;
                }
                if a > 200 && g > 200 && r < 60 && b < 60 {
                    green += 1;
                }
            }
        }
        assert!(red > 200, "nested red cell paints: {red}px");
        assert!(green > 200, "nested green cell paints: {green}px");

        // The nested table contributes width to its column, so the cell is wide
        // enough to hold it (it used to collapse to the 1px padding).
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "600px", "borderCollapse": "collapse"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "outer", "style": {"padding": "10px"}},
                {"tag": "td", "style": {"padding": "10px"}, "children": [
                    {"tag": "table", "style": {"width": "200px"}, "children": [
                        {"tag": "tr", "children": [{"tag": "td", "content": "x", "style": {"padding": "6px"}}]}
                    ]}
                ]}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 600.0, 0.0, &fonts(), None);
        assert!(g.columns[1] >= 200.0, "nested grid reserves its width: {:?}", g.columns);
        assert!(g.cells[1].content_h > 20.0, "nested grid reserves its height");
    }

    #[test]
    fn test_rendering_is_deterministic_and_reacts_to_width() {
        let a = render_table(simple_table(serde_json::json!({"width": "600px"})), 640, 240, 1.0, true);
        let b = render_table(simple_table(serde_json::json!({"width": "600px"})), 640, 240, 1.0, true);
        assert_eq!(a, b, "same input → same pixels");
        let wide = render_table(simple_table(serde_json::json!({"width": "900px"})), 940, 240, 1.0, true);
        let wide_bbox = ink_bbox(&wide, 940, 240).unwrap();
        let narrow_bbox = ink_bbox(&a, 640, 240).unwrap();
        assert!(wide_bbox.2 > narrow_bbox.2, "wider table paints wider");
    }

    #[test]
    fn test_inline_html_and_unsafe_tags() {
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "600px"},
                "children": [{"tag": "tr", "children": [
                    {"tag": "td", "content": "<strong>Bold</strong> plain", "style": {"padding": "10px"}},
                    {"tag": "td", "content": "<marquee>stripped</marquee>", "style": {"padding": "10px"}}
                ]}]
            }),
            640,
            120,
            1.0,
            true,
        );
        assert!(ink_bbox(&px, 640, 120).is_some());
        let table = node(serde_json::json!({
            "tag": "table",
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "<marquee>hi</marquee>"}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 400.0, 0.0, &fonts(), None);
        assert_eq!(g.cells[0].text.as_deref(), Some("hi"));
    }

    #[test]
    fn test_table_percentage_radius_uses_box_size() {
        let mut style = Style::default();
        style.border_radius = Some(LengthPercentage::Percent(0.5));
        let box_style = box_style_for(Some(&style), 200.0, 80.0, None);
        assert_eq!(box_style.border_radius, 40.0);
        assert_eq!(box_style.border_radii, [40.0, 40.0, 40.0, 40.0]);
    }

    #[test]
    fn test_table_row_and_section_render_background_image_only() {
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "120px", "borderCollapse": "collapse"},
                "children": [{
                    "tag": "tbody",
                    "style": {"backgroundImage": "linear-gradient(#0000ff, #0000ff)"},
                    "children": [{
                        "tag": "tr",
                        "style": {
                            "height": "60px",
                            "backgroundImage": "linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5))"
                        },
                        "children": [{
                            "tag": "td",
                            "content": "",
                            "style": {"width": "120px"}
                        }]
                    }]
                }]
            }),
            140,
            80,
            1.0,
            true,
        );
        let i = ((30 * 140 + 60) * 4) as usize;
        let (r, b) = (px[i], px[i + 2]);
        assert!(
            r > 100 && b > 100,
            "section blue gradient + row translucent red gradient should blend purple, got R={r} B={b}"
        );
    }

    #[test]
    fn test_table_cell_keeps_bg_color_under_translucent_gradient_layer() {
        let px = render_table(
            serde_json::json!({
                "tag": "table",
                "style": {"width": "120px", "borderCollapse": "collapse"},
                "children": [{"tag": "tr", "style": {"height": "60px"}, "children": [{
                    "tag": "td",
                    "content": "",
                    "style": {
                        "width": "120px",
                        "backgroundColor": "#0000ff",
                        "backgroundImage": "linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5))"
                    }
                }]}]
            }),
            140,
            80,
            1.0,
            true,
        );
        let i = ((30 * 140 + 60) * 4) as usize;
        let (r, b) = (px[i], px[i + 2]);
        assert!(r > 100 && b > 100, "cell bg_color + translucent red gradient should blend purple, got R={r} B={b}");
    }

    #[test]
    fn test_empty_and_degenerate_tables_do_not_panic() {
        // No rows at all.
        let px = render_table(serde_json::json!({"tag": "table", "style": {"width": "300px"}}), 320, 60, 1.0, true);
        assert!(ink_bbox(&px, 320, 60).is_none());

        // colspan overflowing the grid, rowspan past the last row.
        let table = node(serde_json::json!({
            "tag": "table",
            "style": {"width": "300px"},
            "children": [{"tag": "tr", "children": [
                {"tag": "td", "content": "a", "attrs": {"colspan": 9}},
                {"tag": "td", "content": "b", "attrs": {"rowspan": 9}}
            ]}]
        }));
        let g = layout_table(&table, style_of(&table), 300.0, 0.0, &fonts(), None);
        assert!(!g.cells.is_empty());
        assert!(g.cells.iter().all(|c| c.rect.width().is_finite() && c.rect.height().is_finite()));

        // Zero-size box: geometry stays finite and nothing panics.
        let table = node(simple_table(serde_json::json!({})));
        for (w, h) in [(0.0, 0.0), (0.0, 100.0), (100.0, 0.0), (10_000.0, 0.0)] {
            let g = layout_table(&table, style_of(&table), w, h, &fonts(), None);
            assert!(g.cells.iter().all(|c| c.rect.left.is_finite()));
        }
    }

    #[test]
    fn test_table_cell_rect_slices_rows_and_columns() {
        let table = node(serde_json::json!({
            "tag": "table",
            "children": [
                {"tag": "thead", "children": [
                    {"tag": "tr", "children": [
                        {"tag": "th", "content": "Metric"},
                        {"tag": "th", "content": "Value"}
                    ]}
                ]},
                {"tag": "tbody", "children": [
                    {"tag": "tr", "children": [
                        {"tag": "td", "content": "Growth"},
                        {"tag": "td", "content": "+32%"}
                    ]},
                    {"tag": "tr", "children": [
                        {"tag": "td", "content": "Churn"},
                        {"tag": "td", "content": "1.1%"}
                    ]}
                ]}
            ]
        }));
        let rect = KurboRect::new(0.0, 0.0, 440.0, 300.0);
        // Row 0 = header; rows split evenly in thirds.
        let head = table_cell_rect(&table, rect, 0, None).expect("header");
        assert!((head.y0 - 0.0).abs() < 1e-6 && (head.y1 - 100.0).abs() < 1e-6);
        assert!((head.x1 - head.x0 - 440.0).abs() < 1e-6);
        // Cell (2,1): first body row, first column.
        let cell = table_cell_rect(&table, rect, 2, Some(1)).expect("cell");
        assert!((cell.x0 - 0.0).abs() < 1e-6 && (cell.x1 - 220.0).abs() < 1e-6);
        assert!((cell.y0 - 100.0).abs() < 1e-6 && (cell.y1 - 200.0).abs() < 1e-6);
        // Out-of-range column and zero column are rejected, never panic.
        assert!(table_cell_rect(&table, rect, 2, Some(3)).is_none());
        assert!(table_cell_rect(&table, rect, 2, Some(0)).is_none());
        assert!(table_cell_rect(&table, rect, 9, None).is_none());
    }

    #[test]
    fn test_layout_block_children_measures_baked_content_without_static_text() {
        let mut cell = node(serde_json::json!({
            "tag": "td",
            "children": [
                { "tag": "div", "style": { "fontSize": "14px" } }
            ]
        }));
        cell.children[0].node.baked_frames = Some(j2v_types::BakedNodeFrames {
            start_frame: 0,
            frames: vec![j2v_types::FrameOverride {
                content: Some("S=2.4s F144 | G=5.4s F324".to_string()),
                ..Default::default()
            }],
            affects_layout: false,
        });
        let boxes = layout_block_children(&cell, 300.0, &Style::default(), &fonts(), 0);
        assert_eq!(boxes.len(), 1);
        assert!(boxes[0].height > 0.0, "expected baked content to reserve height, got {}", boxes[0].height);
    }
}
