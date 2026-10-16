use skia_safe::font_style::{Slant, Weight};
use skia_safe::textlayout::{Paragraph, ParagraphBuilder, ParagraphStyle, RectHeightStyle, RectWidthStyle, TextAlign, TextStyle, TextShadow, TextDecorationStyle as SkDecorationStyle};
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
    pub word_spacing: Option<f32>,
    pub typing_progress: Option<f32>,
    pub direction: Option<j2v_types::style::Direction>,
    pub text_decoration: Option<j2v_types::style::TextDecoration>,
    pub text_decoration_style: Option<j2v_types::style::TextDecorationStyle>,
    pub text_decoration_color: Option<Color4f>,
    pub text_decoration_thickness: Option<f32>,
    pub foreground_shader: Option<skia_safe::Shader>,
    pub stroke_paint: Option<skia_safe::Paint>,
    pub text_shadow: Option<&'a str>,
    pub font_variant_numeric: Option<j2v_types::style::FontVariantNumeric>,
    pub font_feature_settings: Option<&'a str>,
    pub text_transform: Option<j2v_types::style::TextTransform>,
    pub white_space: Option<j2v_types::style::WhiteSpace>,
    pub text_wrap: Option<j2v_types::style::TextWrap>,
    pub text_overflow: Option<j2v_types::style::TextOverflow>,
    pub line_clamp: Option<usize>,
    pub baseline_shift: Option<f32>,
}

impl<'a> Default for TextRenderParams<'a> {
    fn default() -> Self {
        Self {
            text: "",
            font_family: "Google Sans",
            font_size: 16.0,
            font_weight: 400,
            font_style: None,
            color: Color4f::new(1.0, 1.0, 1.0, 1.0),
            text_align: TextAlign::Left,
            line_height: None,
            letter_spacing: None,
            word_spacing: None,
            typing_progress: None,
            direction: None,
            text_decoration: None,
            text_decoration_style: None,
            text_decoration_color: None,
            text_decoration_thickness: None,
            foreground_shader: None,
            stroke_paint: None,
            text_shadow: None,
            font_variant_numeric: None,
            font_feature_settings: None,
            text_transform: None,
            white_space: None,
            text_wrap: None,
            text_overflow: None,
            line_clamp: None,
            baseline_shift: None,
        }
    }
}

pub fn parse_text_stroke(s: &str) -> Option<(f32, j2v_types::values::Color)> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.len() < 2 {
        return None;
    }
    let mut width = None;
    let mut color_str = String::new();
    for part in parts {
        if width.is_none() && (part.ends_with("px") || part.parse::<f32>().is_ok()) {
            let num_str = part.strip_suffix("px").unwrap_or(part);
            if let Ok(w) = num_str.parse::<f32>() {
                width = Some(w);
                continue;
            }
        }
        if !color_str.is_empty() {
            color_str.push(' ');
        }
        color_str.push_str(part);
    }
    let width = width?;
    let color = j2v_types::values::Color::parse(&color_str)?;
    Some((width, color))
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedTextShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub color: j2v_types::values::Color,
}

pub fn parse_text_shadows(s: &str) -> Vec<ParsedTextShadow> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut depth: usize = 0;
    for c in s.chars() {
        match c {
            '(' => {
                depth += 1;
                current.push(c);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                current.push(c);
            }
            ',' if depth == 0 => {
                if let Some(sh) = parse_single_text_shadow(current.trim()) {
                    result.push(sh);
                }
                current.clear();
            }
            _ => current.push(c),
        }
    }
    if let Some(sh) = parse_single_text_shadow(current.trim()) {
        result.push(sh);
    }
    result
}

fn parse_single_text_shadow(s: &str) -> Option<ParsedTextShadow> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let mut tokens = Vec::new();
    let mut cur = String::new();
    let mut depth: usize = 0;
    for c in s.chars() {
        match c {
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth = depth.saturating_sub(1);
                cur.push(c);
            }
            ' ' | '\t' if depth == 0 => {
                if !cur.is_empty() {
                    tokens.push(cur.clone());
                    cur.clear();
                }
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }

    if tokens.len() < 2 {
        return None;
    }

    let mut color = None;
    let mut num_tokens = Vec::new();

    for token in tokens {
        if color.is_none() {
            if let Some(c) = j2v_types::values::Color::parse(&token) {
                color = Some(c);
                continue;
            }
        }
        let stripped = token.strip_suffix("px").unwrap_or(&token);
        if let Ok(v) = stripped.parse::<f32>() {
            num_tokens.push(v);
        }
    }

    if num_tokens.len() < 2 {
        return None;
    }

    let offset_x = num_tokens[0];
    let offset_y = num_tokens[1];
    let blur_radius = if num_tokens.len() >= 3 { num_tokens[2] } else { 0.0 };
    let color = color.unwrap_or(j2v_types::values::Color::BLACK);

    Some(ParsedTextShadow {
        offset_x,
        offset_y,
        blur_radius,
        color,
    })
}

pub fn capitalize_words(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut capitalize_next = true;
    for c in s.chars() {
        if c.is_whitespace() {
            capitalize_next = true;
            result.push(c);
        } else if capitalize_next {
            for uc in c.to_uppercase() {
                result.push(uc);
            }
            capitalize_next = false;
        } else {
            for lc in c.to_lowercase() {
                result.push(lc);
            }
        }
    }
    result
}

pub fn apply_font_feature_settings(text_style: &mut TextStyle, s: &str) {
    for item in s.split(',') {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        let tag_raw = parts[0].trim_matches(|c| c == '\'' || c == '"');
        if tag_raw.len() == 4 {
            let val: i32 = if parts.len() > 1 {
                parts[1].parse().unwrap_or(1)
            } else {
                1
            };
            text_style.add_font_feature(tag_raw, val);
        }
    }
}

/// Rounded-pill highlight for one `<code>`/`<kbd>` run, as UTF-16 offsets into
/// the shaped paragraph text (`Paragraph::get_rects_for_range` indexing).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonoHighlight {
    pub start: usize,
    pub end: usize,
    pub kbd: bool,
}

pub fn create_paragraph(
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    max_width: f32,
) -> Paragraph {
    create_rich_paragraph(params, font_registry, max_width).0
}

pub fn create_rich_paragraph(
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    max_width: f32,
) -> (Paragraph, Vec<MonoHighlight>) {
    let mut para_style = ParagraphStyle::new();
    para_style.set_text_align(params.text_align);

    let text_dir = match params.direction {
        Some(j2v_types::style::Direction::Rtl) => skia_safe::textlayout::TextDirection::RTL,
        _ => skia_safe::textlayout::TextDirection::LTR,
    };
    para_style.set_text_direction(text_dir);

    // Max lines and ellipsis truncation (line clamp)
    if let Some(clamp) = params.line_clamp {
        para_style.set_max_lines(Some(clamp));
    }
    if matches!(params.text_overflow, Some(j2v_types::style::TextOverflow::Ellipsis)) {
        para_style.set_ellipsis("…");
    }

    let slant = match params.font_style {
        Some(j2v_types::style::FontStyle::Italic) | Some(j2v_types::style::FontStyle::Oblique) => {
            Slant::Italic
        }
        _ => Slant::Upright,
    };

    let is_mono = params.font_family.eq_ignore_ascii_case("monospace")
        || params.font_family.eq_ignore_ascii_case("ui-monospace")
        || params.font_family.eq_ignore_ascii_case("noto sans mono");

    let families: Vec<&str> = if is_mono {
        vec![
            params.font_family,
            "Noto Sans Mono",
            "monospace",
            "ui-monospace",
            "Google Sans",
            "sans-serif",
            "Noto Color Emoji",
            "Noto Sans SC",
            "Noto Sans TC",
            "Noto Sans JP",
            "Noto Sans KR",
            "Noto Sans Symbols",
            "Noto Sans Symbols 2",
            "DejaVu Sans Mono",
            "Liberation Mono",
        ]
    } else {
        vec![
            params.font_family,
            "Google Sans",
            "sans-serif",
            "system-ui",
            "Noto Color Emoji",
            "Noto Sans SC",
            "Noto Sans TC",
            "Noto Sans JP",
            "Noto Sans KR",
            "Noto Sans Symbols",
            "Noto Sans Symbols 2",
            "DejaVu Sans",
            "Liberation Sans",
        ]
    };
    let mut base_text_style = TextStyle::new();
    base_text_style.set_font_size(params.font_size);
    if let Some(ref stroke_paint) = params.stroke_paint {
        base_text_style.set_foreground_paint(stroke_paint);
    } else if let Some(ref shader) = params.foreground_shader {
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

    if let Some(ds) = params.text_decoration_style {
        let sk_ds = match ds {
            j2v_types::style::TextDecorationStyle::Solid => SkDecorationStyle::Solid,
            j2v_types::style::TextDecorationStyle::Double => SkDecorationStyle::Double,
            j2v_types::style::TextDecorationStyle::Dotted => SkDecorationStyle::Dotted,
            j2v_types::style::TextDecorationStyle::Dashed => SkDecorationStyle::Dashed,
            j2v_types::style::TextDecorationStyle::Wavy => SkDecorationStyle::Wavy,
        };
        base_text_style.set_decoration_style(sk_ds);
    }

    if let Some(col) = params.text_decoration_color {
        base_text_style.set_decoration_color(col.to_color());
    }

    if let Some(thickness) = params.text_decoration_thickness {
        base_text_style.set_decoration_thickness_multiplier(thickness);
    }

    if let Some(spacing) = params.letter_spacing {
        base_text_style.set_letter_spacing(spacing);
    }
    if let Some(ws) = params.word_spacing {
        base_text_style.set_word_spacing(ws);
    }
    if let Some(bs) = params.baseline_shift {
        base_text_style.set_baseline_shift(bs);
    }
    if let Some(lh) = params.line_height {
        base_text_style.set_height(lh);
        base_text_style.set_height_override(true);
    }

    // Text shadows
    if let Some(ts_str) = params.text_shadow {
        for sh in parse_text_shadows(ts_str) {
            let sk_sh = TextShadow::new(
                skia_safe::Color4f::new(sh.color.r, sh.color.g, sh.color.b, sh.color.a).to_color(),
                Point::new(sh.offset_x, sh.offset_y),
                sh.blur_radius as f64,
            );
            base_text_style.add_shadow(sk_sh);
        }
    }

    // Font variant numeric
    if let Some(fvn) = params.font_variant_numeric {
        match fvn {
            j2v_types::style::FontVariantNumeric::TabularNums => {
                base_text_style.add_font_feature("tnum", 1);
            }
            j2v_types::style::FontVariantNumeric::ProportionalNums => {
                base_text_style.add_font_feature("pnum", 1);
            }
            j2v_types::style::FontVariantNumeric::OldstyleNums => {
                base_text_style.add_font_feature("onum", 1);
            }
            j2v_types::style::FontVariantNumeric::LiningNums => {
                base_text_style.add_font_feature("lnum", 1);
            }
            j2v_types::style::FontVariantNumeric::DiagonalFractions => {
                base_text_style.add_font_feature("frac", 1);
            }
            j2v_types::style::FontVariantNumeric::Ordinal => {
                base_text_style.add_font_feature("ordn", 1);
            }
            j2v_types::style::FontVariantNumeric::SlashedZero => {
                base_text_style.add_font_feature("zero", 1);
            }
            _ => {}
        }
    }

    // OpenType font feature settings
    if let Some(ffs) = params.font_feature_settings {
        apply_font_feature_settings(&mut base_text_style, ffs);
    }

    para_style.set_text_style(&base_text_style);

    let mut builder = ParagraphBuilder::new(&para_style, font_registry.collection.clone());

    // Apply text-transform (uppercase, lowercase, capitalize)
    let transformed_raw = match params.text_transform {
        Some(j2v_types::style::TextTransform::Uppercase) => params.text.to_uppercase(),
        Some(j2v_types::style::TextTransform::Lowercase) => params.text.to_lowercase(),
        Some(j2v_types::style::TextTransform::Capitalize) => capitalize_words(params.text),
        _ => params.text.to_string(),
    };

    // Determine effective text based on typing progress if present
    let text_to_format = if let Some(prog) = params.typing_progress {
        let chars: Vec<char> = transformed_raw.chars().collect();
        let count = ((chars.len() as f32) * prog.clamp(0.0, 1.0)).round() as usize;
        let mut s: String = chars[..count.min(chars.len())].iter().collect();
        if prog < 1.0 {
            s.push('|');
        }
        s
    } else {
        transformed_raw
    };

    let mono_highlights =
        build_styled_spans(&mut builder, &text_to_format, &base_text_style, params.font_family);

    let mut paragraph = builder.build();

    // Determine layout width: if nowrap is requested, use unconstrained width
    let layout_width = if matches!(params.white_space, Some(j2v_types::style::WhiteSpace::Nowrap))
        || matches!(params.text_wrap, Some(j2v_types::style::TextWrap::Nowrap))
    {
        100_000.0
    } else {
        max_width
    };

    paragraph.layout(layout_width);

    // Balanced line breaking (balance / pretty)
    if matches!(params.text_wrap, Some(j2v_types::style::TextWrap::Balance) | Some(j2v_types::style::TextWrap::Pretty))
        && layout_width < 50_000.0
        && paragraph.line_number() > 1
    {
        let target_lines = paragraph.line_number();
        let mut low = paragraph.min_intrinsic_width().ceil().max(10.0);
        let mut high = layout_width;
        let mut best_w = layout_width;

        for _ in 0..8 {
            let mid = (low + high) * 0.5;
            paragraph.layout(mid);
            if paragraph.line_number() <= target_lines {
                best_w = mid;
                high = mid;
            } else {
                low = mid;
            }
        }
        paragraph.layout(best_w);
    }

    (paragraph, mono_highlights)
}

pub fn render_text_paragraph(
    canvas: &Canvas,
    paragraph: &Paragraph,
    origin: Point,
) {
    paragraph.paint(canvas, origin);
}

/// Paints rounded slate pills behind `<code>`/`<kbd>` runs, then the text.
/// `font_size` is the paragraph base size — pill padding and corner radius
/// scale from it so pills stay proportional at any text size.
pub fn render_rich_paragraph(
    canvas: &Canvas,
    paragraph: &Paragraph,
    highlights: &[MonoHighlight],
    origin: Point,
    font_size: f32,
) {
    draw_mono_pills(canvas, paragraph, highlights, origin, font_size);
    paragraph.paint(canvas, origin);
}

fn draw_mono_pills(
    canvas: &Canvas,
    paragraph: &Paragraph,
    highlights: &[MonoHighlight],
    origin: Point,
    font_size: f32,
) {
    if highlights.is_empty() {
        return;
    }
    // Horizontal breathing must stay well inside one inter-word space
    // (proportional space ≈ 0.25em) so pills never touch surrounding words
    // nor overlap a sibling pill across their shared space.
    let pad_x = font_size * 0.12;
    let pad_y = font_size * 0.14;
    let radius = (font_size * 0.28).clamp(3.0, 9.0);
    for hl in highlights {
        if hl.end <= hl.start {
            continue;
        }
        let boxes = paragraph.get_rects_for_range(
            hl.start..hl.end,
            RectHeightStyle::Tight,
            RectWidthStyle::Tight,
        );
        let mut paint = skia_safe::Paint::default();
        paint.set_anti_alias(true);
        if hl.kbd {
            paint.set_color(skia_safe::Color::from_argb(71, 148, 163, 184));
        } else {
            paint.set_color(skia_safe::Color::from_argb(51, 148, 163, 184));
        }
        for tb in &boxes {
            let r = tb.rect;
            if r.width() <= 0.0 || r.height() <= 0.0 {
                continue;
            }
            let rr = skia_safe::RRect::new_rect_xy(
                skia_safe::Rect::from_ltrb(
                    r.left() + origin.x - pad_x,
                    r.top() + origin.y - pad_y,
                    r.right() + origin.x + pad_x,
                    r.bottom() + origin.y + pad_y,
                ),
                radius,
                radius,
            );
            canvas.draw_rrect(rr, &paint);
        }
    }
}

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// Ultra-fast non-cryptographic 64-bit mixer (FxHash) for nanosecond paragraph caching.
#[derive(Default)]
pub struct FastHasher(u64);

impl Hasher for FastHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut hash = if self.0 == 0 { 0xcbf29ce484222325 } else { self.0 };
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            let val = u64::from_ne_bytes(chunk.try_into().unwrap());
            hash = (hash ^ val).wrapping_mul(0x517cc1b727220a95);
        }
        for &byte in chunks.remainder() {
            hash = (hash ^ (byte as u64)).wrapping_mul(0x517cc1b727220a95);
        }
        self.0 = hash;
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        let mut hash = if self.0 == 0 { 0xcbf29ce484222325 } else { self.0 };
        hash = (hash ^ i).wrapping_mul(0x517cc1b727220a95);
        self.0 = hash;
    }

    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.write_u64(i as u64);
    }

    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.write_u64(i as u64);
    }

    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.write_u64(i as u64);
    }

    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64);
    }
}

struct CachedParagraph {
    paragraph: Paragraph,
    mono_highlights: Vec<MonoHighlight>,
    pill_font_size: f32,
    last_used: u64,
}

/// Thread-safe context-level paragraph cache.
/// Caches shaped Skia `Paragraph` instances for static text across frames,
/// avoiding expensive HarfBuzz cluster shaping and line break layouts.
/// Uses generational partial eviction to prevent cache thrashing on large projects.
#[derive(Clone, Default)]
pub struct ParagraphCache {
    paragraphs: Arc<Mutex<HashMap<u64, CachedParagraph>>>,
    tick: Arc<std::sync::atomic::AtomicU64>,
}

impl ParagraphCache {
    pub const MAX_CAPACITY: usize = 4096;
    pub const TARGET_CAPACITY: usize = 2048;

    pub fn new() -> Self {
        Self {
            paragraphs: Arc::new(Mutex::new(HashMap::new())),
            tick: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    #[inline]
    fn next_tick(&self) -> u64 {
        self.tick.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    }

    fn maybe_evict(&self, map: &mut HashMap<u64, CachedParagraph>) {
        if map.len() >= Self::MAX_CAPACITY {
            let mut timestamps: Vec<u64> = map.values().map(|v| v.last_used).collect();
            if timestamps.len() > Self::TARGET_CAPACITY {
                timestamps.sort_unstable();
                let cutoff = timestamps[timestamps.len() - Self::TARGET_CAPACITY];
                map.retain(|_, v| v.last_used >= cutoff);
            }
        }
    }

    /// Invokes `action` with a shaped `Paragraph`.
    /// Hits the cache if present, otherwise shapes the paragraph once, caches it, and invokes `action`.
    pub fn with_cached_or_create<R>(
        &self,
        key: u64,
        params: &TextRenderParams<'_>,
        font_registry: &FontRegistry,
        layout_width: f32,
        action: impl FnOnce(&Paragraph) -> R,
    ) -> R {
        self.with_cached_rich_or_create(key, params, font_registry, layout_width, |para, _, _| {
            action(para)
        })
    }

    /// Rich variant: also provides `<code>`/`<kbd>` pill ranges and the base
    /// font size pills scale from. Highlights are cached alongside the paragraph.
    pub fn with_cached_rich_or_create<R>(
        &self,
        key: u64,
        params: &TextRenderParams<'_>,
        font_registry: &FontRegistry,
        layout_width: f32,
        action: impl FnOnce(&Paragraph, &[MonoHighlight], f32) -> R,
    ) -> R {
        if let Ok(mut map) = self.paragraphs.lock() {
            if let Some(entry) = map.get_mut(&key) {
                entry.last_used = self.next_tick();
                return action(&entry.paragraph, &entry.mono_highlights, entry.pill_font_size);
            }
        }

        let (paragraph, mono_highlights) = create_rich_paragraph(params, font_registry, layout_width);
        let pill_font_size = params.font_size;
        let res = action(&paragraph, &mono_highlights, pill_font_size);

        if let Ok(mut map) = self.paragraphs.lock() {
            self.maybe_evict(&mut map);
            let tick = self.next_tick();
            map.insert(
                key,
                CachedParagraph { paragraph, mono_highlights, pill_font_size, last_used: tick },
            );
        }

        res
    }

    pub fn clear(&self) {
        if let Ok(mut map) = self.paragraphs.lock() {
            map.clear();
        }
    }
}

pub fn hash_paragraph_key(node_key: &str, params: &TextRenderParams<'_>, width: f32) -> u64 {
    let mut h = FastHasher::default();
    node_key.hash(&mut h);
    params.text.hash(&mut h);
    params.font_family.hash(&mut h);
    params.font_size.to_bits().hash(&mut h);
    params.font_weight.hash(&mut h);
    if let Some(fs) = params.font_style {
        (fs as u8).hash(&mut h);
    }
    params.color.r.to_bits().hash(&mut h);
    params.color.g.to_bits().hash(&mut h);
    params.color.b.to_bits().hash(&mut h);
    params.color.a.to_bits().hash(&mut h);
    (params.text_align as u8).hash(&mut h);
    if let Some(lh) = params.line_height {
        lh.to_bits().hash(&mut h);
    }
    if let Some(ls) = params.letter_spacing {
        ls.to_bits().hash(&mut h);
    }
    if let Some(ws) = params.word_spacing {
        ws.to_bits().hash(&mut h);
    }
    params.stroke_paint.is_some().hash(&mut h);
    if let Some(ts) = params.text_shadow {
        ts.hash(&mut h);
    }
    if let Some(fvn) = params.font_variant_numeric {
        (fvn as u8).hash(&mut h);
    }
    if let Some(ffs) = params.font_feature_settings {
        ffs.hash(&mut h);
    }
    if let Some(tt) = params.text_transform {
        (tt as u8).hash(&mut h);
    }
    if let Some(ws) = params.white_space {
        (ws as u8).hash(&mut h);
    }
    if let Some(tw) = params.text_wrap {
        (tw as u8).hash(&mut h);
    }
    if let Some(to) = params.text_overflow {
        (to as u8).hash(&mut h);
    }
    if let Some(lc) = params.line_clamp {
        lc.hash(&mut h);
    }
    if let Some(bs) = params.baseline_shift {
        bs.to_bits().hash(&mut h);
    }
    if let Some(dir) = params.direction {
        (dir as u8).hash(&mut h);
    }
    if let Some(td) = params.text_decoration {
        (td as u8).hash(&mut h);
    }
    if let Some(tds) = params.text_decoration_style {
        (tds as u8).hash(&mut h);
    }
    if let Some(ref tdc) = params.text_decoration_color {
        tdc.r.to_bits().hash(&mut h);
        tdc.g.to_bits().hash(&mut h);
        tdc.b.to_bits().hash(&mut h);
        tdc.a.to_bits().hash(&mut h);
    }
    if let Some(tdt) = params.text_decoration_thickness {
        tdt.to_bits().hash(&mut h);
    }
    (width.round() as i32).hash(&mut h);
    h.finish()
}

pub fn render_cached_paragraph_or_create(
    canvas: &Canvas,
    origin: Point,
    node_key: &str,
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    layout_width: f32,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let is_typing = params.typing_progress.is_some();
    let can_cache = paragraph_cache.is_some() && !is_typing && params.foreground_shader.is_none();

    if can_cache {
        let cache_ref = paragraph_cache.unwrap();
        let key = hash_paragraph_key(node_key, params, layout_width);
        cache_ref.with_cached_rich_or_create(
            key,
            params,
            font_registry,
            layout_width,
            |para, highlights, pill_size| {
                render_rich_paragraph(canvas, para, highlights, origin, pill_size);
            },
        );
    } else {
        let (para, highlights) = create_rich_paragraph(params, font_registry, layout_width);
        render_rich_paragraph(canvas, &para, &highlights, origin, params.font_size);
    }
}

#[derive(Debug, Clone)]
struct ActiveSpanState {
    bold: bool,
    italic: bool,
    underline: bool,
    line_through: bool,
    color: Option<Color4f>,
    mono: bool,
    kbd: bool,
    pre: bool,
    /// `<sub>` / `<sup>` — baseline shift + size reduction (HTML UA sheet).
    shift: f32,
    /// `<small>` — font size reduction only.
    small: bool,
}

#[inline]
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Appends `s` to the paragraph while advancing the UTF-16 cursor that
/// `<code>`/`<kbd>` pill ranges are measured in.
#[inline]
fn push_tracked_text(builder: &mut ParagraphBuilder, pos: &mut usize, s: &str) {
    builder.add_text(s);
    *pos += utf16_len(s);
}

fn build_styled_spans(
    builder: &mut ParagraphBuilder,
    raw_content: &str,
    base_style: &TextStyle,
    font_family: &str,
) -> Vec<MonoHighlight> {
    if !raw_content.contains('<') {
        builder.add_text(raw_content);
        return Vec::new();
    }

    let mut state_stack = vec![ActiveSpanState {
        bold: false,
        italic: false,
        underline: false,
        line_through: false,
        color: None,
        mono: false,
        kbd: false,
        pre: false,
        shift: 0.0,
        small: false,
    }];

    // UTF-16 cursor into the shaped paragraph text; pill ranges are recorded
    // against it. Parallel to `state_stack` for open `<code>`/`<kbd>` runs.
    let mut utf16_pos: usize = 0;
    let mut mono_stack: Vec<(usize, bool)> = Vec::new();
    let mut highlights: Vec<MonoHighlight> = Vec::new();

    let mut current_slice = String::new();
    let mut chars = raw_content.chars().peekable();

    while let Some(c) = chars.next() {
        if c == '<' {
            if !current_slice.is_empty() {
                push_tracked_text(builder, &mut utf16_pos, &current_slice);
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
                        "b" | "strong" | "i" | "em" | "u" | "s" | "del" | "strike" | "mark"
                        | "span" | "code" | "kbd" | "pre" | "samp" | "tt" | "sub" | "sup"
                        | "small" => {
                            if state_stack.len() > 1 {
                                let popped = state_stack.pop().unwrap();
                                builder.pop();
                                // Closing a pill run seals its highlight range.
                                // `pre` is pill-less, so only `code`/`kbd` emit.
                                if popped.mono && !popped.pre {
                                    if let Some((start, kbd)) = mono_stack.pop() {
                                        if utf16_pos > start {
                                            highlights.push(MonoHighlight {
                                                start,
                                                end: utf16_pos,
                                                kbd,
                                            });
                                        }
                                    }
                                }
                            }
                        }
                        _ => {
                            push_tracked_text(builder, &mut utf16_pos, &format!("</{}>", tag_content));
                        }
                    }
                } else {
                    match tag_name.as_str() {
                        "br" | "br/" => {
                            push_tracked_text(builder, &mut utf16_pos, "\n");
                        }
                        "sub" | "sup" => {
                            // HTML UA sheet: baseline-shifted, smaller run.
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.shift = if tag_name == "sub" { -0.33 } else { 0.33 };
                            next_state.small = true;
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        "small" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.small = true;
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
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
                        "code" | "samp" | "tt" => {
                            // Inline code: monospace + rounded pill (drawn post-layout).
                            // `samp`/`tt` are aliases for `code`.
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.mono = true;
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                            mono_stack.push((utf16_pos, false));
                        }
                        "kbd" => {
                            // Keyboard key: monospace + bold + stronger rounded pill.
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.mono = true;
                            next_state.kbd = true;
                            next_state.bold = true;
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                            mono_stack.push((utf16_pos, true));
                        }
                        "pre" => {
                            // Preformatted: monospace, full size, whitespace preserved
                            // (literal newlines/spaces flow through as-is), no pill.
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.mono = true;
                            next_state.pre = true;
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            apply_span_style(builder, base_style, font_family, &next_state);
                            state_stack.push(next_state);
                        }
                        _ => {
                            push_tracked_text(builder, &mut utf16_pos, &format!("<{}>", tag_content));
                        }
                    }
                }
            } else {
                let prefix = if is_closing { "</" } else { "<" };
                push_tracked_text(builder, &mut utf16_pos, &format!("{}{}", prefix, tag_content));
            }
        } else {
            current_slice.push(c);
        }
    }

    if !current_slice.is_empty() {
        push_tracked_text(builder, &mut utf16_pos, &current_slice);
    }

    // Unclosed `<code>`/`<kbd>` runs extend to end of text.
    while let Some((start, kbd)) = mono_stack.pop() {
        if utf16_pos > start {
            highlights.push(MonoHighlight { start, end: utf16_pos, kbd });
        }
    }

    highlights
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
    let mono_families = [
        "Noto Sans Mono",
        "monospace",
        "ui-monospace",
        "DejaVu Sans Mono",
        "Liberation Mono",
        "Noto Sans SC",
        "Noto Sans TC",
        "Noto Sans JP",
        "Noto Sans KR",
        "Noto Sans Symbols",
        "Noto Sans Symbols 2",
        "Noto Color Emoji",
        "Apple Color Emoji",
        "Segoe UI Emoji",
    ];
    let sans_families = [
        font_family,
        "DejaVu Sans",
        "Liberation Sans",
        "sans-serif",
        "Noto Color Emoji",
        "Apple Color Emoji",
        "Segoe UI Emoji",
    ];
    let mut span_style = base.clone();
    if state.mono {
        span_style.set_font_families(&mono_families);
        // Browsers render monospace runs slightly smaller; match that so
        // inline code doesn't dwarf surrounding prose. `pre` keeps full size.
        let scale = if state.kbd {
            0.85
        } else if state.pre {
            1.0
        } else {
            0.9
        };
        span_style.set_font_size(base.font_size() * scale);
    } else {
        span_style.set_font_families(&sans_families);
    }
    if state.small {
        // `<small>` and `<sub>`/`<sup>` shrink the run like the HTML UA sheet.
        span_style.set_font_size(span_style.font_size() * 0.75);
    }
    if state.shift != 0.0 {
        span_style.set_baseline_shift(state.shift);
    }
    let weight = if state.bold || state.kbd {
        Weight::BOLD
    } else {
        Weight::NORMAL
    };
    let slant = if state.italic { Slant::Italic } else { Slant::Upright };
    span_style.set_font_style(SkFontStyle::new(weight, skia_safe::font_style::Width::NORMAL, slant));

    // NOTE: `<code>`/`<kbd>` pill backgrounds are NOT set here — Skia
    // `TextStyle` backgrounds are sharp rectangles. Rounded pills are drawn
    // post-layout by `draw_mono_pills` from the ranges `build_styled_spans`
    // records. `pre` stays transparent like the browser UA stylesheet.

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_text_stroke() {
        let (w, c) = parse_text_stroke("3px black").unwrap();
        assert_eq!(w, 3.0);
        assert_eq!(c, j2v_types::values::Color::BLACK);

        let (w2, c2) = parse_text_stroke("2.5px #6366f1").unwrap();
        assert_eq!(w2, 2.5);
        assert_eq!(c2, j2v_types::values::Color::from_hex("#6366f1").unwrap());

        let (w3, c3) = parse_text_stroke("rgba(0,0,0,0.8) 4px").unwrap();
        assert_eq!(w3, 4.0);
        assert_eq!(c3.a, 0.8);
    }

    #[test]
    fn test_parse_text_shadows() {
        let shadows = parse_text_shadows("0 4px 12px rgba(0,0,0,0.9), 0 0 20px #38bdf8");
        assert_eq!(shadows.len(), 2);
        assert_eq!(shadows[0].offset_x, 0.0);
        assert_eq!(shadows[0].offset_y, 4.0);
        assert_eq!(shadows[0].blur_radius, 12.0);
        assert_eq!(shadows[0].color.a, 0.9);

        assert_eq!(shadows[1].offset_x, 0.0);
        assert_eq!(shadows[1].offset_y, 0.0);
        assert_eq!(shadows[1].blur_radius, 20.0);
        assert_eq!(shadows[1].color, j2v_types::values::Color::from_hex("#38bdf8").unwrap());
    }

    #[test]
    fn test_capitalize_words() {
        assert_eq!(capitalize_words("hello world from j2v"), "Hello World From J2v");
        assert_eq!(capitalize_words("kinetic TYPOGRAPHY"), "Kinetic Typography");
    }

    #[test]
    fn test_phase2_typography_features() {
        let font_reg = FontRegistry::new();

        // 1. Text-transform, text-shadow, tabular-nums, wavy decoration, word-spacing
        let params = TextRenderParams {
            text: "viral subtitle with $12,450 profit",
            font_family: "Google Sans",
            font_size: 32.0,
            font_weight: 800,
            text_transform: Some(j2v_types::style::TextTransform::Uppercase),
            text_shadow: Some("0 4px 12px rgba(0,0,0,0.9)"),
            font_variant_numeric: Some(j2v_types::style::FontVariantNumeric::TabularNums),
            text_decoration: Some(j2v_types::style::TextDecoration::Underline),
            text_decoration_style: Some(j2v_types::style::TextDecorationStyle::Wavy),
            text_decoration_color: Some(Color4f::new(0.99, 0.47, 0.65, 1.0)),
            text_decoration_thickness: Some(2.0),
            word_spacing: Some(8.0),
            ..Default::default()
        };

        let para = create_paragraph(&params, &font_reg, 800.0);
        assert!(para.height() > 20.0);

        // 2. Line clamp and ellipsis
        let multiline = "Line one of text that should wrap\nLine two of text that continues\nLine three that should be clamped";
        let clamp_params = TextRenderParams {
            text: multiline,
            font_family: "Google Sans",
            font_size: 20.0,
            line_clamp: Some(2),
            text_overflow: Some(j2v_types::style::TextOverflow::Ellipsis),
            ..Default::default()
        };
        let clamped_para = create_paragraph(&clamp_params, &font_reg, 300.0);
        assert!(clamped_para.line_number() <= 2);

        // 3. Balanced line wrap
        let balance_params = TextRenderParams {
            text: "This is a headline designed to test balanced wrapping and avoid orphan words",
            font_family: "Google Sans",
            font_size: 28.0,
            text_wrap: Some(j2v_types::style::TextWrap::Balance),
            ..Default::default()
        };
        let balanced_para = create_paragraph(&balance_params, &font_reg, 400.0);
        assert!(balanced_para.height() > 20.0);
    }

    #[test]
    fn test_inline_code_kbd_pre_spans() {
        let font_reg = FontRegistry::new();
        let cases = [
            "run <code>bun run j2v render</code> now",
            "press <kbd>Ctrl</kbd> + <kbd>K</kbd> now",
            "log:\n<pre>line one\nline two</pre>\ndone",
            "alias <samp>ready</samp> and <tt>mono</tt> ok",
            "nested <b>bold <code>code</code></b> end",
            "tinted <code color=\"#38bdf8\">token</code> end",
        ];
        for text in cases {
            let params = TextRenderParams {
                text,
                font_family: "Google Sans",
                font_size: 22.0,
                ..Default::default()
            };
            let (para, highlights) = create_rich_paragraph(&params, &font_reg, 600.0);
            // Must lay out without panicking and produce visible height.
            assert!(para.height() > 10.0, "no height for {text:?}");
            assert!(para.line_number() >= 1, "no lines for {text:?}");
            // Pill ranges must resolve to real laid-out boxes.
            for hl in &highlights {
                let boxes = para.get_rects_for_range(
                    hl.start..hl.end,
                    RectHeightStyle::Tight,
                    RectWidthStyle::Tight,
                );
                assert!(!boxes.is_empty(), "empty pill boxes for {text:?} {hl:?}");
            }
        }
        // `pre` newlines must survive as multiple laid-out lines.
        let pre_params = TextRenderParams {
            text: "<pre>one\ntwo\nthree</pre>",
            font_family: "Google Sans",
            font_size: 22.0,
            ..Default::default()
        };
        let (pre_para, pre_hl) = create_rich_paragraph(&pre_params, &font_reg, 600.0);
        assert!(pre_para.line_number() >= 3);
        // `pre` is pill-less.
        assert!(pre_hl.is_empty());
        // `<code>` records exactly one pill range.
        let code_params = TextRenderParams {
            text: "run <code>bun run j2v</code> now",
            font_family: "Google Sans",
            font_size: 22.0,
            ..Default::default()
        };
        let (code_para, code_hl) = create_rich_paragraph(&code_params, &font_reg, 600.0);
        assert_eq!(code_hl.len(), 1);
        assert!(!code_hl[0].kbd);
        let code_boxes = code_para.get_rects_for_range(
            code_hl[0].start..code_hl[0].end,
            RectHeightStyle::Tight,
            RectWidthStyle::Tight,
        );
        assert!(!code_boxes.is_empty());
        // `<kbd>` flags its pill.
        let kbd_params = TextRenderParams {
            text: "press <kbd>K</kbd> now",
            font_family: "Google Sans",
            font_size: 22.0,
            ..Default::default()
        };
        let (_, kbd_hl) = create_rich_paragraph(&kbd_params, &font_reg, 600.0);
        assert_eq!(kbd_hl.len(), 1);
        assert!(kbd_hl[0].kbd);
    }

    #[test]
    fn test_color_emoji_rendering() {
        use skia_safe::{surfaces, Color, Point};

        let font_reg = FontRegistry::new();
        let params = TextRenderParams {
            text: "Emoji: 🚀 🔥 💎 🏆 🌍 🇯🇵",
            font_family: "Google Sans",
            font_size: 32.0,
            ..Default::default()
        };

        let para = create_paragraph(&params, &font_reg, 500.0);
        assert!(para.height() > 20.0);
        assert!(para.max_width() > 100.0);

        let mut surface = surfaces::raster_n32_premul((400, 100)).expect("surface created");
        let canvas = surface.canvas();
        canvas.clear(Color::TRANSPARENT);
        para.paint(canvas, Point::new(10.0, 10.0));

        let mut pixels = vec![0u8; 400 * 100 * 4];
        let info = skia_safe::ImageInfo::new_n32_premul((400, 100), None);
        assert!(surface.read_pixels(&info, &mut pixels, 400 * 4, (0, 0)));

        // Verify non-zero color pixels were rasterized from the color emoji font
        let mut non_empty_pixels = 0;
        let mut chromatic_color_pixels = 0;
        for px in pixels.chunks_exact(4) {
            let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
            if a > 0 {
                non_empty_pixels += 1;
                // In full color emoji, colors have chromatic divergence (r != g or g != b)
                if r.abs_diff(g) > 10 || g.abs_diff(b) > 10 {
                    chromatic_color_pixels += 1;
                }
            }
        }
        assert!(non_empty_pixels > 50, "Emoji pixels must be drawn");
        assert!(chromatic_color_pixels > 20, "Multi-color emoji chromatic pixels must be drawn");
    }
}
