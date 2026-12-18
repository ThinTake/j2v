use skia_safe::font_style::{Slant, Weight};
use skia_safe::textlayout::{
    Paragraph, ParagraphBuilder, ParagraphStyle, PlaceholderAlignment, PlaceholderStyle, RectHeightStyle,
    RectWidthStyle, TextAlign, TextBaseline, TextStyle, TextShadow, TextDecorationStyle as SkDecorationStyle,
};
use skia_safe::{Canvas, Color4f, FontStyle as SkFontStyle, Point};
use crate::annotate::AnnotationSpec;
use crate::fonts::FontRegistry;

/// Horizontal placement of a paragraph inside a layout box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxAlignX {
    Start,
    Center,
    End,
    /// Fill the box width; `textAlign` positions lines inside it.
    Stretch,
}

/// Vertical placement of a paragraph inside a layout box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoxAlignY {
    Start,
    Center,
    End,
}

/// A content box and the alignment to use for a node's own text content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextBoxPlacement {
    pub rect: skia_safe::Rect,
    pub align_x: BoxAlignX,
    pub align_y: BoxAlignY,
}

impl TextBoxPlacement {
    pub fn top_left(rect: skia_safe::Rect) -> Self {
        Self {
            rect,
            align_x: BoxAlignX::Stretch,
            align_y: BoxAlignY::Start,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WordHighlightParams {
    pub progress: f32,
    pub highlight_color: Color4f,
    pub dim_color: Color4f,
    pub cumulative: bool,
}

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
    /// `font-stretch` as a percentage (100 = normal); `None` when unset
    /// or an unresolved `calc()`.
    pub font_stretch: Option<f32>,
    pub font_kerning: Option<j2v_types::style::FontKerning>,
    pub font_variant_caps: Option<j2v_types::style::FontVariantCaps>,
    pub font_variant_ligatures: Option<j2v_types::style::FontVariantLigatures>,
    pub font_variation_settings: Option<&'a str>,
    pub font_feature_settings: Option<&'a str>,
    /// `text-indent` resolved to px by the caller (percentages need the
    /// containing width, which only callers know).
    pub text_indent_px: Option<f32>,
    pub text_indent_hanging: bool,
    pub text_indent_each_line: bool,
    pub text_align_last: Option<j2v_types::style::TextAlignLast>,
    /// `(is_length, value)`: length already resolved to px by the caller.
    pub tab_size: Option<(bool, f32)>,
    pub text_decoration_line: Option<j2v_types::style::TextDecorationLine>,
    /// Non-`auto` underline offset resolved to px by the painter.
    pub text_underline_offset: Option<f32>,
    pub text_underline_position: Option<j2v_types::style::TextUnderlinePosition>,
    pub text_decoration_skip_ink: Option<j2v_types::style::TextDecorationSkipInk>,
    /// `-webkit-text-fill-color` override for the foreground fill paint.
    pub webkit_text_fill_color: Option<Color4f>,
    pub text_transform: Option<j2v_types::style::TextTransform>,
    pub white_space: Option<j2v_types::style::WhiteSpace>,
    pub text_wrap: Option<j2v_types::style::TextWrap>,
    pub text_overflow: Option<j2v_types::style::TextOverflow>,
    pub line_clamp: Option<usize>,
    pub baseline_shift: Option<f32>,
    pub word_break: Option<j2v_types::style::WordBreak>,
    pub overflow_wrap: Option<j2v_types::style::OverflowWrap>,
    pub word_highlight: Option<WordHighlightParams>,
    /// Node-local clock (seconds since the text node became active) driving
    /// `<mark annotate>` reveals. `None` draws annotations fully (static
    /// contexts: table cells, badges, layout measuring).
    pub annotation_clock: Option<f32>,
    /// Node-level annotation defaults (`annotate="circle"` + `annotateAt=…`
    /// attrs); marks with their own `annotate` attrs win.
    pub annotation_default: Option<AnnotationSpec>,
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
            font_stretch: None,
            font_kerning: None,
            font_variant_caps: None,
            font_variant_ligatures: None,
            font_variation_settings: None,
            font_feature_settings: None,
            text_indent_px: None,
            text_indent_hanging: false,
            text_indent_each_line: false,
            text_align_last: None,
            tab_size: None,
            text_decoration_line: None,
            text_underline_offset: None,
            text_underline_position: None,
            text_decoration_skip_ink: None,
            webkit_text_fill_color: None,
            text_transform: None,
            white_space: None,
            text_wrap: None,
            text_overflow: None,
            line_clamp: None,
            baseline_shift: None,
            word_break: None,
            overflow_wrap: None,
            word_highlight: None,
            annotation_clock: None,
            annotation_default: None,
        }
    }
}

pub fn parse_text_stroke(s: &str) -> Option<(f32, j2v_types::values::Color)> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split_whitespace().collect();
    if parts.is_empty() {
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
    // Single-token shorthands are valid: a lone color uses the CSS default
    // 1px width, while a lone width keeps the default white outline.
    let width = width.unwrap_or(1.0);
    let color = if color_str.trim().is_empty() {
        j2v_types::values::Color::WHITE
    } else {
        j2v_types::values::Color::parse(&color_str)?
    };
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

/// Rounded-pill highlight for one `<code>`/`<kbd>`/`<mark>` run, as UTF-16
/// offsets into the shaped paragraph text (`Paragraph::get_rects_for_range`
/// indexing). `annotation` is `Some` for `<mark annotate="...">` ranges and
/// is painted progressively in [`render_rich_paragraph`].
#[derive(Debug, Clone, PartialEq)]
pub struct MonoHighlight {
    pub start: usize,
    pub end: usize,
    pub kbd: bool,
    pub mark: bool,
    pub mark_color: Option<Color4f>,
    pub annotation: Option<AnnotationSpec>,
}

pub fn create_paragraph(
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    max_width: f32,
) -> Paragraph {
    create_rich_paragraph(params, font_registry, max_width)
        .paragraph
        .into_inner()
}

/// One item of a cross-node Inline Formatting Context run (Phase 9B): either
/// a styled text span lowered from an `inline` child node, or a placeholder
/// slot for an `inline-block` child node that is painted separately at the
/// rect the paragraph reserves for it. Pure data (`Send + Sync`) — the
/// `SkParagraph` built from it is never stored in the layout cache.
#[derive(Debug, Clone, PartialEq)]
pub enum InlineRunItem {
    TextSpan {
        text: String,
        font_family: String,
        font_size: f32,
        font_weight: u16,
        font_style: Option<j2v_types::style::FontStyle>,
        color: Color4f,
        background_color: Option<Color4f>,
        text_decoration: Option<j2v_types::style::TextDecoration>,
        letter_spacing: Option<f32>,
        word_spacing: Option<f32>,
        /// Baseline shift in px. Skia's paragraph engine ignores
        /// `TextStyle` baseline shift, so shifted leaf spans are slotted
        /// through baseline-aligned placeholders by `layout_bridge`
        /// (same trick as `<sub>`/`<sup>` in `build_rich_content`);
        /// wrapper/control spans keep the value for parity + hashing.
        baseline_shift: Option<f32>,
        /// HTML Phase 1 parity with standalone spans: the multi-flag
        /// `text-decoration-line` longhand wins over `text_decoration`.
        text_decoration_line: Option<j2v_types::style::TextDecorationLine>,
        /// HTML Phase 2: `text-decoration-style` (e.g. dotted for
        /// `abbr[title]`), applied like standalone spans.
        text_decoration_style: Option<j2v_types::style::TextDecorationStyle>,
        /// `-webkit-text-fill-color` fill override (hollow text with stroke).
        webkit_text_fill_color: Option<Color4f>,
        /// `font-stretch` as a percentage (100 = normal).
        font_stretch: Option<f32>,
        /// `font-variation-settings` (canonical string, e.g. `"wght" 700`).
        font_variation_settings: Option<String>,
    },
    InlineBlock {
        node_key: String,
        width: f32,
        height: f32,
        /// Distance from the placeholder top to its baseline.
        baseline_offset: f32,
    },
}

fn inline_span_families(family: &str) -> Vec<&str> {
    let mut families: Vec<&str> = family
        .split(',')
        .map(|s| s.trim().trim_matches(|c| c == '\'' || c == '"').trim())
        .filter(|s| !s.is_empty())
        .collect();
    let is_mono = families.iter().any(|f| {
        f.eq_ignore_ascii_case("monospace")
            || f.eq_ignore_ascii_case("ui-monospace")
            || f.eq_ignore_ascii_case("noto sans mono")
    });
    let fallbacks: &[&str] = if is_mono {
        &[
            "Noto Sans Mono",
            "monospace",
            "ui-monospace",
            "Google Sans",
            "sans-serif",
            "Noto Color Emoji",
            "DejaVu Sans Mono",
            "Liberation Mono",
        ]
    } else {
        &[
            "Google Sans",
            "sans-serif",
            "system-ui",
            "Noto Color Emoji",
            "DejaVu Sans",
            "Liberation Sans",
        ]
    };
    for fb in fallbacks {
        if !families.iter().any(|f| f.eq_ignore_ascii_case(fb)) {
            families.push(fb);
        }
    }
    families
}

/// Builds and lays out one shared paragraph for an IFC run. The font lock is
/// held for the whole build + layout (Invariant #3), exactly like
/// [`create_rich_paragraph`]. `max_width` non-finite means unconstrained.
pub fn create_inline_paragraph(
    items: &[InlineRunItem],
    font_registry: &FontRegistry,
    max_width: f32,
    text_align: TextAlign,
    direction: Option<j2v_types::style::Direction>,
) -> SharedParagraph {
    let _guard = crate::fonts::font_lock();

    let base_font_size = items.iter().find_map(|item| match item {
        InlineRunItem::TextSpan { font_size, .. } => Some(*font_size),
        InlineRunItem::InlineBlock { .. } => None,
    });

    let mut para_style = ParagraphStyle::new();
    para_style.set_text_align(text_align);
    para_style.set_text_direction(match direction {
        Some(j2v_types::style::Direction::Rtl) => skia_safe::textlayout::TextDirection::RTL,
        _ => skia_safe::textlayout::TextDirection::LTR,
    });
    let mut base_style = TextStyle::new();
    base_style.set_font_size(base_font_size.unwrap_or(16.0));
    base_style.set_font_families(&["Google Sans", "sans-serif"]);
    para_style.set_text_style(&base_style);

    let mut builder = ParagraphBuilder::new(&para_style, font_registry.collection.clone());
    for item in items {
        match item {
            InlineRunItem::TextSpan {
                text,
                font_family,
                font_size,
                font_weight,
                font_style,
                color,
                background_color,
                text_decoration,
                letter_spacing,
                word_spacing,
                baseline_shift: _,
                text_decoration_line,
                text_decoration_style,
                webkit_text_fill_color,
                font_stretch,
                font_variation_settings,
            } => {
                let slant = match font_style {
                    Some(j2v_types::style::FontStyle::Italic)
                    | Some(j2v_types::style::FontStyle::Oblique(_)) => Slant::Italic,
                    _ => Slant::Upright,
                };
                let mut span_style = TextStyle::new();
                span_style.set_font_size(*font_size);
                let families = inline_span_families(font_family);
                span_style.set_font_families(&families);
                let sk_width = match font_stretch {
                    Some(pct) => sk_width_from_stretch(*pct),
                    None => skia_safe::font_style::Width::NORMAL,
                };
                span_style.set_font_style(SkFontStyle::new(
                    Weight::from(*font_weight as i32),
                    sk_width,
                    slant,
                ));
                // `-webkit-text-fill-color` overrides the fill, like
                // standalone spans.
                span_style.set_color(webkit_text_fill_color.unwrap_or(*color).to_color());
                if let Some(vs) = font_variation_settings {
                    if let Some(tf) = variation_typeface(
                        &font_registry.collection,
                        &families,
                        span_style.font_style(),
                        vs,
                    ) {
                        span_style.set_typeface(tf);
                    }
                } else {
                    if let Some(tf) = weight_variation_typeface(
                        &font_registry.collection,
                        &families,
                        span_style.font_style(),
                        *font_weight,
                    ) {
                        span_style.set_typeface(tf);
                    }
                }
                if let Some(bg) = background_color {
                    let mut bg_paint = skia_safe::Paint::default();
                    bg_paint.set_color(bg.to_color());
                    span_style.set_background_paint(&bg_paint);
                }
                // `text-decoration-line` (multi-flag) wins over the legacy
                // enum. Skia draws OVERLINE at the underline position (see
                // `apply_base_decoration`); overlines skipped for IFC spans.
                if let Some(line) = text_decoration_line {
                    let mut sk_type = skia_safe::textlayout::TextDecoration::NO_DECORATION;
                    if line.has(j2v_types::style::TextDecorationLine::UNDERLINE) {
                        sk_type |= skia_safe::textlayout::TextDecoration::UNDERLINE;
                    }
                    if line.has(j2v_types::style::TextDecorationLine::LINE_THROUGH) {
                        sk_type |= skia_safe::textlayout::TextDecoration::LINE_THROUGH;
                    }
                    span_style.set_decoration_type(sk_type);
                } else {
                    match text_decoration {
                        Some(j2v_types::style::TextDecoration::Underline) => {
                            span_style.set_decoration_type(skia_safe::textlayout::TextDecoration::UNDERLINE);
                        }
                        Some(j2v_types::style::TextDecoration::LineThrough) => {
                            span_style.set_decoration_type(skia_safe::textlayout::TextDecoration::LINE_THROUGH);
                        }
                        Some(j2v_types::style::TextDecoration::None) => {
                            span_style.set_decoration_type(skia_safe::textlayout::TextDecoration::NO_DECORATION);
                        }
                        Some(j2v_types::style::TextDecoration::Overline) | None => {}
                    }
                }
                // `text-decoration-style` (Phase 2: dotted `abbr[title]`):
                // same mapping as standalone spans in `apply_base_decoration`.
                if let Some(ds) = text_decoration_style {
                    let sk_ds = match ds {
                        j2v_types::style::TextDecorationStyle::Solid => SkDecorationStyle::Solid,
                        j2v_types::style::TextDecorationStyle::Double => SkDecorationStyle::Double,
                        j2v_types::style::TextDecorationStyle::Dotted => SkDecorationStyle::Dotted,
                        j2v_types::style::TextDecorationStyle::Dashed => SkDecorationStyle::Dashed,
                        j2v_types::style::TextDecorationStyle::Wavy => SkDecorationStyle::Wavy,
                    };
                    span_style.set_decoration_style(sk_ds);
                }
                if let Some(spacing) = letter_spacing {
                    span_style.set_letter_spacing(*spacing);
                }
                if let Some(spacing) = word_spacing {
                    span_style.set_word_spacing(*spacing);
                }
                builder.push_style(&span_style);
                builder.add_text(text);
                builder.pop();
            }
            InlineRunItem::InlineBlock {
                width,
                height,
                baseline_offset,
                ..
            } => {
                let placeholder = PlaceholderStyle::new(
                    (*width).max(0.0),
                    (*height).max(0.0),
                    PlaceholderAlignment::Baseline,
                    TextBaseline::Alphabetic,
                    *baseline_offset,
                );
                builder.add_placeholder(&placeholder);
            }
        }
    }

    let mut paragraph = builder.build();
    let layout_width = if max_width.is_finite() {
        max_width.max(1.0)
    } else {
        100_000.0
    };
    paragraph.layout(layout_width);
    SharedParagraph::new(paragraph)
}

/// Resolved rects (paragraph-local) for every `InlineBlock` item, in run
/// order. `get_rects_for_placeholders` returns slots in insertion order,
/// which is run order here (only inline-blocks add placeholders).
pub fn inline_block_placeholder_rects(
    paragraph: &Paragraph,
    items: &[InlineRunItem],
) -> Vec<(String, skia_safe::Rect)> {
    let rects = paragraph.get_rects_for_placeholders();
    let mut out = Vec::new();
    let mut index = 0usize;
    for item in items {
        if let InlineRunItem::InlineBlock { node_key, .. } = item {
            if let Some(slot) = rects.get(index) {
                out.push((node_key.clone(), slot.rect));
            }
            index += 1;
        }
    }
    out
}

thread_local! {
    /// Per-render-thread IFC paragraph cache, mirroring `ParagraphCache`:
    /// shaped paragraphs stay on the thread that created them and are only
    /// ever painted under a local `Rc` clone.
    static TL_INLINE_PARAGRAPH_CACHE: std::cell::RefCell<HashMap<u64, std::rc::Rc<SharedParagraph>>> =
        std::cell::RefCell::new(HashMap::new());
}

fn hash_inline_run_key(
    node_key: &str,
    items: &[InlineRunItem],
    max_width: f32,
    text_align: TextAlign,
    direction: Option<j2v_types::style::Direction>,
    font_generation: u64,
) -> u64 {
    let mut h = FastHasher::default();
    node_key.hash(&mut h);
    font_generation.hash(&mut h);
    (text_align as u8).hash(&mut h);
    if let Some(dir) = direction {
        (dir as u8).hash(&mut h);
    }
    (max_width.round() as i32).hash(&mut h);
    for item in items {
        match item {
            InlineRunItem::TextSpan {
                text,
                font_family,
                font_size,
                font_weight,
                font_style,
                color,
                background_color,
                text_decoration,
                letter_spacing,
                word_spacing,
                baseline_shift,
                text_decoration_line,
                text_decoration_style,
                webkit_text_fill_color,
                font_stretch,
                font_variation_settings,
            } => {
                0u8.hash(&mut h);
                text.hash(&mut h);
                font_family.hash(&mut h);
                font_size.to_bits().hash(&mut h);
                font_weight.hash(&mut h);
                if let Some(fs) = font_style {
                    fs.cache_key().hash(&mut h);
                }
                color.r.to_bits().hash(&mut h);
                color.g.to_bits().hash(&mut h);
                color.b.to_bits().hash(&mut h);
                color.a.to_bits().hash(&mut h);
                if let Some(bg) = background_color {
                    bg.r.to_bits().hash(&mut h);
                    bg.g.to_bits().hash(&mut h);
                    bg.b.to_bits().hash(&mut h);
                    bg.a.to_bits().hash(&mut h);
                }
                if let Some(td) = text_decoration {
                    (*td as u8).hash(&mut h);
                }
                if let Some(v) = letter_spacing {
                    v.to_bits().hash(&mut h);
                }
                if let Some(v) = word_spacing {
                    v.to_bits().hash(&mut h);
                }
                if let Some(v) = baseline_shift {
                    v.to_bits().hash(&mut h);
                }
                if let Some(line) = text_decoration_line {
                    line.bits.hash(&mut h);
                }
                if let Some(ds) = text_decoration_style {
                    (*ds as u8).hash(&mut h);
                }
                if let Some(fill) = webkit_text_fill_color {
                    fill.r.to_bits().hash(&mut h);
                    fill.g.to_bits().hash(&mut h);
                    fill.b.to_bits().hash(&mut h);
                    fill.a.to_bits().hash(&mut h);
                }
                if let Some(v) = font_stretch {
                    v.to_bits().hash(&mut h);
                }
                if let Some(vs) = font_variation_settings {
                    vs.hash(&mut h);
                }
            }
            InlineRunItem::InlineBlock {
                node_key,
                width,
                height,
                baseline_offset,
            } => {
                1u8.hash(&mut h);
                node_key.hash(&mut h);
                width.to_bits().hash(&mut h);
                height.to_bits().hash(&mut h);
                baseline_offset.to_bits().hash(&mut h);
            }
        }
    }
    h.finish()
}

/// Paints an IFC run's paragraph at `origin`, reusing a thread-locally
/// cached shaped paragraph when the run + width are unchanged.
pub fn render_cached_inline_paragraph(
    canvas: &Canvas,
    origin: Point,
    node_key: &str,
    items: &[InlineRunItem],
    font_registry: &FontRegistry,
    max_width: f32,
    text_align: TextAlign,
    direction: Option<j2v_types::style::Direction>,
) {
    let key = hash_inline_run_key(
        node_key,
        items,
        max_width,
        text_align,
        direction,
        font_registry.generation(),
    );
    let cached = TL_INLINE_PARAGRAPH_CACHE.with(|cell| {
        cell.borrow().get(&key).cloned()
    });
    let paragraph = match cached {
        Some(p) => p,
        None => {
            let created = std::rc::Rc::new(create_inline_paragraph(
                items,
                font_registry,
                max_width,
                text_align,
                direction,
            ));
            TL_INLINE_PARAGRAPH_CACHE.with(|cell| {
                let mut store = cell.borrow_mut();
                if store.len() >= 1024 {
                    store.clear();
                }
                store.insert(key, created.clone());
            });
            created
        }
    };
    paragraph.paint(canvas, origin);
}

/// A shaped paragraph that may be moved between render threads.
///
/// skia-safe deliberately does not mark `Paragraph` as `Send`/`Sync`. A
/// laid-out paragraph is immutable and is only drawn while the paragraph
/// cache lock is held, so handing it between threads is safe: the lock
/// guarantees that only one thread touches a cached paragraph at a time.
pub struct SharedParagraph(Paragraph);

// SAFETY: see the type-level documentation above. The paragraph is only
// accessed while the paragraph-cache lock is held, so it is never used by
// two threads at the same time.
unsafe impl Send for SharedParagraph {}

impl SharedParagraph {
    pub fn new(paragraph: Paragraph) -> Self {
        SharedParagraph(paragraph)
    }

    pub fn into_inner(self) -> Paragraph {
        self.0
    }
}

impl std::ops::Deref for SharedParagraph {
    type Target = Paragraph;
    fn deref(&self) -> &Paragraph {
        &self.0
    }
}

/// A shaped paragraph plus its `<sub>`/`<sup>` run paragraphs.
///
/// Skia's paragraph engine ignores `TextStyle::baseline_shift` (verified:
/// ±200 has zero effect on laid-out rects), so shifted runs cannot live in
/// the main paragraph. Each run of shifted text is instead shaped as its own
/// single-line paragraph and slotted into the base paragraph through a
/// baseline-aligned placeholder; at paint time the run is drawn at the
/// placeholder's position. Line breaking, BiDi order and alignment all come
/// from the base paragraph, so wrapping and mixed-direction text behave.
pub struct RichParagraph {
    pub paragraph: SharedParagraph,
    pub mono_highlights: Vec<MonoHighlight>,
    pub pill_font_size: f32,
    pub runs: Vec<ShiftedRun>,
    pub overline: Option<OverlineSpec>,
    /// Manually drawn underline for non-default offset/position.
    pub underline: Option<OverlineSpec>,
}

/// One `<sub>`/`<sup>` run: its own shaped paragraph plus the placeholder
/// slot it occupies in the base paragraph's text.
pub struct ShiftedRun {
    pub paragraph: SharedParagraph,
    pub highlights: Vec<MonoHighlight>,
    pub font_size: f32,
    /// UTF-16 offset of the placeholder char in the base paragraph text.
    pub placeholder_start: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OverlineSpec {
    pub color: Color4f,
    /// Thickness multiplier, same units as `textDecorationThickness`.
    pub thickness: f32,
    pub font_size: f32,
    /// Extra downward shift for manual underlines (px).
    pub offset_y: f32,
}

/// Skia draws OVERLINE at the underline position (verified pixel-level), so
/// overlines are masked out of the Skia decoration and drawn manually per
/// line in [`render_rich_paragraph`]. Returns the manual overline and
/// underline specs (an underline becomes manual when a non-default
/// `text-underline-offset`/`-position: under` shifts it).
/// shortcut: `text-decoration-skip-ink` has no Skia binding in skia-safe
/// 0.153, so ink-skipping keeps Skia's default behavior for `auto`/`all`
/// and is not honored for `none`; upgrade when the binding gains it.
fn apply_base_decoration(
    base_text_style: &mut TextStyle,
    params: &TextRenderParams<'_>,
) -> (Option<OverlineSpec>, Option<OverlineSpec>) {
    use j2v_types::style::TextDecorationLine;
    // Effective lines: the multi-flag longhand wins over the legacy enum.
    let (mut want_underline, want_overline, want_through) =
        if let Some(line) = params.text_decoration_line {
            (
                line.has(TextDecorationLine::UNDERLINE),
                line.has(TextDecorationLine::OVERLINE),
                line.has(TextDecorationLine::LINE_THROUGH),
            )
        } else {
            match params.text_decoration {
                Some(j2v_types::style::TextDecoration::Underline) => (true, false, false),
                Some(j2v_types::style::TextDecoration::Overline) => (false, true, false),
                Some(j2v_types::style::TextDecoration::LineThrough) => (false, false, true),
                _ => (false, false, false),
            }
        };
    let underline_manual = want_underline
        && (params.text_underline_offset.is_some()
            || matches!(
                params.text_underline_position,
                Some(p) if p.vertical == 2
            ));
    if underline_manual {
        want_underline = false;
    }
    let mut sk_type = skia_safe::textlayout::TextDecoration::NO_DECORATION;
    if want_underline {
        sk_type |= skia_safe::textlayout::TextDecoration::UNDERLINE;
    }
    if want_through {
        sk_type |= skia_safe::textlayout::TextDecoration::LINE_THROUGH;
    }
    // Overline is deliberately NOT set on the Skia style (mispositioned).
    if params.text_decoration_line.is_some() || params.text_decoration.is_some() {
        base_text_style.set_decoration_type(sk_type);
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

    let dec_color = params
        .text_decoration_color
        .unwrap_or(params.webkit_text_fill_color.unwrap_or(params.color));
    let overline = if want_overline {
        Some(OverlineSpec {
            color: dec_color,
            thickness: params.text_decoration_thickness.unwrap_or(1.0),
            font_size: params.font_size,
            offset_y: 0.0,
        })
    } else {
        None
    };
    let underline = if underline_manual {
        let mut offset_y = params.text_underline_offset.unwrap_or(0.0);
        if matches!(params.text_underline_position, Some(p) if p.vertical == 2) {
            offset_y += params.font_size * 0.12;
        }
        Some(OverlineSpec {
            color: dec_color,
            thickness: params.text_decoration_thickness.unwrap_or(1.0),
            font_size: params.font_size,
            offset_y,
        })
    } else {
        None
    };
    (overline, underline)
}

/// Injects invisible break opportunities (`\u{200B}`) for `word-break: break-all` or
/// `overflow-wrap: break-word` / `anywhere` so HarfBuzz/SkParagraph wraps long tokens cleanly.
pub fn apply_word_break_strategy(
    text: &str,
    word_break: Option<j2v_types::style::WordBreak>,
    overflow_wrap: Option<j2v_types::style::OverflowWrap>,
) -> String {
    let break_all = matches!(word_break, Some(j2v_types::style::WordBreak::BreakAll));
    let break_unbreakable = break_all
        || matches!(word_break, Some(j2v_types::style::WordBreak::BreakWord))
        || matches!(overflow_wrap, Some(j2v_types::style::OverflowWrap::BreakWord) | Some(j2v_types::style::OverflowWrap::Anywhere));

    if !break_unbreakable {
        return text.to_string();
    }

    let mut result = String::with_capacity(text.len() * 2);
    let mut inside_tag = false;
    let mut current_word_len = 0;

    for ch in text.chars() {
        if ch == '<' {
            inside_tag = true;
            current_word_len = 0;
            result.push(ch);
            continue;
        } else if ch == '>' && inside_tag {
            inside_tag = false;
            current_word_len = 0;
            result.push(ch);
            continue;
        }

        if inside_tag {
            result.push(ch);
            continue;
        }

        if ch.is_whitespace() {
            current_word_len = 0;
            result.push(ch);
        } else {
            current_word_len += 1;
            if break_all {
                if current_word_len > 1 {
                    result.push('\u{200B}');
                }
            } else if break_unbreakable && current_word_len > 12 {
                result.push('\u{200B}');
                current_word_len = 0;
            }
            result.push(ch);
        }
    }

    result
}

/// Maps a `font-stretch` percentage to the nearest Skia width face.
fn sk_width_from_stretch(pct: f32) -> skia_safe::font_style::Width {
    use skia_safe::font_style::Width;
    // Keyword percentages in Skia width order (ultra-condensed..ultra-expanded).
    let keywords = [50.0f32, 62.5, 75.0, 87.5, 100.0, 112.5, 125.0, 150.0, 200.0];
    let faces = [
        Width::ULTRA_CONDENSED,
        Width::EXTRA_CONDENSED,
        Width::CONDENSED,
        Width::SEMI_CONDENSED,
        Width::NORMAL,
        Width::SEMI_EXPANDED,
        Width::EXPANDED,
        Width::EXTRA_EXPANDED,
        Width::ULTRA_EXPANDED,
    ];
    let mut best = 4usize;
    let mut best_dist = f32::INFINITY;
    for (i, kw) in keywords.iter().enumerate() {
        let d = (pct - *kw).abs();
        if d < best_dist {
            best_dist = d;
            best = i;
        }
    }
    faces[best]
}

/// Parses numeric axes out of a canonical `font-variation-settings` string
/// (`"wght" 700, "wdth" 110`). Non-numeric (`calc()`/…) values are skipped.
pub fn parse_variation_axes(s: &str) -> Vec<(String, f32)> {
    let mut out: Vec<(String, f32)> = Vec::new();
    let mut rest = s.trim();
    while !rest.is_empty() {
        if rest.eq_ignore_ascii_case("normal") {
            break;
        }
        let quote = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => q,
            _ => break,
        };
        let Some(end) = rest[1..].find(quote) else {
            break;
        };
        let tag = &rest[1..1 + end];
        let after = rest[1 + end + 1..].trim();
        // Value runs to the next top-level comma.
        let value_end = after.find(',').unwrap_or(after.len());
        let value_str = after[..value_end].trim();
        if tag.len() == 4 {
            if let Ok(v) = value_str.parse::<f32>() {
                if v.is_finite() {
                    // Last duplicate wins (canonicalization already deduped).
                    if let Some(slot) = out.iter_mut().find(|(t, _)| t == tag) {
                        slot.1 = v;
                    } else {
                        out.push((tag.to_string(), v));
                    }
                }
            }
        }
        rest = after[value_end..].trim_start_matches(',').trim();
    }
    out
}

thread_local! {
    /// Cloned variable-font typefaces keyed by (families, style, axes), so
    /// `clone_with_arguments` runs once per distinct setting, never per frame.
    static VARIATION_TYPEFACE_CACHE: std::cell::RefCell<
        HashMap<(String, i32, i32, i32, String), skia_safe::Typeface>,
    > = std::cell::RefCell::new(HashMap::new());
}

/// Resolves (and caches) a variation-cloned typeface for `axes`. MUST be
/// called under `fonts::font_lock()` (the paragraph build already holds it).
fn variation_typeface(
    collection: &skia_safe::textlayout::FontCollection,
    families: &[&str],
    style: SkFontStyle,
    settings: &str,
) -> Option<skia_safe::Typeface> {
    let axes = parse_variation_axes(settings);
    if axes.is_empty() {
        return None;
    }
    let axes_key = axes
        .iter()
        .map(|(t, v)| format!("{t}={}", v.to_bits()))
        .collect::<Vec<String>>()
        .join(",");
    let key = (
        families.join(","),
        *style.weight(),
        *style.width(),
        style.slant() as i32,
        axes_key,
    );
    if let Some(tf) = VARIATION_TYPEFACE_CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Some(tf);
    }
    let mut coll = collection.clone();
    let matched = coll.find_typefaces(families, style).into_iter().next()?;
    let coords: Vec<skia_safe::font_arguments::variation_position::Coordinate> = axes
        .iter()
        .filter_map(|(tag, v)| {
            let b = tag.as_bytes();
            if b.len() != 4 {
                return None;
            }
            Some(skia_safe::font_arguments::variation_position::Coordinate {
                axis: skia_safe::FourByteTag::from_chars(
                    b[0] as char,
                    b[1] as char,
                    b[2] as char,
                    b[3] as char,
                ),
                value: *v,
            })
        })
        .collect();
    if coords.is_empty() {
        return None;
    }
    let args = skia_safe::FontArguments::new()
        .set_variation_design_position(skia_safe::font_arguments::VariationPosition {
            coordinates: &coords,
        });
    let cloned = matched.clone_with_arguments(&args)?;
    VARIATION_TYPEFACE_CACHE.with(|c| {
        let mut store = c.borrow_mut();
        if store.len() >= 256 {
            store.clear();
        }
        store.insert(key, cloned.clone());
    });
    Some(cloned)
}

thread_local! {
    /// Collections serving one variation-cloned typeface by family name,
    /// keyed by (family, axes).
    /// shortcut: only the cloned family plus system fonts resolve in these
    /// collections; upgrade to a full provider copy if variation headlines
    /// need bundled emoji/CJK fallbacks.
    static VARIATION_COLLECTION_CACHE: std::cell::RefCell<
        std::collections::HashMap<String, skia_safe::textlayout::FontCollection>,
    > = std::cell::RefCell::new(std::collections::HashMap::new());
}

/// Falls back to cloning a variable typeface along the `wght` axis when the
/// font collection returned a mismatched weight (e.g. a variable TTF registered
/// only as its default 400 instance). MUST be called under `fonts::font_lock()`.
fn weight_variation_typeface(
    collection: &skia_safe::textlayout::FontCollection,
    families: &[&str],
    style: SkFontStyle,
    target_weight: u16,
) -> Option<skia_safe::Typeface> {
    let mut coll = collection.clone();
    let matched = coll.find_typefaces(families, style).into_iter().next()?;
    if (*matched.font_style().weight() - target_weight as i32).abs() < 50 {
        return None;
    }
    if !crate::fonts::typeface_has_wght_axis(&matched) {
        return None;
    }
    let key = (
        families.join(","),
        *style.weight(),
        *style.width(),
        style.slant() as i32,
        format!("id={:?};wght={target_weight}", matched.unique_id()),
    );
    if let Some(tf) = VARIATION_TYPEFACE_CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Some(tf);
    }
    let coords = [skia_safe::font_arguments::variation_position::Coordinate {
        axis: skia_safe::FourByteTag::from_chars('w', 'g', 'h', 't'),
        value: target_weight as f32,
    }];
    let args = skia_safe::FontArguments::new()
        .set_variation_design_position(skia_safe::font_arguments::VariationPosition {
            coordinates: &coords,
        });
    let cloned = matched.clone_with_arguments(&args)?;
    if *cloned.font_style().weight() == *matched.font_style().weight() {
        return None;
    }
    VARIATION_TYPEFACE_CACHE.with(|c| {
        let mut store = c.borrow_mut();
        if store.len() >= 256 {
            store.clear();
        }
        store.insert(key, cloned.clone());
    });
    Some(cloned)
}

/// Builds (and caches) a collection whose family matching returns the
/// variation clone `tf` ahead of the registry's custom, bundled, and system
/// fallback fonts. MUST be called under `fonts::font_lock()`.
fn variation_collection(
    tf: &skia_safe::Typeface,
    families: &[&str],
    axes_key: &str,
    font_registry: &FontRegistry,
) -> skia_safe::textlayout::FontCollection {
    let primary = families.first().copied().unwrap_or("");
    let (reg_id, reg_gen) = font_registry.identity_key();
    let key = format!(
        "{:?}|{}|{primary}|{axes_key}|{reg_id}|{reg_gen}",
        tf.unique_id(),
        tf.family_name()
    );
    VARIATION_COLLECTION_CACHE.with(|c| {
        if let Some(coll) = c.borrow().get(&key) {
            return coll.clone();
        }
        let family = tf.family_name();
        let mut provider = skia_safe::textlayout::TypefaceFontProvider::new();
        provider.register_typeface(tf.clone(), Some(family.as_str()));
        if !primary.is_empty() && !primary.eq_ignore_ascii_case(family.as_str()) {
            provider.register_typeface(tf.clone(), Some(primary));
        }
        let mut coll = skia_safe::textlayout::FontCollection::new();
        // SkParagraph searches dynamic -> asset -> test -> default:
        // 1. dynamic: the variation-instantiated typeface `tf`
        // 2. asset:   project/custom registered fonts
        // 3. test:    bundled asset fonts (Emoji, Devanagari, CJK, etc.)
        // 4. default: OS system font manager
        coll.set_dynamic_font_manager(Some(provider.into()));
        coll.set_asset_font_manager(Some(font_registry.font_provider.clone().into()));
        if let Some(ref bundled) = font_registry.bundled_provider {
            coll.set_test_font_manager(Some(bundled.clone().into()));
        }
        coll.set_default_font_manager(skia_safe::FontMgr::default(), Some("Google Sans"));
        let mut store = c.borrow_mut();
        if store.len() >= 64 {
            store.clear();
        }
        store.insert(key, coll.clone());
        coll
    })
}

/// Expands `\t` characters to `tab_size` spaces (number = space count,
/// length = width in space-width units). True tab stops are approximated
/// with a fixed count (see `create_rich_paragraph` shortcut note).
pub fn expand_tabs(text: &str, tab_size: Option<(bool, f32)>, font_size: f32) -> String {
    if !text.contains('\t') {
        return text.to_string();
    }
    let spaces = match tab_size {
        Some((false, n)) => {
            if n.is_finite() {
                n.round().clamp(0.0, 64.0) as usize
            } else {
                8
            }
        }
        Some((true, px)) => {
            (px / (font_size.max(1.0) * 0.5)).round().clamp(0.0, 64.0) as usize
        }
        None => 8,
    };
    let filler: String = " ".repeat(spaces);
    text.replace('\t', &filler)
}

/// Applies `text-indent` (already resolved to px) as leading spaces
/// (first line, plus every line when `each_line` is set). `hanging`
/// indents trailing lines instead, which a prefix cannot express, so it
/// is skipped here.
pub fn apply_text_indent(
    text: &str,
    indent_px: Option<f32>,
    hanging: bool,
    each_line: bool,
    font_size: f32,
) -> String {
    let Some(px) = indent_px else {
        return text.to_string();
    };
    if hanging || !px.is_finite() || px <= 0.0 {
        return text.to_string();
    }
    let count = (px / (font_size.max(1.0) * 0.5)).round().clamp(0.0, 64.0) as usize;
    if count == 0 {
        return text.to_string();
    }
    let prefix: String = " ".repeat(count);
    if each_line {
        let mut out = prefix.clone();
        out.push_str(&text.replace('\n', &format!("\n{prefix}")));
        out
    } else {
        format!("{prefix}{text}")
    }
}

pub fn create_rich_paragraph(
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    max_width: f32,
) -> RichParagraph {
    // Serialise access to Skia's font system (see `fonts::font_lock`).
    let _guard = crate::fonts::font_lock();
    let mut para_style = ParagraphStyle::new();
    // When `nowrap` forces an unconstrained layout width, the paragraph must
    // shape left-aligned: centering/right inside a 100_000px layout puts the
    // ink thousands of pixels off-screen (it paints "nowhere"). Box-level
    // alignment still works — `text_box_origin` centers `longest_line`
    // inside the real box downstream. Explicit `\n` breaks are exempt so
    // multi-line pre-blocks keep their alignment.
    let force_unwrapped = (matches!(
        params.white_space,
        Some(j2v_types::style::WhiteSpace::Nowrap)
    ) || matches!(params.text_wrap, Some(j2v_types::style::TextWrap::Nowrap)))
        && !params.text.contains('\n');
    if force_unwrapped {
        para_style.set_text_align(skia_safe::textlayout::TextAlign::Left);
    } else {
        para_style.set_text_align(params.text_align);
    }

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

    // Skia typefaces expose only upright/italic slant; any nonzero oblique
    // angle selects the italic face (angle magnitude has no Skia equivalent).
    let slant = match params.font_style {
        Some(j2v_types::style::FontStyle::Italic)
        | Some(j2v_types::style::FontStyle::Oblique(_)) => Slant::Italic,
        _ => Slant::Upright,
    };

    let parsed_families: Vec<&str> = params
        .font_family
        .split(',')
        .map(|s| s.trim().trim_matches(|c| c == '\'' || c == '"').trim())
        .filter(|s| !s.is_empty())
        .collect();

    let is_mono = parsed_families.iter().any(|f| {
        f.eq_ignore_ascii_case("monospace")
            || f.eq_ignore_ascii_case("ui-monospace")
            || f.eq_ignore_ascii_case("noto sans mono")
    });

    let mut families: Vec<&str> = Vec::new();
    for fam in &parsed_families {
        families.push(*fam);
    }
    if is_mono {
        families.extend_from_slice(&[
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
        ]);
    } else {
        families.extend_from_slice(&[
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
        ]);
    }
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
    } else if let Some(fill) = params.webkit_text_fill_color {
        // `-webkit-text-fill-color` overrides the fill paint (hollow text
        // when combined with a stroke pass, whose paint branch above wins
        // for the outline pass).
        base_text_style.set_color(fill.to_color());
    } else {
        base_text_style.set_color(params.color.to_color());
    }
    base_text_style.set_font_families(&families);
    let sk_width = match params.font_stretch {
        Some(pct) => sk_width_from_stretch(pct),
        None => skia_safe::font_style::Width::NORMAL,
    };
    base_text_style.set_font_style(SkFontStyle::new(
        Weight::from(params.font_weight as i32),
        sk_width,
        slant,
    ));

    // Variable-font axes: swap in a cached cloned typeface (the caller
    // holds `font_lock` for the whole build, per Invariant #3).
    let mut variation_coll: Option<skia_safe::textlayout::FontCollection> = None;
    if let Some(vs) = params.font_variation_settings {
        if let Some(tf) = variation_typeface(
            &font_registry.collection,
            &families,
            base_text_style.font_style(),
            vs,
        ) {
            base_text_style.set_typeface(tf.clone());
            variation_coll = Some(variation_collection(&tf, &families, vs, font_registry));
        }
    } else {
        if let Some(tf) = weight_variation_typeface(
            &font_registry.collection,
            &families,
            base_text_style.font_style(),
            params.font_weight,
        ) {
            base_text_style.set_typeface(tf.clone());
            let w_key = format!("wght={}", params.font_weight);
            variation_coll = Some(variation_collection(&tf, &families, &w_key, font_registry));
        }
    }

    let (overline, underline) = apply_base_decoration(&mut base_text_style, params);

    if let Some(spacing) = params.letter_spacing {
        base_text_style.set_letter_spacing(spacing);
    }
    if let Some(ws) = params.word_spacing {
        base_text_style.set_word_spacing(ws);
    }
    if let Some(_bs) = params.baseline_shift {
        // Whole-node shift is paint-time (see `render_cached_paragraph_or_create`):
        // Skia ignores `TextStyle` baseline shift, so setting it here would be
        // a silent no-op. Deliberately left off the base style.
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

    // Font variant numeric: forward every active axis tag.
    if let Some(fvn) = params.font_variant_numeric {
        for tag in fvn.tags() {
            base_text_style.add_font_feature(tag, 1);
        }
    }

    // Kerning + variant caps/ligatures map to OpenType feature tags.
    match params.font_kerning {
        Some(j2v_types::style::FontKerning::None) => {
            base_text_style.add_font_feature("kern", 0);
        }
        Some(_) => {
            base_text_style.add_font_feature("kern", 1);
        }
        None => {}
    }
    if let Some(tag) = params.font_variant_caps.and_then(|c| c.tag()) {
        base_text_style.add_font_feature(tag, 1);
    }
    if let Some(lig) = params.font_variant_ligatures {
        for (tag, val) in lig.tags() {
            base_text_style.add_font_feature(tag, val);
        }
    }

    // OpenType font feature settings
    if let Some(ffs) = params.font_feature_settings {
        apply_font_feature_settings(&mut base_text_style, ffs);
    }

    para_style.set_text_style(&base_text_style);

    // Apply text-transform (uppercase, lowercase, capitalize)
    let transformed_raw = match params.text_transform {
        Some(
            j2v_types::style::TextTransform::Uppercase
            | j2v_types::style::TextTransform::UppercaseFullWidth
            | j2v_types::style::TextTransform::UppercaseFullSizeKana
            | j2v_types::style::TextTransform::UppercaseFullWidthFullSizeKana,
        ) => params.text.to_uppercase(),
        Some(
            j2v_types::style::TextTransform::Lowercase
            | j2v_types::style::TextTransform::LowercaseFullWidth
            | j2v_types::style::TextTransform::LowercaseFullSizeKana
            | j2v_types::style::TextTransform::LowercaseFullWidthFullSizeKana,
        ) => params.text.to_lowercase(),
        Some(
            j2v_types::style::TextTransform::Capitalize
            | j2v_types::style::TextTransform::CapitalizeFullWidth
            | j2v_types::style::TextTransform::CapitalizeFullSizeKana
            | j2v_types::style::TextTransform::CapitalizeFullWidthFullSizeKana,
        ) => capitalize_words(params.text),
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

    // Phase 6 text layout: expand tabs to `tab-size`, then apply the
    // first-line `text-indent` as leading space (hanging indents are not
    // expressible as a prefix; they keep the indent in the cache key).
    // shortcut: true tab stops / hanging first-line suppression need
    // paragraph-level support Skia lacks; upgrade if it gains indent APIs.
    let text_to_format = expand_tabs(&text_to_format, params.tab_size, params.font_size);
    let text_to_format = apply_text_indent(
        &text_to_format,
        params.text_indent_px,
        params.text_indent_hanging,
        params.text_indent_each_line,
        params.font_size,
    );

    let text_with_breaks = apply_word_break_strategy(&text_to_format, params.word_break, params.overflow_wrap);
    let raw_segments = parse_segments_with_default(&text_with_breaks, params.annotation_default.as_ref());
    let segments = if let Some(ref wh) = params.word_highlight {
        apply_word_highlights(&raw_segments, wh, params.color)
    } else {
        raw_segments
    };
    // SkParagraph re-matches typefaces through the builder's collection, so
    // variation axes take effect via `variation_coll`, not the TextStyle.
    let variation_registry;
    let effective_registry = match &variation_coll {
        Some(coll) => {
            variation_registry = font_registry.with_collection(coll.clone());
            &variation_registry
        }
        None => font_registry,
    };
    let mut builder =
        ParagraphBuilder::new(&para_style, effective_registry.collection.clone());
    let (mono_highlights, runs) = build_rich_content(
        &mut builder,
        &base_text_style,
        params.font_family,
        effective_registry,
        &para_style,
        &segments,
    );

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

    // `text-align-last`: Skia aligns whole paragraphs, so a differing
    // last-line alignment can only be honored exactly for single-line
    // paragraphs (the common caption case) via a one-time relayout.
    if let Some(last) = params.text_align_last {
        use j2v_types::style::TextAlignLast;
        if last != TextAlignLast::Auto && paragraph.line_number() == 1 {
            let is_rtl = matches!(
                params.direction,
                Some(j2v_types::style::Direction::Rtl)
            );
            let last_align = match last {
                TextAlignLast::Start => {
                    if is_rtl {
                        skia_safe::textlayout::TextAlign::Right
                    } else {
                        skia_safe::textlayout::TextAlign::Left
                    }
                }
                TextAlignLast::End => {
                    if is_rtl {
                        skia_safe::textlayout::TextAlign::Left
                    } else {
                        skia_safe::textlayout::TextAlign::Right
                    }
                }
                TextAlignLast::Left => skia_safe::textlayout::TextAlign::Left,
                TextAlignLast::Right => skia_safe::textlayout::TextAlign::Right,
                TextAlignLast::Center => skia_safe::textlayout::TextAlign::Center,
                TextAlignLast::Justify => skia_safe::textlayout::TextAlign::Justify,
                TextAlignLast::MatchParent | TextAlignLast::Auto => para_style.text_align(),
            };
            if last_align != para_style.text_align() {
                let mut para_style2 = para_style.clone();
                para_style2.set_text_align(last_align);
                let mut builder2 =
                    ParagraphBuilder::new(&para_style2, font_registry.collection.clone());
                let _ = build_rich_content(
                    &mut builder2,
                    &base_text_style,
                    params.font_family,
                    font_registry,
                    &para_style2,
                    &segments,
                );
                paragraph = builder2.build();
                paragraph.layout(layout_width);
            }
        }
    }

    RichParagraph {
        paragraph: SharedParagraph::new(paragraph),
        mono_highlights,
        pill_font_size: params.font_size,
        runs,
        overline,
        underline,
    }
}

pub fn render_text_paragraph(
    canvas: &Canvas,
    paragraph: &Paragraph,
    origin: Point,
) {
    paragraph.paint(canvas, origin);
}

/// Paint context for `<mark annotate>` reveals. `clock` is the node-local time
/// in seconds; `None` draws every annotation fully (static contexts). The
/// node-level `default` applies to marks without their own `annotate` attrs;
/// `text_color` resolves stroke `currentColor`.
#[derive(Debug, Clone)]
pub struct AnnotationPaintCtx {
    pub clock: Option<f32>,
    pub default: Option<AnnotationSpec>,
    pub text_color: Color4f,
}

/// Paints rounded slate pills behind `<code>`/`<kbd>` runs, animated
/// hand-drawn annotations behind `<mark annotate>` runs, then the text.
/// `font_size` is the paragraph base size — pill padding and corner radius
/// scale from it so pills stay proportional at any text size.
///
/// Shifted (`<sub>`/`<sup>`) runs are painted at their placeholder slots
/// after the base paragraph, each with its own pills.
pub fn render_rich_paragraph(
    canvas: &Canvas,
    paragraph: &Paragraph,
    highlights: &[MonoHighlight],
    runs: &[ShiftedRun],
    overline: Option<OverlineSpec>,
    underline: Option<OverlineSpec>,
    origin: Point,
    font_size: f32,
    annotation: Option<&AnnotationPaintCtx>,
) {
    draw_mono_pills(canvas, paragraph, highlights, origin, font_size, annotation);
    paragraph.paint(canvas, origin);
    draw_manual_overline(canvas, paragraph, overline, origin);
    draw_manual_underline(canvas, paragraph, underline, origin);
    for run in runs {
        let boxes = paragraph.get_rects_for_range(
            run.placeholder_start..run.placeholder_start + 1,
            RectHeightStyle::Tight,
            RectWidthStyle::Tight,
        );
        let Some(slot) = boxes.first() else { continue };
        let run_origin = Point::new(origin.x + slot.rect.left(), origin.y + slot.rect.top());
        draw_mono_pills(
            canvas,
            &run.paragraph,
            &run.highlights,
            run_origin,
            run.font_size,
            annotation,
        );
        run.paragraph.paint(canvas, run_origin);
    }
}

/// Draws a style-level overline as one rule per laid-out line, spanning the
/// line's ink from its leftmost to rightmost box, just above the tallest
/// ascender. (Skia misplaces OVERLINE at the underline position, so the
/// Skia decoration is masked off and this takes its place.)
fn draw_manual_overline(
    canvas: &Canvas,
    paragraph: &Paragraph,
    overline: Option<OverlineSpec>,
    origin: Point,
) {
    let Some(spec) = overline else { return };
    if paragraph.line_number() == 0 {
        return;
    }
    // Match Skia's default underline weight: ~1/14 em at multiplier 1.
    let thickness = (spec.thickness * spec.font_size / 14.0).max(1.0);
    let mut paint = skia_safe::Paint::default();
    paint.set_style(skia_safe::PaintStyle::Fill);
    paint.set_color(spec.color.to_color());
    paint.set_anti_alias(true);
    for line in paragraph.get_line_metrics() {
        let start = line.start_index;
        let end = line.end_index.max(start + 1);
        let boxes = paragraph.get_rects_for_range(
            start..end,
            RectHeightStyle::Tight,
            RectWidthStyle::Tight,
        );
        if boxes.is_empty() {
            continue;
        }
        let (mut left, mut top, mut right) =
            (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY);
        for tb in &boxes {
            let r = tb.rect;
            if r.width() <= 0.0 || r.height() <= 0.0 {
                continue;
            }
            left = left.min(r.left());
            top = top.min(r.top());
            right = right.max(r.right());
        }
        if !matches!(left.partial_cmp(&right), Some(std::cmp::Ordering::Less))
            || !top.is_finite()
        {
            continue;
        }
        canvas.draw_rect(
            skia_safe::Rect::from_xywh(
                origin.x + left,
                origin.y + top - thickness - 2.0,
                right - left,
                thickness,
            ),
            &paint,
        );
    }
}

/// Draws a manually positioned underline (non-default
/// `text-underline-offset`/`-position`) per laid-out line, below the ink.
fn draw_manual_underline(
    canvas: &Canvas,
    paragraph: &Paragraph,
    underline: Option<OverlineSpec>,
    origin: Point,
) {
    let Some(spec) = underline else { return };
    if paragraph.line_number() == 0 {
        return;
    }
    let thickness = (spec.thickness * spec.font_size / 14.0).max(1.0);
    let mut paint = skia_safe::Paint::default();
    paint.set_style(skia_safe::PaintStyle::Fill);
    paint.set_color(spec.color.to_color());
    paint.set_anti_alias(true);
    for line in paragraph.get_line_metrics() {
        let start = line.start_index;
        let end = line.end_index.max(start + 1);
        let boxes = paragraph.get_rects_for_range(
            start..end,
            RectHeightStyle::Tight,
            RectWidthStyle::Tight,
        );
        let (mut left, mut bottom, mut right) =
            (f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for tb in &boxes {
            let r = tb.rect;
            if r.width() <= 0.0 || r.height() <= 0.0 {
                continue;
            }
            left = left.min(r.left());
            bottom = bottom.max(r.bottom());
            right = right.max(r.right());
        }
        if !matches!(left.partial_cmp(&right), Some(std::cmp::Ordering::Less))
            || !bottom.is_finite()
        {
            continue;
        }
        canvas.draw_rect(
            skia_safe::Rect::from_xywh(
                origin.x + left,
                origin.y + bottom + spec.offset_y,
                right - left,
                thickness,
            ),
            &paint,
        );
    }
}

fn draw_mono_pills(
    canvas: &Canvas,
    paragraph: &Paragraph,
    highlights: &[MonoHighlight],
    origin: Point,
    font_size: f32,
    annotation: Option<&AnnotationPaintCtx>,
) {
    if highlights.is_empty() {
        return;
    }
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
        // Animated annotation: node-level default fills in when the mark has
        // no own `annotate` attrs. A disabled spec (`annotate="none"`) keeps
        // the static pill and blocks the node default. Progress comes from
        // the node-local clock; without a clock (static contexts) the mark
        // draws fully. `p <= 0` draws nothing — the reveal hasn't started.
        let spec = match hl.annotation.clone() {
            Some(s) if !s.enabled => None,
            Some(s) => Some(s),
            None => annotation.and_then(|a| a.default.clone()).filter(|s| s.enabled),
        };
        if hl.mark && spec.is_some() {
            let spec = spec.unwrap_or_default();
            let abs_boxes: Vec<skia_safe::Rect> = boxes
                .iter()
                .map(|tb| {
                    skia_safe::Rect::from_ltrb(
                        tb.rect.left() + origin.x,
                        tb.rect.top() + origin.y,
                        tb.rect.right() + origin.x,
                        tb.rect.bottom() + origin.y,
                    )
                })
                .collect();
            let clock = annotation.and_then(|a| a.clock);
            let p = match clock {
                Some(t) => crate::annotate::eased_annotation_progress(&spec, t),
                None => 1.0,
            };
            if p > 0.0 {
                let pill = hl
                    .mark_color
                    .unwrap_or_else(|| Color4f::new(0.996, 0.941, 0.541, 0.95));
                let text_color = annotation
                    .map(|a| a.text_color)
                    .unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
                crate::annotate::paint_annotation(
                    canvas, &abs_boxes, &spec, p, font_size, pill, text_color,
                );
            }
            continue;
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_anti_alias(true);
        if hl.mark {
            let col = hl.mark_color.unwrap_or_else(|| Color4f::new(0.996, 0.941, 0.541, 0.95));
            paint.set_color(col.to_color());
        } else if hl.kbd {
            paint.set_color(skia_safe::Color::from_argb(71, 148, 163, 184));
        } else {
            paint.set_color(skia_safe::Color::from_argb(51, 148, 163, 184));
        }

        let curr_pad_x = if hl.mark { font_size * 0.08 } else { pad_x };
        let curr_pad_y = if hl.mark { font_size * 0.04 } else { pad_y };
        let curr_radius = if hl.mark { (font_size * 0.15).clamp(2.0, 6.0) } else { radius };

        for tb in &boxes {
            let r = tb.rect;
            if r.width() <= 0.0 || r.height() <= 0.0 {
                continue;
            }
            let rr = skia_safe::RRect::new_rect_xy(
                skia_safe::Rect::from_ltrb(
                    r.left() + origin.x - curr_pad_x,
                    r.top() + origin.y - curr_pad_y,
                    r.right() + origin.x + curr_pad_x,
                    r.bottom() + origin.y + curr_pad_y,
                ),
                curr_radius,
                curr_radius,
            );
            canvas.draw_rrect(rr, &paint);
        }
    }
}

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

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
    rich: std::rc::Rc<RichParagraph>,
    last_used: u64,
}

static NEXT_PARAGRAPH_CACHE_ID: AtomicU64 = AtomicU64::new(1);

struct ParagraphCacheInner {
    id: u64,
    generation: AtomicU64,
}

impl Drop for ParagraphCacheInner {
    fn drop(&mut self) {
        let id = self.id;
        // Free entries immediately if dropped on the thread that populated them;
        // other threads lazily prune dropped caches via `Weak::strong_count() == 0`.
        let _ = TL_PARAGRAPH_CACHE.try_with(|cell| {
            if let Ok(mut store) = cell.try_borrow_mut() {
                store.buckets.remove(&id);
            }
        });
    }
}

struct PerCacheBucket {
    alive: std::sync::Weak<ParagraphCacheInner>,
    generation: u64,
    entries: HashMap<u64, CachedParagraph>,
}

struct ThreadLocalParagraphStore {
    tick: u64,
    buckets: HashMap<u64, PerCacheBucket>,
}

thread_local! {
    static TL_PARAGRAPH_CACHE: std::cell::RefCell<ThreadLocalParagraphStore> =
        std::cell::RefCell::new(ThreadLocalParagraphStore {
            tick: 1,
            buckets: HashMap::new(),
        });
}

/// Thread-safe context-level paragraph cache handle backed by thread-local
/// Skia `Paragraph` storage.
/// Caches shaped Skia `Paragraph` instances for static text across frames,
/// avoiding expensive HarfBuzz cluster shaping and line break layouts
/// without cross-thread mutex contention.
/// Uses generational invalidation, per-instance weak-ref pruning, and
/// partial eviction to bound memory per thread.
#[derive(Clone)]
pub struct ParagraphCache {
    inner: Arc<ParagraphCacheInner>,
}

impl Default for ParagraphCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ParagraphCache {
    pub const MAX_CAPACITY: usize = 1024;
    pub const TARGET_CAPACITY: usize = 512;

    pub fn new() -> Self {
        Self {
            inner: Arc::new(ParagraphCacheInner {
                id: NEXT_PARAGRAPH_CACHE_ID.fetch_add(1, Ordering::Relaxed),
                generation: AtomicU64::new(0),
            }),
        }
    }

    fn maybe_evict(buckets: &mut HashMap<u64, PerCacheBucket>) {
        let total: usize = buckets.values().map(|b| b.entries.len()).sum();
        if total >= Self::MAX_CAPACITY {
            let mut timestamps: Vec<u64> = Vec::with_capacity(total);
            for b in buckets.values() {
                timestamps.extend(b.entries.values().map(|v| v.last_used));
            }
            if timestamps.len() > Self::TARGET_CAPACITY {
                timestamps.sort_unstable();
                let cutoff = timestamps[timestamps.len() - Self::TARGET_CAPACITY];
                for b in buckets.values_mut() {
                    b.entries.retain(|_, v| v.last_used >= cutoff);
                }
                buckets.retain(|_, b| !b.entries.is_empty());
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
        self.with_cached_rich_or_create(key, params, font_registry, layout_width, |rich| {
            action(&rich.paragraph)
        })
    }

    /// Rich variant: also provides `<code>`/`<kbd>` pill ranges and the base
    /// font size pills scale from. Highlights are cached alongside the paragraph.
    ///
    /// Uses thread-local storage keyed by cache instance ID and generation so
    /// render workers never contend on a shared mutex while drawing text, while
    /// supporting multiple concurrent caches on a thread without thrashing or
    /// holding `RefCell` borrows across `action`.
    pub fn with_cached_rich_or_create<R>(
        &self,
        key: u64,
        params: &TextRenderParams<'_>,
        font_registry: &FontRegistry,
        layout_width: f32,
        action: impl FnOnce(&RichParagraph) -> R,
    ) -> R {
        let gen = self.inner.generation.load(Ordering::Acquire);
        let cached_hit = TL_PARAGRAPH_CACHE.with(|cell| {
            let mut store = cell.borrow_mut();
            store.buckets.retain(|_, b| b.alive.strong_count() > 0);
            let tick = store.tick;
            store.tick = tick.wrapping_add(1);
            let bucket = store
                .buckets
                .entry(self.inner.id)
                .or_insert_with(|| PerCacheBucket {
                    alive: Arc::downgrade(&self.inner),
                    generation: gen,
                    entries: HashMap::new(),
                });
            if bucket.generation != gen {
                bucket.entries.clear();
                bucket.generation = gen;
            }
            if let Some(entry) = bucket.entries.get_mut(&key) {
                entry.last_used = tick;
                Some(std::rc::Rc::clone(&entry.rich))
            } else {
                None
            }
        });

        if let Some(rich) = cached_hit {
            return action(&rich);
        }

        let rich = std::rc::Rc::new(create_rich_paragraph(params, font_registry, layout_width));
        let res = action(&rich);

        TL_PARAGRAPH_CACHE.with(|cell| {
            let mut store = cell.borrow_mut();
            store.buckets.retain(|_, b| b.alive.strong_count() > 0);
            Self::maybe_evict(&mut store.buckets);
            let tick = store.tick;
            store.tick = tick.wrapping_add(1);
            let bucket = store
                .buckets
                .entry(self.inner.id)
                .or_insert_with(|| PerCacheBucket {
                    alive: Arc::downgrade(&self.inner),
                    generation: gen,
                    entries: HashMap::new(),
                });
            if bucket.generation != gen {
                bucket.entries.clear();
                bucket.generation = gen;
            }
            bucket.entries.insert(
                key,
                CachedParagraph {
                    rich,
                    last_used: tick,
                },
            );
        });

        res
    }

    pub fn clear(&self) {
        self.inner.generation.fetch_add(1, Ordering::Release);
        let id = self.inner.id;
        let _ = TL_PARAGRAPH_CACHE.try_with(|cell| {
            if let Ok(mut store) = cell.try_borrow_mut() {
                store.buckets.retain(|_, b| b.alive.strong_count() > 0);
                store.buckets.remove(&id);
            }
        });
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
        fs.cache_key().hash(&mut h);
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
        fvn.bits.hash(&mut h);
    }
    if let Some(ffs) = params.font_feature_settings {
        ffs.hash(&mut h);
    }
    if let Some(fs) = params.font_stretch {
        fs.to_bits().hash(&mut h);
    }
    if let Some(fk) = params.font_kerning {
        (fk as u8).hash(&mut h);
    }
    if let Some(fc) = params.font_variant_caps {
        (fc as u8).hash(&mut h);
    }
    if let Some(fl) = params.font_variant_ligatures {
        fl.bits.hash(&mut h);
    }
    if let Some(fvs) = params.font_variation_settings {
        fvs.hash(&mut h);
    }
    if let Some(px) = params.text_indent_px {
        px.to_bits().hash(&mut h);
    }
    params.text_indent_hanging.hash(&mut h);
    params.text_indent_each_line.hash(&mut h);
    if let Some(tal) = params.text_align_last {
        (tal as u8).hash(&mut h);
    }
    if let Some((is_len, v)) = params.tab_size {
        is_len.hash(&mut h);
        v.to_bits().hash(&mut h);
    }
    if let Some(tdl) = params.text_decoration_line {
        tdl.bits.hash(&mut h);
    }
    if let Some(uo) = params.text_underline_offset {
        uo.to_bits().hash(&mut h);
    }
    if let Some(up) = params.text_underline_position {
        up.vertical.hash(&mut h);
        up.horizontal.hash(&mut h);
    }
    if let Some(ski) = params.text_decoration_skip_ink {
        (ski as u8).hash(&mut h);
    }
    if let Some(fill) = params.webkit_text_fill_color {
        fill.r.to_bits().hash(&mut h);
        fill.g.to_bits().hash(&mut h);
        fill.b.to_bits().hash(&mut h);
        fill.a.to_bits().hash(&mut h);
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
    // Node-level annotation defaults change the paint (cached paragraphs are
    // reused across frames); the per-frame clock is deliberately excluded.
    if let Some(ref annot) = params.annotation_default {
        hash_annotation_spec(annot, &mut h);
    }
    (width.round() as i32).hash(&mut h);
    h.finish()
}

/// Hashes an [`AnnotationSpec`][crate::annotate::AnnotationSpec] for the
/// paragraph cache key. The per-frame clock is paint-time only and excluded.
fn hash_annotation_spec(spec: &crate::annotate::AnnotationSpec, h: &mut FastHasher) {
    use crate::annotate::AnnotationType;
    let kind = match spec.kind {
        AnnotationType::Highlight => 0u8,
        AnnotationType::Underline => 1u8,
        AnnotationType::StrikeThrough => 2u8,
        AnnotationType::Box => 3u8,
        AnnotationType::Circle => 4u8,
        AnnotationType::CrossedOff => 5u8,
        AnnotationType::Bracket => 6u8,
    };
    kind.hash(h);
    spec.enabled.hash(h);
    if let Some(c) = spec.color {
        c.r.to_bits().hash(h);
        c.g.to_bits().hash(h);
        c.b.to_bits().hash(h);
        c.a.to_bits().hash(h);
    }
    if let Some(w) = spec.stroke_width {
        w.to_bits().hash(h);
    }
    spec.roughness.to_bits().hash(h);
    spec.seed.hash(h);
    if let Some(p) = spec.padding {
        p.to_bits().hash(h);
    }
    spec.iterations.hash(h);
    spec.curve.to_bits().hash(h);
    for side in &spec.brackets {
        (*side as u8).hash(h);
    }
    spec.multiline.hash(h);
    spec.at.to_bits().hash(h);
    spec.duration.to_bits().hash(h);
    format!("{:?}", spec.easing).hash(h);
    spec.rtl.hash(h);
    spec.kind_explicit.hash(h);
    spec.at_explicit.hash(h);
    spec.duration_explicit.hash(h);
    spec.easing_explicit.hash(h);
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
    render_cached_paragraph_internal(
        canvas,
        Some(origin),
        None,
        node_key,
        params,
        font_registry,
        layout_width,
        paragraph_cache,
    );
}

/// Paints a cached paragraph positioned inside a content box. This implements
/// the layout half of CSS text-in-flex: the paragraph is the anonymous flex
/// item, aligned by `justifyContent` / `alignItems` along the container axes.
pub fn render_cached_paragraph_in_box(
    canvas: &Canvas,
    node_key: &str,
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    layout_width: f32,
    placement: TextBoxPlacement,
    paragraph_cache: Option<&ParagraphCache>,
) {
    render_cached_paragraph_internal(
        canvas,
        None,
        Some(placement),
        node_key,
        params,
        font_registry,
        layout_width,
        paragraph_cache,
    );
}

fn text_box_origin(
    paragraph: &Paragraph,
    placement: TextBoxPlacement,
    params: &TextRenderParams<'_>,
) -> Point {
    let box_w = placement.rect.width().max(0.0);
    let box_h = placement.rect.height().max(0.0);
    let text_w = paragraph.longest_line().max(0.0);
    let text_h = paragraph.height().max(0.0);

    // Where `paragraph.paint` would put the line for the current textAlign.
    let align_offset_x = match params.text_align {
        TextAlign::Center => (box_w - text_w) * 0.5,
        TextAlign::Right => box_w - text_w,
        _ => 0.0,
    };

    let x = match placement.align_x {
        BoxAlignX::Stretch => 0.0,
        BoxAlignX::Start => -align_offset_x,
        BoxAlignX::Center => (box_w - text_w) * 0.5 - align_offset_x,
        BoxAlignX::End => box_w - text_w - align_offset_x,
    };
    let y = match placement.align_y {
        BoxAlignY::Start => 0.0,
        BoxAlignY::Center => (box_h - text_h) * 0.5,
        BoxAlignY::End => box_h - text_h,
    };
    Point::new(placement.rect.left() + x, placement.rect.top() + y)
}

fn render_cached_paragraph_internal(
    canvas: &Canvas,
    fixed_origin: Option<Point>,
    placement: Option<TextBoxPlacement>,
    node_key: &str,
    params: &TextRenderParams<'_>,
    font_registry: &FontRegistry,
    layout_width: f32,
    paragraph_cache: Option<&ParagraphCache>,
) {
    let is_typing = params.typing_progress.is_some();
    let is_highlighting = params.word_highlight.is_some();
    let can_cache = paragraph_cache.is_some() && !is_typing && !is_highlighting && params.foreground_shader.is_none();

    let resolve_origin = |paragraph: &Paragraph| -> Point {
        let origin = match fixed_origin {
            Some(o) => o,
            None => placement
                .map(|p| text_box_origin(paragraph, p, params))
                .unwrap_or_else(|| Point::new(0.0, 0.0)),
        };
        // `baselineShift` on a whole node shifts the laid-out text as a block.
        // (Skia ignores `TextStyle` baseline shift, so this is paint-time; the
        // laid-out box is unchanged. Positive values raise the text.)
        if let Some(bs) = params.baseline_shift {
            Point::new(origin.x, origin.y - bs)
        } else {
            origin
        }
    };

    if can_cache {
        let cache_ref = paragraph_cache.unwrap();
        let key = hash_paragraph_key(node_key, params, layout_width);
        // Annotation geometry is static per text; only the clock-driven
        // reveal changes per frame, so cached paragraphs are reused and the
        // paint context is rebuilt from current params on every frame.
        let annot_ctx = AnnotationPaintCtx {
            clock: params.annotation_clock,
            default: params.annotation_default.clone(),
            text_color: params.color,
        };
        cache_ref.with_cached_rich_or_create(
            key,
            params,
            font_registry,
            layout_width,
            |rich| {
                let origin = resolve_origin(&rich.paragraph);
                render_rich_paragraph(
                    canvas,
                    &rich.paragraph,
                    &rich.mono_highlights,
                    &rich.runs,
                    rich.overline,
                    rich.underline,
                    origin,
                    rich.pill_font_size,
                    Some(&annot_ctx),
                );
            },
        );
    } else {
        let rich = create_rich_paragraph(params, font_registry, layout_width);
        let origin = resolve_origin(&rich.paragraph);
        let annot_ctx = AnnotationPaintCtx {
            clock: params.annotation_clock,
            default: params.annotation_default.clone(),
            text_color: params.color,
        };
        render_rich_paragraph(
            canvas,
            &rich.paragraph,
            &rich.mono_highlights,
            &rich.runs,
            rich.overline,
            rich.underline,
            origin,
            params.font_size,
            Some(&annot_ctx),
        );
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
    mark: bool,
    mark_color: Option<Color4f>,
    annotation: Option<AnnotationSpec>,
    pre: bool,
    /// `<sub>` / `<sup>` cumulative shift, in em of the run's font size.
    /// Positive raises (`sup`), negative lowers (`sub`); nested tags add up.
    /// The offset itself is applied with a baseline-aligned placeholder —
    /// Skia ignores `TextStyle` baseline shift entirely.
    shift: f32,
    /// `<small>` / `<sub>` / `<sup>` nesting depth; each level shrinks the
    /// run like the HTML UA sheet (`0.75` per level, compounding).
    small_depth: u8,
}

/// Sub/sup shift step, in em of the run's own font size (HTML UA sheet).
const SHIFT_STEP: f32 = 0.33;

#[inline]
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Final font size of a span: monospace runs shrink slightly (except `pre`),
/// `<small>`/`<sub>`/`<sup>` shrink 0.75× per nesting level.
fn scaled_font_size(base_fs: f32, state: &ActiveSpanState) -> f32 {
    let mut fs = base_fs;
    if state.mono {
        // Browsers render monospace runs slightly smaller; match that so
        // inline code doesn't dwarf surrounding prose. `pre` keeps full size.
        fs *= if state.kbd {
            0.85
        } else if state.pre {
            1.0
        } else {
            0.9
        };
    }
    if state.small_depth > 0 {
        fs *= 0.75f32.powi(state.small_depth as i32);
    }
    fs
}

/// One clean-text run with a uniform span state, from [`parse_segments`].
#[derive(Clone)]
struct Seg {
    text: String,
    state: ActiveSpanState,
}

/// Decodes HTML character references (`&#8250;`, `&#x2197;`, `&ntilde;`, ...)
/// the way the browser's `innerHTML` parser does for text content.
///
/// Unknown or malformed references are preserved verbatim.
pub fn decode_html_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'&' {
            // Character references are short; don't scan the rest of the
            // string if there is no nearby terminating semicolon.
            let tail = &input[i + 1..];
            if let Some(rel_semi) = tail.find(';') {
                if rel_semi <= 48 {
                    let semi = i + 1 + rel_semi;
                    let body = &input[i + 1..semi];
                    if let Some(decoded) = decode_html_entity(body) {
                        out.push_str(&decoded);
                        i = semi + 1;
                        continue;
                    }
                }
            }
        }

        let ch = input[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

fn decode_html_entity(body: &str) -> Option<String> {
    if let Some(num) = body.strip_prefix('#') {
        let (radix, digits) = if let Some(hex) = num.strip_prefix('x').or_else(|| num.strip_prefix('X')) {
            (16, hex)
        } else {
            (10, num)
        };
        if digits.is_empty() {
            return None;
        }
        let code = u32::from_str_radix(digits, radix).ok()?;
        // Reject NUL, surrogates, and out-of-range values. Browsers would
        // substitute U+FFFD; preserving the source is friendlier in a video
        // authoring tool than silently inserting a replacement character.
        if code == 0 || (0xD800..=0xDFFF).contains(&code) {
            return None;
        }
        return char::from_u32(code).map(|c| c.to_string());
    }

    let ch = match body {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{A0}',
        "iexcl" => '¡',
        "cent" => '¢',
        "pound" => '£',
        "curren" => '¤',
        "yen" => '¥',
        "brvbar" => '¦',
        "sect" => '§',
        "uml" => '¨',
        "copy" => '©',
        "ordf" => 'ª',
        "laquo" => '«',
        "not" => '¬',
        "shy" => '\u{AD}',
        "reg" => '®',
        "macr" => '¯',
        "deg" => '°',
        "plusmn" => '±',
        "sup2" => '²',
        "sup3" => '³',
        "acute" => '´',
        "micro" => 'µ',
        "para" => '¶',
        "middot" => '·',
        "cedil" => '¸',
        "sup1" => '¹',
        "ordm" => 'º',
        "raquo" => '»',
        "frac14" => '¼',
        "frac12" => '½',
        "frac34" => '¾',
        "iquest" => '¿',
        "Agrave" => 'À',
        "Aacute" => 'Á',
        "Acirc" => 'Â',
        "Atilde" => 'Ã',
        "Auml" => 'Ä',
        "Aring" => 'Å',
        "AElig" => 'Æ',
        "Ccedil" => 'Ç',
        "Egrave" => 'È',
        "Eacute" => 'É',
        "Ecirc" => 'Ê',
        "Euml" => 'Ë',
        "Igrave" => 'Ì',
        "Iacute" => 'Í',
        "Icirc" => 'Î',
        "Iuml" => 'Ï',
        "ETH" => 'Ð',
        "Ntilde" => 'Ñ',
        "Ograve" => 'Ò',
        "Oacute" => 'Ó',
        "Ocirc" => 'Ô',
        "Otilde" => 'Õ',
        "Ouml" => 'Ö',
        "times" => '×',
        "Oslash" => 'Ø',
        "Ugrave" => 'Ù',
        "Uacute" => 'Ú',
        "Ucirc" => 'Û',
        "Uuml" => 'Ü',
        "Yacute" => 'Ý',
        "THORN" => 'Þ',
        "szlig" => 'ß',
        "agrave" => 'à',
        "aacute" => 'á',
        "acirc" => 'â',
        "atilde" => 'ã',
        "auml" => 'ä',
        "aring" => 'å',
        "aelig" => 'æ',
        "ccedil" => 'ç',
        "egrave" => 'è',
        "eacute" => 'é',
        "ecirc" => 'ê',
        "euml" => 'ë',
        "igrave" => 'ì',
        "iacute" => 'í',
        "icirc" => 'î',
        "iuml" => 'ï',
        "eth" => 'ð',
        "ntilde" => 'ñ',
        "ograve" => 'ò',
        "oacute" => 'ó',
        "ocirc" => 'ô',
        "otilde" => 'õ',
        "ouml" => 'ö',
        "divide" => '÷',
        "oslash" => 'ø',
        "ugrave" => 'ù',
        "uacute" => 'ú',
        "ucirc" => 'û',
        "uuml" => 'ü',
        "yacute" => 'ý',
        "thorn" => 'þ',
        "yuml" => 'ÿ',
        "fnof" => 'ƒ',
        "circ" => 'ˆ',
        "tilde" => '˜',
        "ensp" => '\u{2002}',
        "emsp" => '\u{2003}',
        "thinsp" => '\u{2009}',
        "zwnj" => '\u{200C}',
        "zwj" => '\u{200D}',
        "lrm" => '\u{200E}',
        "rlm" => '\u{200F}',
        "ndash" => '–',
        "mdash" => '—',
        "lsquo" => '‘',
        "rsquo" => '’',
        "sbquo" => '‚',
        "ldquo" => '“',
        "rdquo" => '”',
        "bdquo" => '„',
        "dagger" => '†',
        "Dagger" => '‡',
        "bull" => '•',
        "hellip" => '…',
        "permil" => '‰',
        "prime" => '′',
        "Prime" => '″',
        "lsaquo" => '‹',
        "rsaquo" => '›',
        "oline" => '‾',
        "frasl" => '⁄',
        "euro" => '€',
        "trade" => '™',
        "larr" => '←',
        "uarr" => '↑',
        "rarr" => '→',
        "darr" => '↓',
        "harr" => '↔',
        "crarr" => '↵',
        "lArr" => '⇐',
        "uArr" => '⇑',
        "rArr" => '⇒',
        "dArr" => '⇓',
        "hArr" => '⇔',
        "forall" => '∀',
        "part" => '∂',
        "exist" => '∃',
        "empty" => '∅',
        "nabla" => '∇',
        "isin" => '∈',
        "notin" => '∉',
        "ni" => '∋',
        "prod" => '∏',
        "sum" => '∑',
        "minus" => '−',
        "lowast" => '∗',
        "radic" => '√',
        "prop" => '∝',
        "infin" => '∞',
        "ang" => '∠',
        "and" => '∧',
        "or" => '∨',
        "cap" => '∩',
        "cup" => '∪',
        "int" => '∫',
        "there4" => '∴',
        "sim" => '∼',
        "cong" => '≅',
        "asymp" => '≈',
        "ne" | "neq" => '≠',
        "equiv" => '≡',
        "le" | "leq" => '≤',
        "ge" | "geq" => '≥',
        "sub" => '⊂',
        "sup" => '⊃',
        "nsub" => '⊄',
        "sube" => '⊆',
        "supe" => '⊇',
        "oplus" => '⊕',
        "otimes" => '⊗',
        "perp" => '⊥',
        "sdot" => '⋅',
        "lceil" => '⌈',
        "rceil" => '⌉',
        "lfloor" => '⌊',
        "rfloor" => '⌋',
        "lang" => '⟨',
        "rang" => '⟩',
        "loz" => '◊',
        "spades" => '♠',
        "clubs" => '♣',
        "hearts" => '♥',
        "diams" => '♦',
        "check" | "checkmark" => '✓',
        "cross" => '✗',
        "star" | "starf" => '★',
        "phone" => '☎',
        "female" => '♀',
        "male" => '♂',
        "sung" => '♪',
        "flat" => '♭',
        "natural" => '♮',
        "sharp" => '♯',
        "alpha" => 'α',
        "beta" => 'β',
        "gamma" => 'γ',
        "delta" => 'δ',
        "epsilon" => 'ε',
        "zeta" => 'ζ',
        "eta" => 'η',
        "theta" => 'θ',
        "lambda" => 'λ',
        "mu" => 'μ',
        "pi" => 'π',
        "rho" => 'ρ',
        "sigma" => 'σ',
        "tau" => 'τ',
        "phi" => 'φ',
        "chi" => 'χ',
        "psi" => 'ψ',
        "omega" => 'ω',
        "Delta" => 'Δ',
        "Omega" => 'Ω',
        "Sigma" => 'Σ',
        "Pi" => 'Π',
        _ => return None,
    };
    Some(ch.to_string())
}

/// Parses inline HTML into clean-text segments. Unknown tags round-trip as
/// literal text; unclosed tags extend to end of input. Pill ranges are NOT
/// computed here — see [`PillTracker`].
#[cfg(test)]
fn parse_segments(raw_content: &str) -> Vec<Seg> {
    parse_segments_with_default(raw_content, None)
}

/// `default_annotation` is the node-level `annotate="…"` default: it decides
/// pill-contrast for bare marks and lends its kind/style to marks that carry
/// only timing attrs (`annotate-at="…"`).
fn parse_segments_with_default(
    raw_content: &str,
    default_annotation: Option<&crate::annotate::AnnotationSpec>,
) -> Vec<Seg> {
    let mut state_stack = vec![ActiveSpanState {
        bold: false,
        italic: false,
        underline: false,
        line_through: false,
        color: None,
        mono: false,
        kbd: false,
        mark: false,
        mark_color: None,
        annotation: None,
        pre: false,
        shift: 0.0,
        small_depth: 0,
    }];
    let mut segments: Vec<Seg> = Vec::new();
    let mut current_slice = String::new();
    let flush = |segments: &mut Vec<Seg>, slice: &mut String, state: &ActiveSpanState| {
        if !slice.is_empty() {
            segments.push(Seg {
                text: decode_html_entities(slice),
                state: state.clone(),
            });
            slice.clear();
        }
    };

    let mut chars = raw_content.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            flush(&mut segments, &mut current_slice, state_stack.last().unwrap());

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
                if tc == '<' {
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
                                state_stack.pop();
                            }
                        }
                        _ => {
                            current_slice.push_str(&format!("</{}>", tag_content));
                        }
                    }
                } else {
                    match tag_name.as_str() {
                        "br" | "br/" => {
                            current_slice.push('\n');
                            flush(&mut segments, &mut current_slice, state_stack.last().unwrap());
                        }
                        "sub" | "sup" => {
                            // HTML UA sheet: baseline-shifted, smaller run.
                            // Shifts accumulate so nested tags keep climbing.
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.shift += if tag_name == "sub" { -SHIFT_STEP } else { SHIFT_STEP };
                            next_state.small_depth = next_state.small_depth.saturating_add(1);
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            state_stack.push(next_state);
                        }
                        "small" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.small_depth = next_state.small_depth.saturating_add(1);
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
                            state_stack.push(next_state);
                        }
                        "b" | "strong" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.bold = true;
                            state_stack.push(next_state);
                        }
                        "i" | "em" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.italic = true;
                            state_stack.push(next_state);
                        }
                        "u" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.underline = true;
                            state_stack.push(next_state);
                        }
                        "s" | "del" | "strike" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.line_through = true;
                            state_stack.push(next_state);
                        }
                        "mark" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            next_state.mark = true;
                            let bg_explicit = parse_tag_background_color(tag_trimmed);
                            let text_explicit = parse_tag_color(tag_trimmed);
                            // Resolve annotation: own attrs win; a mark with
                            // only timing attrs (`annotate-at="…"`) inherits
                            // the node default kind/style but keeps its own
                            // timing — the node sets the style, marks set the
                            // timing. A bare mark inherits everything.
                            let mut annot = crate::annotate::parse_mark_annotation(tag_trimmed);
                            if let Some(ref mut spec) = annot {
                                if !spec.kind_explicit {
                                    if let Some(def) = default_annotation {
                                        if def.enabled {
                                            let (at, at_set) = (spec.at, spec.at_explicit);
                                            let (dur, dur_set) =
                                                (spec.duration, spec.duration_explicit);
                                            let (ease, ease_set) =
                                                (spec.easing, spec.easing_explicit);
                                            *spec = def.clone();
                                            if at_set {
                                                spec.at = at;
                                            }
                                            if dur_set {
                                                spec.duration = dur;
                                            }
                                            if ease_set {
                                                spec.easing = ease;
                                            }
                                        }
                                    }
                                }
                            }
                            let inherits_stroke = annot.is_none()
                                && default_annotation.map_or(false, |d| {
                                    d.enabled
                                        && d.kind
                                            != crate::annotate::AnnotationType::Highlight
                                });
                            let is_stroke_annot = annot.as_ref().map_or(false, |s| {
                                s.enabled && s.kind != crate::annotate::AnnotationType::Highlight
                            }) || inherits_stroke;
                            if is_stroke_annot {
                                // Keep the inherited text color; an explicit
                                // `color=` always wins (a lone `color=` acts
                                // as the stroke `currentColor` here since no
                                // pill is painted).
                                if let Some(text_col) = text_explicit {
                                    next_state.color = Some(text_col);
                                }
                                next_state.mark_color = Some(bg_explicit.unwrap_or_else(|| Color4f::new(0.996, 0.941, 0.541, 0.95)));
                            } else {
                            // `bg=` / `background=` / `style="background: ..."` sets the
                            // highlight pill. A lone `color="..."` is kept as a legacy
                            // background fallback (existing templates rely on it), but
                            // when both are present `color=` sets the text color.
                            let (mark_bg, legacy_bg_fallback) = match (bg_explicit, text_explicit) {
                                (Some(bg), Some(_)) => (Some(bg), false),
                                (Some(bg), None) => (Some(bg), false),
                                (None, Some(c)) => (Some(c), true),
                                (None, None) => (None, false),
                            };
                            next_state.mark_color = Some(mark_bg.unwrap_or_else(|| Color4f::new(0.996, 0.941, 0.541, 0.95)));
                            if let (Some(text_col), false) = (text_explicit, legacy_bg_fallback) {
                                // Explicit text color alongside an explicit background:
                                // honor it verbatim (e.g. white text on a dark pill).
                                // A lone `color=` was consumed as the legacy background
                                // above, so it must not also drive the text here.
                                if bg_explicit.is_some() {
                                    next_state.color = Some(text_col);
                                } else if next_state.color.is_none() {
                                    next_state.color = Some(Color4f::new(0.06, 0.09, 0.16, 1.0));
                                }
                            } else {
                                // Auto-contrast against the pill background: dark pill
                                // needs light text, light pill needs dark text. Keep an
                                // inherited color that already contrasts.
                                let bg = next_state.mark_color.unwrap();
                                let bg_lum = 0.299 * bg.r + 0.587 * bg.g + 0.114 * bg.b;
                                let fg_lum = next_state.color.map(|c| 0.299 * c.r + 0.587 * c.g + 0.114 * c.b);
                                let needs_fix = match (bg_lum > 0.5, fg_lum) {
                                    // Light pill: force dark unless already dark.
                                    (true, None) => true,
                                    (true, Some(l)) => l > 0.5,
                                    // Dark pill: force white unless already light.
                                    (false, None) => true,
                                    (false, Some(l)) => l <= 0.5,
                                };
                                if needs_fix {
                                    if bg_lum > 0.5 {
                                        next_state.color = Some(Color4f::new(0.06, 0.09, 0.16, 1.0));
                                    } else {
                                        next_state.color = Some(Color4f::new(1.0, 1.0, 1.0, 1.0));
                                    }
                                }
                            }
                            }
                            // Animated annotation (`annotate="circle"` …): the
                            // spec color defaults to the pill background for
                            // highlight fills and to the span text color for
                            // strokes (`currentColor`).
                            if let Some(mut spec) = annot {
                                if spec.color.is_none() {
                                    spec.color = Some(if spec.kind == crate::annotate::AnnotationType::Highlight {
                                        next_state.mark_color.unwrap()
                                    } else {
                                        next_state.color.unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0))
                                    });
                                }
                                next_state.annotation = Some(spec);
                            }
                            state_stack.push(next_state);
                        }
                        "span" => {
                            let mut next_state = state_stack.last().unwrap().clone();
                            if let Some(c) = parse_tag_color(tag_trimmed) {
                                next_state.color = Some(c);
                            }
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
                            state_stack.push(next_state);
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
                            state_stack.push(next_state);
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
                            state_stack.push(next_state);
                        }
                        _ => {
                            current_slice.push_str(&format!("<{}>", tag_content));
                        }
                    }
                }
            } else {
                let prefix = if is_closing { "</" } else { "<" };
                current_slice.push_str(&format!("{}{}", prefix, tag_content));
            }
        } else {
            current_slice.push(c);
        }
    }

    flush(&mut segments, &mut current_slice, state_stack.last().unwrap());
    segments
}

/// Records `<code>`/`<kbd>` pill ranges as `(pill-active, kbd)` state changes
/// stream past. Ranges split wherever the pill style changes — including at
/// base/run boundaries — so each paragraph owns ranges in its own coordinates.
/// Unclosed runs extend to end of input.
#[derive(Clone, Copy, PartialEq, Debug)]
enum PillKind {
    Code,
    Kbd,
    Mark(Color4f),
}

#[derive(Default)]
struct PillTracker {
    open: Option<(usize, PillKind, Option<AnnotationSpec>)>,
    out: Vec<MonoHighlight>,
}

impl PillTracker {
    fn observe(
        &mut self,
        pos: usize,
        kind: Option<PillKind>,
        annotation: Option<AnnotationSpec>,
    ) {
        let continues = match (&self.open, &kind) {
            (Some((_, open_kind, open_annot)), Some(k)) => {
                open_kind == k && open_annot == &annotation
            }
            _ => false,
        };
        if continues {
            return;
        }
        if let Some((start, open_kind, open_annot)) = self.open.take() {
            if pos > start {
                self.out.push(MonoHighlight {
                    start,
                    end: pos,
                    kbd: open_kind == PillKind::Kbd,
                    mark: matches!(open_kind, PillKind::Mark(_)),
                    mark_color: match open_kind {
                        PillKind::Mark(c) => Some(c),
                        _ => None,
                    },
                    annotation: open_annot,
                });
            }
        }
        self.open = kind.map(|k| (pos, k, annotation));
    }

    fn finish(mut self, end: usize) -> Vec<MonoHighlight> {
        if let Some((start, open_kind, open_annot)) = self.open.take() {
            if end > start {
                self.out.push(MonoHighlight {
                    start,
                    end,
                    kbd: open_kind == PillKind::Kbd,
                    mark: matches!(open_kind, PillKind::Mark(_)),
                    mark_color: match open_kind {
                        PillKind::Mark(c) => Some(c),
                        _ => None,
                    },
                    annotation: open_annot,
                });
            }
        }
        self.out
    }
}

fn pill_key(state: &ActiveSpanState) -> Option<PillKind> {
    if state.mark {
        Some(PillKind::Mark(state.mark_color.unwrap_or_else(|| Color4f::new(0.996, 0.941, 0.541, 0.95))))
    } else if state.mono && !state.pre {
        if state.kbd {
            Some(PillKind::Kbd)
        } else {
            Some(PillKind::Code)
        }
    } else {
        None
    }
}

/// Annotation attached to a `<mark>` span, if any. Only mark spans carry
/// annotations; code/kbd pills never do.
fn annotation_key(state: &ActiveSpanState) -> Option<AnnotationSpec> {
    if state.mark {
        state.annotation.clone()
    } else {
        None
    }
}

/// Builds the base paragraph content from [`parse_segments`] output: plain
/// spans become styled text, shifted spans become baseline-aligned
/// placeholders backed by their own shaped run paragraphs (see
/// [`RichParagraph`]). Returns base pill ranges plus the shifted runs.
fn build_rich_content(
    builder: &mut ParagraphBuilder,
    base_style: &TextStyle,
    font_family: &str,
    font_registry: &FontRegistry,
    para_style: &ParagraphStyle,
    segments: &[Seg],
) -> (Vec<MonoHighlight>, Vec<ShiftedRun>) {
    let base_fs = base_style.font_size();
    let mut base_tracker = PillTracker::default();
    let mut base_pos: usize = 0;
    let mut runs: Vec<ShiftedRun> = Vec::new();

    let mut i = 0;
    while i < segments.len() {
        if segments[i].state.shift == 0.0 {
            let seg = &segments[i];
            apply_span_style(builder, base_style, font_family, &seg.state);
            builder.add_text(&seg.text);
            base_tracker.observe(base_pos, pill_key(&seg.state), annotation_key(&seg.state));
            base_pos += utf16_len(&seg.text);
            i += 1;
        } else {
            // Gather consecutive same-shift segments into one run so a
            // `<sup><b>x</b> y</sup>` keeps one slot with styled parts.
            let shift = segments[i].state.shift;
            let mut group: Vec<&Seg> = Vec::new();
            while i < segments.len() && segments[i].state.shift == shift {
                group.push(&segments[i]);
                i += 1;
            }
            if group.iter().all(|s| s.text.is_empty()) {
                continue;
            }

            let mut run_builder = ParagraphBuilder::new(para_style, font_registry.collection.clone());
            let mut run_tracker = PillTracker::default();
            let mut run_pos: usize = 0;
            for seg in &group {
                let mut run_state = seg.state.clone();
                run_state.shift = 0.0;
                apply_span_style(&mut run_builder, base_style, font_family, &run_state);
                run_builder.add_text(&seg.text);
                run_tracker.observe(run_pos, pill_key(&seg.state), annotation_key(&seg.state));
                run_pos += utf16_len(&seg.text);
            }
            let mut run_para = run_builder.build();
            run_para.layout(100_000.0);
            let run_w = run_para.max_intrinsic_width().ceil().max(1.0);
            let run_h = run_para.height().ceil().max(1.0);
            let run_ascent = run_para
                .get_line_metrics()
                .first()
                .map(|lm| lm.ascent as f32)
                .unwrap_or(0.0);
            let run_fs = scaled_font_size(base_fs, &group[0].state);
            // Placeholder baseline sits `ascent + raise` below the rect top,
            // aligned against the surrounding alphabetic baseline: the run
            // paragraph painted at the rect top then lands exactly raised.
            let raise_px = shift * run_fs;
            if std::env::var("J2V_TEXT_DEBUG").is_ok() {
                eprintln!("run shift={shift} run_fs={run_fs} run_ascent={run_ascent} run_h={run_h} raise={raise_px} offset={}", run_ascent + raise_px);
            }
            let placeholder = PlaceholderStyle::new(
                run_w,
                run_h,
                PlaceholderAlignment::Baseline,
                TextBaseline::Alphabetic,
                run_ascent + raise_px,
            );
            builder.add_placeholder(&placeholder);
            runs.push(ShiftedRun {
                paragraph: SharedParagraph::new(run_para),
                highlights: run_tracker.finish(run_pos),
                font_size: run_fs,
                placeholder_start: base_pos,
            });
            base_pos += 1; // placeholders occupy one object-replacement char
        }
    }

    (base_tracker.finish(base_pos), runs)
}


/// Finds `key=` in inline tag source, skipping matches that are a suffix of
/// a longer hyphenated name: `annotate-color=` must not satisfy `color=`.
fn find_tag_attr(raw_tag: &str, key: &str) -> Option<usize> {
    let needle = format!("{key}=");
    let mut from = 0;
    while let Some(rel) = raw_tag[from..].find(&needle) {
        let idx = from + rel;
        let is_suffix = raw_tag[..idx]
            .chars()
            .next_back()
            .map_or(false, |c| c == '-' || c == '_' || c.is_alphanumeric());
        if !is_suffix {
            return Some(idx);
        }
        from = idx + 1;
        if from >= raw_tag.len() {
            break;
        }
    }
    None
}

fn parse_tag_background_color(raw_tag: &str) -> Option<Color4f> {
    for prefix in &["bg=", "background="] {
        let key = &prefix[..prefix.len() - 1];
        if let Some(idx) = find_tag_attr(raw_tag, key) {
            let after = raw_tag[idx + prefix.len()..].trim_start();
            if let Some(q) = after.chars().next() {
                if q == '"' || q == '\'' {
                    let inner = &after[1..];
                    if let Some(end_q) = inner.find(q) {
                        let col_str = &inner[..end_q];
                        return j2v_types::values::Color::parse(col_str)
                            .map(|c| Color4f::new(c.r, c.g, c.b, c.a));
                    }
                }
            }
        }
    }
    if let Some(s_idx) = find_tag_attr(raw_tag, "style") {
        let after_s = raw_tag[s_idx + 6..].trim_start();
        if let Some(q) = after_s.chars().next() {
            if q == '"' || q == '\'' {
                let inner_s = &after_s[1..];
                if let Some(end_q) = inner_s.find(q) {
                    let css_style = &inner_s[..end_q];
                    for decl in css_style.split(';') {
                        if let Some((k, v)) = decl.split_once(':') {
                            let k = k.trim().to_ascii_lowercase();
                            if k == "background" || k == "background-color" {
                                let col_str = v.trim();
                                return j2v_types::values::Color::parse(col_str)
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

fn apply_word_highlights(
    segments: &[Seg],
    wh: &WordHighlightParams,
    base_color: Color4f,
) -> Vec<Seg> {
    let mut total_words = 0;
    for seg in segments {
        for word in seg.text.split_whitespace() {
            if !word.is_empty() {
                total_words += 1;
            }
        }
    }
    if total_words == 0 {
        return segments.to_vec();
    }

    let mut result = Vec::new();
    let mut word_idx = 0;

    for seg in segments {
        let text = &seg.text;
        let mut curr_token = String::new();
        let mut in_whitespace: Option<bool> = None;

        for ch in text.chars() {
            let is_ws = ch.is_whitespace();
            match in_whitespace {
                Some(ws) if ws == is_ws => {
                    curr_token.push(ch);
                }
                Some(_) => {
                    if !curr_token.is_empty() {
                        if in_whitespace == Some(true) {
                            result.push(Seg {
                                text: curr_token.clone(),
                                state: seg.state.clone(),
                            });
                        } else {
                            let w_start = (word_idx as f32) / (total_words as f32);
                            let w_end = ((word_idx + 1) as f32) / (total_words as f32);

                            let mut state = seg.state.clone();
                            if wh.progress <= 0.0 {
                                state.color = Some(wh.dim_color);
                            } else if wh.progress >= w_end {
                                if wh.cumulative {
                                    state.color = Some(wh.highlight_color);
                                } else {
                                    state.color = seg.state.color.or(Some(base_color));
                                }
                            } else if wh.progress >= w_start {
                                state.color = Some(wh.highlight_color);
                                state.bold = true;
                            } else {
                                state.color = Some(wh.dim_color);
                            }
                            result.push(Seg {
                                text: curr_token.clone(),
                                state,
                            });
                            word_idx += 1;
                        }
                        curr_token.clear();
                    }
                    in_whitespace = Some(is_ws);
                    curr_token.push(ch);
                }
                None => {
                    in_whitespace = Some(is_ws);
                    curr_token.push(ch);
                }
            }
        }
        if !curr_token.is_empty() {
            if in_whitespace == Some(true) {
                result.push(Seg {
                    text: curr_token,
                    state: seg.state.clone(),
                });
            } else {
                let w_start = (word_idx as f32) / (total_words as f32);
                let w_end = ((word_idx + 1) as f32) / (total_words as f32);

                let mut state = seg.state.clone();
                if wh.progress <= 0.0 {
                    state.color = Some(wh.dim_color);
                } else if wh.progress >= w_end {
                    if wh.cumulative {
                        state.color = Some(wh.highlight_color);
                    } else {
                        state.color = seg.state.color.or(Some(base_color));
                    }
                } else if wh.progress >= w_start {
                    state.color = Some(wh.highlight_color);
                    state.bold = true;
                } else {
                    state.color = Some(wh.dim_color);
                }
                result.push(Seg {
                    text: curr_token,
                    state,
                });
                word_idx += 1;
            }
        }
    }

    result
}

fn parse_tag_color(raw_tag: &str) -> Option<Color4f> {
    if let Some(idx) = find_tag_attr(raw_tag, "color") {
        let after = raw_tag[idx + 6..].trim_start();
        if let Some(q) = after.chars().next() {
            if q == '"' || q == '\'' {
                let inner = &after[1..];
                if let Some(end_q) = inner.find(q) {
                    let col_str = &inner[..end_q];
                    return j2v_types::values::Color::parse(col_str)
                        .map(|c| Color4f::new(c.r, c.g, c.b, c.a));
                }
            }
        }
    }
    if let Some(s_idx) = find_tag_attr(raw_tag, "style") {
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
                                return j2v_types::values::Color::parse(col_str)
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
    _font_family: &str,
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
    let mut span_style = base.clone();
    if state.mono {
        span_style.set_font_families(&mono_families);
    }
    span_style.set_font_size(scaled_font_size(base.font_size(), state));
    // NOTE: `TextStyle::set_baseline_shift` is intentionally NOT used here —
    // Skia's paragraph engine ignores it (verified: ±200 lays out identically).
    // `<sub>`/`<sup>` vertical offset comes from baseline-aligned placeholders
    // built in `build_rich_content`.
    let base_fs = base.font_style();
    let weight = if state.bold || state.kbd {
        std::cmp::max(base_fs.weight(), Weight::BOLD)
    } else {
        base_fs.weight()
    };
    let slant = if state.italic {
        Slant::Italic
    } else {
        base_fs.slant()
    };
    span_style.set_font_style(SkFontStyle::new(weight, base_fs.width(), slant));

    // NOTE: `<code>`/`<kbd>` pill backgrounds are NOT set here — Skia
    // `TextStyle` backgrounds are sharp rectangles. Rounded pills are drawn
    // post-layout by `draw_mono_pills` from the ranges `build_styled_spans`
    // records. `pre` stays transparent like the browser UA stylesheet.

    // Start from the base decoration (style-level `textDecoration`) and OR
    // in span flags — a plain span must NOT wipe the base decoration.
    let mut dec = base.decoration_type();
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
    fn test_html_entities_decode() {
        assert_eq!(decode_html_entities("A &#8250; B"), "A › B");
        assert_eq!(decode_html_entities("&#8599;"), "↗");
        assert_eq!(decode_html_entities("Pe&ntilde;a &#10003;"), "Peña ✓");
        assert_eq!(decode_html_entities("&amp;lt;"), "&lt;");
        assert_eq!(decode_html_entities("&#x2192;"), "→");
        // Unknown/malformed references stay literal.
        assert_eq!(decode_html_entities("&bogus; &#xZZ;"), "&bogus; &#xZZ;");
        // The bounded scan must not split a multi-byte character.
        let long = format!("&{}", "é".repeat(30));
        assert_eq!(decode_html_entities(&long), long);
    }

    #[test]
    fn test_parse_text_stroke() {
        let (w, c) = parse_text_stroke("3px black").unwrap();
        assert_eq!(w, 3.0);
        assert_eq!(c, j2v_types::values::Color::BLACK);

        let (w2, c2) = parse_text_stroke("2.5px #6366f1").unwrap();
        assert_eq!(w2, 2.5);
        assert_eq!(c2, j2v_types::values::Color::parse("#6366f1").unwrap());

        let (w3, c3) = parse_text_stroke("rgba(0,0,0,0.8) 4px").unwrap();
        assert_eq!(w3, 4.0);
        assert_eq!(c3.a, 0.8);

        // A lone color defaults the width to 1px.
        let (w4, c4) = parse_text_stroke("#38bdf8").unwrap();
        assert_eq!(w4, 1.0);
        assert_eq!(c4, j2v_types::values::Color::parse("#38bdf8").unwrap());

        // A lone width defaults the color to white.
        let (w5, c5) = parse_text_stroke("4px").unwrap();
        assert_eq!(w5, 4.0);
        assert_eq!(c5, j2v_types::values::Color::WHITE);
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
        assert_eq!(shadows[1].color, j2v_types::values::Color::parse("#38bdf8").unwrap());
    }

    #[test]
    fn test_capitalize_words() {
        assert_eq!(capitalize_words("hello world from j2v"), "Hello World From J2v");
        assert_eq!(capitalize_words("kinetic TYPOGRAPHY"), "Kinetic Typography");
    }

    #[test]
    fn test_nowrap_shapes_from_x_origin() {
        // `white-space: nowrap` forces an unconstrained layout width. The
        // paragraph must shape left-aligned: centering inside a 100_000px
        // layout puts the ink thousands of pixels off-screen (invisible text).
        // Box-level centering is handled downstream via `longest_line`.
        use skia_safe::textlayout::{RectHeightStyle, RectWidthStyle};
        let font_reg = FontRegistry::new();
        let mk = |align: skia_safe::textlayout::TextAlign,
                  ws: Option<j2v_types::style::WhiteSpace>| {
            let params = TextRenderParams {
                text: "Parallel Multi-Core Skia",
                font_family: "Google Sans",
                font_size: 20.0,
                font_weight: 700,
                text_align: align,
                white_space: ws,
                ..Default::default()
            };
            create_paragraph(&params, &font_reg, 234.0)
        };
        let len = "Parallel Multi-Core Skia".encode_utf16().count();
        let leftmost = |p: &skia_safe::textlayout::Paragraph| {
            p.get_rects_for_range(0..len, RectHeightStyle::Tight, RectWidthStyle::Tight)
                .iter()
                .map(|tb| tb.rect.left())
                .fold(f32::INFINITY, f32::min)
        };
        // No-wrap must start at x=0 even when the author asked for centering.
        let p = mk(
            skia_safe::textlayout::TextAlign::Center,
            Some(j2v_types::style::WhiteSpace::Nowrap),
        );
        assert_eq!(p.line_number(), 1);
        assert!(leftmost(&p) < 50.0, "nowrap ink starts near x=0");
        // Wrapping path is untouched: centered text still centers in its box.
        let p2 = mk(skia_safe::textlayout::TextAlign::Center, None);
        assert!(leftmost(&p2) >= 0.0);
    }

    #[test]
    fn test_phase6_tab_expand_and_indent() {
        use j2v_types::style::TabSize;
        // Number tab-size: N spaces per tab (default 8).
        assert_eq!(
            expand_tabs("a\tb", Some((false, 4.0)), 16.0),
            "a    b"
        );
        assert_eq!(expand_tabs("a\tb", None, 16.0), "a        b");
        // Length tab-size: px width in space-width units (8px at 16px font
        // with 0.5em space width = 1 space... 32px = 4 spaces).
        assert_eq!(
            expand_tabs("a\tb", Some((true, 32.0)), 16.0),
            "a    b"
        );
        let _ = TabSize::INITIAL;
        // First-line indent prefixes spaces; each-line repeats per line.
        assert_eq!(
            apply_text_indent("hello", Some(16.0), false, false, 16.0),
            "  hello"
        );
        assert_eq!(
            apply_text_indent("a\nb", Some(16.0), false, true, 16.0),
            "  a\n  b"
        );
        // Hanging indents are skipped by the prefix approach.
        assert_eq!(
            apply_text_indent("hello", Some(16.0), true, false, 16.0),
            "hello"
        );
    }

    #[test]
    fn test_phase6_paragraph_params_and_cache_hash() {
        let font_reg = FontRegistry::new();
        let base = TextRenderParams {
            text: "Variable headline",
            font_family: "Google Sans",
            font_size: 32.0,
            ..Default::default()
        };
        let styled = TextRenderParams {
            font_stretch: Some(75.0),
            font_kerning: Some(j2v_types::style::FontKerning::None),
            font_variant_caps: Some(j2v_types::style::FontVariantCaps::SmallCaps),
            font_variant_ligatures: Some(
                j2v_types::style::FontVariantLigatures::NoneAll,
            ),
            font_variation_settings: Some("\"wght\" 700, \"wdth\" 90"),
            text_indent_px: Some(24.0),
            text_align_last: Some(j2v_types::style::TextAlignLast::Center),
            tab_size: Some((false, 2.0)),
            text_decoration_line: Some(j2v_types::style::TextDecorationLine {
                bits: j2v_types::style::TextDecorationLine::UNDERLINE
                    | j2v_types::style::TextDecorationLine::OVERLINE,
            }),
            text_underline_offset: Some(4.0),
            webkit_text_fill_color: Some(Color4f::new(1.0, 0.0, 0.0, 1.0)),
            ..Default::default()
        };
        // Shaping with every Phase-6 param set must not panic and must
        // produce a laid-out paragraph.
        let para = create_paragraph(&styled, &font_reg, 800.0);
        assert!(para.height() > 0.0);
        assert!(para.max_intrinsic_width() > 0.0);
        // Every new field participates in the paragraph cache key.
        assert_ne!(
            hash_paragraph_key("n", &base, 800.0),
            hash_paragraph_key("n", &styled, 800.0)
        );
        // Variation axes parse (numeric only).
        assert_eq!(
            parse_variation_axes("\"wght\" 700, \"wdth\" 90"),
            vec![
                ("wght".to_string(), 700.0),
                ("wdth".to_string(), 90.0)
            ]
        );
        assert!(parse_variation_axes("normal").is_empty());
        assert!(parse_variation_axes("\"wght\" calc(10)").is_empty());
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
    fn test_rich_paragraph_font_weight_and_style_preservation() {
        let font_reg = FontRegistry::new();

        let params_normal = TextRenderParams {
            text: "Preserve font weight and posture",
            font_family: "sans-serif",
            font_size: 32.0,
            font_weight: 400,
            font_style: Some(j2v_types::style::FontStyle::Normal),
            ..Default::default()
        };
        let p_normal = create_rich_paragraph(&params_normal, &font_reg, 1000.0);

        let params_bold = TextRenderParams {
            text: "Preserve font weight and posture",
            font_family: "sans-serif",
            font_size: 32.0,
            font_weight: 800,
            font_style: Some(j2v_types::style::FontStyle::Normal),
            ..Default::default()
        };
        let p_bold = create_rich_paragraph(&params_bold, &font_reg, 1000.0);

        let params_italic = TextRenderParams {
            text: "Preserve font weight and posture",
            font_family: "sans-serif",
            font_size: 32.0,
            font_weight: 400,
            font_style: Some(j2v_types::style::FontStyle::Italic),
            ..Default::default()
        };
        let p_italic = create_rich_paragraph(&params_italic, &font_reg, 1000.0);

        assert!(p_normal.paragraph.max_intrinsic_width() > 0.0);
        assert!(p_bold.paragraph.max_intrinsic_width() > 0.0);
        assert!(p_italic.paragraph.max_intrinsic_width() > 0.0);
    }

    fn rich_slot_top(rich: &RichParagraph, run_idx: usize) -> f32 {
        let run = &rich.runs[run_idx];
        rich.paragraph
            .get_rects_for_range(
                run.placeholder_start..run.placeholder_start + 1,
                RectHeightStyle::Tight,
                RectWidthStyle::Tight,
            )
            .first()
            .map(|b| b.rect.top())
            .unwrap_or(f32::NAN)
    }

    #[allow(dead_code)]
    fn glyph_top(text: &str, start: usize, end: usize, font_size: f32) -> f32 {
        let font_reg = FontRegistry::new();
        let params = TextRenderParams {
            text,
            font_family: "Google Sans",
            font_size,
            ..Default::default()
        };
        create_paragraph(&params, &font_reg, 100_000.0)
            .get_rects_for_range(start..end, RectHeightStyle::Tight, RectWidthStyle::Tight)
            .first()
            .map(|b| b.rect.top())
            .unwrap_or(f32::NAN)
    }

    #[test]
    fn scratch_debug_sup_values() {
        let font_reg = FontRegistry::new();
        let params = TextRenderParams {
            text: "H<sup>2</sup>O",
            font_family: "Google Sans",
            font_size: 64.0,
            ..Default::default()
        };
        let rich = create_rich_paragraph(&params, &font_reg, 100_000.0);
        let lm = rich.paragraph.get_line_metrics();
        eprintln!("base line metrics: {:?}", lm.first().map(|m| (m.ascent, m.descent)));
        eprintln!("runs: {}", rich.runs.len());
    }

    #[test]
    fn test_sub_sup_shift_direction() {
        use skia_safe::surfaces;
        let font_reg = FontRegistry::new();
        let mk = |text: &str| {
            let params = TextRenderParams {
                text,
                font_family: "Google Sans",
                font_size: 64.0,
                ..Default::default()
            };
            create_rich_paragraph(&params, &font_reg, 100_000.0)
        };
        // Runs exist, are shrunk (HTML UA sheet), and the plain path is untouched.
        let sup = mk("H<sup>2</sup>O");
        assert_eq!(sup.runs.len(), 1, "one sup run");
        assert!(sup.mono_highlights.is_empty());
        assert!(sup.runs[0].font_size < 64.0);
        let sub = mk("H<sub>2</sub>O");
        assert_eq!(sub.runs.len(), 1, "one sub run");
        assert!(sub.runs[0].font_size < 64.0);
        assert!(mk("H2O").runs.is_empty());

        // End-to-end visual direction: paint all three variants and compare
        // the topmost ink of the "2" column. The "2" starts at the same x in
        // every variant (right after the identical "H"), so a fixed window
        // isolates it.
        let h_right = create_paragraph(
            &TextRenderParams {
                text: "H",
                font_family: "Google Sans",
                font_size: 64.0,
                ..Default::default()
            },
            &font_reg,
            100_000.0,
        )
        .get_rects_for_range(0..1, RectHeightStyle::Tight, RectWidthStyle::Tight)
        .first()
        .map(|b| b.rect.right())
        .unwrap_or(40.0);
        let win_w = sup.runs[0].paragraph.max_intrinsic_width().min(60.0) - 2.0;

        let ink_span = |text: &str| {
            let params = TextRenderParams {
                text,
                font_family: "Google Sans",
                font_size: 64.0,
                color: Color4f::new(1.0, 1.0, 1.0, 1.0),
                ..Default::default()
            };
            let mut surface = surfaces::raster_n32_premul((300, 140)).unwrap();
            render_cached_paragraph_or_create(
                surface.canvas(), Point::new(10.0, 20.0), "sub-sup-dir",
                &params, &font_reg, 280.0, None,
            );
            let info = skia_safe::ImageInfo::new(
                (300, 140), skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Unpremul, None);
            let mut buf = vec![0u8; 300 * 140 * 4];
            assert!(surface.read_pixels(&info, &mut buf, 300 * 4, (0, 0)));
            let x0 = (10.0 + h_right) as usize;
            let x1 = (x0 as f32 + win_w) as usize;
            let mut top = -1;
            let mut bottom = -1;
            for (i, px) in buf.chunks_exact(4).enumerate() {
                let x = i % 300;
                if x >= x0 && x < x1 && px[3] > 8 {
                    let y = (i / 300) as i32;
                    if top < 0 { top = y; }
                    bottom = y;
                }
            }
            (top, bottom)
        };
        let (top_plain, bot_plain) = ink_span("H2O");
        let (top_sup, bot_sup) = ink_span("H<sup>2</sup>O");
        let (top_sub, bot_sub) = ink_span("H<sub>2</sub>O");
        assert!(top_plain > 0 && top_sup > 0 && top_sub > 0, "all variants paint 2");
        // The shrink eats most of the raise at the top edge (same as browsers),
        // so the top moves only slightly — but the bottom tells the story.
        assert!(top_sup < top_plain, "sup raises the 2: {top_sup} vs {top_plain}");
        assert!(bot_sup + 10 < bot_plain, "sup bottom sits well above baseline: {bot_sup} vs {bot_plain}");
        assert!(top_sub > top_plain + 5, "sub lowers the 2: {top_sub} vs {top_plain}");
        assert!(bot_sub > bot_plain, "sub bottom dips below: {bot_sub} vs {bot_plain}");
    }

    #[test]
    fn test_sub_sup_nesting_and_small() {
        let font_reg = FontRegistry::new();
        let mk = |text: &str| {
            let params = TextRenderParams {
                text,
                font_family: "Google Sans",
                font_size: 64.0,
                ..Default::default()
            };
            create_rich_paragraph(&params, &font_reg, 100_000.0)
        };
        // Nested sup: both runs lay out, inner one smaller (compounding size).
        // (Whether it lands marginally higher or lower is font-metric noise —
        // browsers show the same quirk — so only placement validity is pinned.)
        let nested = mk("a<sup>b<sup>c</sup></sup>");
        assert_eq!(nested.runs.len(), 2, "b and c are separate runs");
        for n in 0..nested.runs.len() {
            let slot = rich_slot_top(&nested, n);
            assert!(slot.is_finite(), "run {n} lays out");
        }
        assert!(
            nested.runs[1].font_size < nested.runs[0].font_size,
            "sizes compound inward"
        );

        // sup>sub nets to zero shift: no placeholder, text stays in the base
        // paragraph (still shrunk).
        let net_zero = mk("a<sup><sub>x</sub></sup>");
        assert!(net_zero.runs.is_empty(), "net-zero shift needs no run");

        // <small> alone never creates a run — it only shrinks in place.
        let small = mk("a<small>b</small>c");
        assert!(small.runs.is_empty());

        // Foreign/unknown tags still round-trip as literal text.
        let rich = mk("a<foo>bar</foo>c");
        assert!(rich.runs.is_empty());
        assert!(!rich.paragraph.get_rects_for_range(
            0..11, RectHeightStyle::Tight, RectWidthStyle::Tight).is_empty());
    }

    /// Style-level `textDecoration` must paint like the `<u>` tag: spans start
    /// from the base decoration and OR their flags in (they must not wipe it).
    #[test]
    fn test_style_decoration_paints_like_u_tag() {
        use skia_safe::surfaces;
        let font_reg = FontRegistry::new();
        let bottom_ink = |text: &str, dec: Option<j2v_types::style::TextDecoration>| {
            let params = TextRenderParams {
                text,
                font_family: "Google Sans",
                font_size: 40.0,
                color: Color4f::new(1.0, 1.0, 1.0, 1.0),
                text_decoration: dec,
                ..Default::default()
            };
            let rich = create_rich_paragraph(&params, &font_reg, 600.0);
            let mut surface = surfaces::raster_n32_premul((400, 100)).unwrap();
            render_rich_paragraph(surface.canvas(), &rich.paragraph, &rich.mono_highlights, &rich.runs, rich.overline, rich.underline, Point::new(10.0, 10.0), 40.0, None);
            let info = skia_safe::ImageInfo::new((400, 100), skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Unpremul, None);
            let mut buf = vec![0u8; 400*100*4];
            assert!(surface.read_pixels(&info, &mut buf, 400*4, (0,0)));
            buf.chunks_exact(4).enumerate()
                .filter(|(_, px)| px[3] > 8)
                .map(|(i, _)| i / 400)
                .max().unwrap_or(0)
        };
        let plain = bottom_ink("Hello World", None);
        let styled = bottom_ink("Hello World", Some(j2v_types::style::TextDecoration::Underline));
        let tagged = bottom_ink("<u>Hello</u> World", None);
        assert!(styled > plain, "style underline must extend ink downward");
        assert_eq!(styled, tagged, "style and tag underlines must match");
        let over = bottom_ink("Hello World", Some(j2v_types::style::TextDecoration::Overline));
        assert!(over <= plain, "overline must not extend below the text");
    }

    #[test]
    fn test_code_pill_inside_sup_run() {
        let font_reg = FontRegistry::new();
        let params = TextRenderParams {
            text: "a <sup><code>x</code></sup> b",
            font_family: "Google Sans",
            font_size: 64.0,
            ..Default::default()
        };
        let rich = create_rich_paragraph(&params, &font_reg, 100_000.0);
        assert_eq!(rich.runs.len(), 1);
        // Pill lives in run-local coordinates, base paragraph has none.
        assert!(rich.mono_highlights.is_empty());
        assert_eq!(rich.runs[0].highlights.len(), 1);
        let hl = &rich.runs[0].highlights[0];
        assert!(!hl.kbd && hl.start == 0 && hl.end == 1, "pill covers run-local 'x': {hl:?}");
        // And it resolves to a real laid-out box in the run paragraph.
        let boxes = rich.runs[0].paragraph.get_rects_for_range(
            hl.start..hl.end, RectHeightStyle::Tight, RectWidthStyle::Tight);
        assert!(!boxes.is_empty());
    }

    #[test]
    fn test_baseline_shift_style_paint_offset() {
        use skia_safe::surfaces;
        let font_reg = FontRegistry::new();
        let render_top = |shift: Option<f32>| {
            let params = TextRenderParams {
                text: "Hg",
                font_family: "Google Sans",
                font_size: 64.0,
                color: Color4f::new(1.0, 1.0, 1.0, 1.0),
                baseline_shift: shift,
                ..Default::default()
            };
            let mut surface = surfaces::raster_n32_premul((300, 120)).unwrap();
            render_cached_paragraph_or_create(
                surface.canvas(), Point::new(10.0, 20.0), "bs-test",
                &params, &font_reg, 280.0, None,
            );
            let info = skia_safe::ImageInfo::new(
                (300, 120), skia_safe::ColorType::RGBA8888,
                skia_safe::AlphaType::Unpremul, None);
            let mut buf = vec![0u8; 300 * 120 * 4];
            assert!(surface.read_pixels(&info, &mut buf, 300 * 4, (0, 0)));
            buf.chunks_exact(4)
                .enumerate()
                .filter(|(_, px)| px[3] > 8)
                .map(|(i, _)| (i / 300) as i32)
                .min()
                .unwrap_or(-1)
        };
        let top_plain = render_top(None);
        let top_up = render_top(Some(12.0));
        assert!(top_plain >= 0 && top_up >= 0);
        assert_eq!(top_plain - top_up, 12, "positive shift raises by exactly its px value");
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
            let rich = create_rich_paragraph(&params, &font_reg, 600.0);
            let para = &rich.paragraph;
            let highlights: &Vec<MonoHighlight> = &rich.mono_highlights;
            // Must lay out without panicking and produce visible height.
            assert!(para.height() > 10.0, "no height for {text:?}");
            assert!(para.line_number() >= 1, "no lines for {text:?}");
            // Pill ranges must resolve to real laid-out boxes.
            for hl in highlights.iter() {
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
        let pre_rich = create_rich_paragraph(&pre_params, &font_reg, 600.0);
        let pre_para = &pre_rich.paragraph;
        let pre_hl = &pre_rich.mono_highlights;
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
        let code_rich = create_rich_paragraph(&code_params, &font_reg, 600.0);
        let code_para = &code_rich.paragraph;
        let code_hl = &code_rich.mono_highlights;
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
        let kbd_rich = create_rich_paragraph(&kbd_params, &font_reg, 600.0);
        let kbd_hl = &kbd_rich.mono_highlights;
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

    #[test]
    fn test_unclosed_angle_bracket_before_closing_span() {
        let segs = parse_segments("<span color=\"#8be9fd\">Vec<</span><span color=\"#ff79c6\">u8</span>>");
        let joined: String = segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(joined, "Vec<u8>");
    }

    #[test]
    fn test_font_family_comma_split() {
        let font_reg = FontRegistry::new();
        let params = TextRenderParams {
            text: "Hello World",
            font_family: "Caveat, 'Segoe UI', cursive",
            font_size: 32.0,
            ..Default::default()
        };
        let rich = create_rich_paragraph(&params, &font_reg, 500.0);
        assert!(rich.paragraph.height() > 10.0);
        assert!(rich.paragraph.line_number() >= 1);
    }

    #[test]
    fn test_mark_highlight_pill() {
        let font_reg = FontRegistry::new();
        let params = TextRenderParams {
            text: "Plain <mark>highlighted text</mark> plain",
            font_family: "Google Sans",
            font_size: 24.0,
            ..Default::default()
        };
        let rich = create_rich_paragraph(&params, &font_reg, 600.0);
        assert_eq!(rich.mono_highlights.len(), 1);
        let hl = &rich.mono_highlights[0];
        assert!(hl.mark);
        assert!(!hl.kbd);
        assert!(hl.mark_color.is_some());
        assert!(hl.end > hl.start);

        // Test custom mark color
        let custom_params = TextRenderParams {
            text: "Notice: <mark color=\"#fed7aa\">urgent</mark>",
            font_family: "Google Sans",
            font_size: 24.0,
            ..Default::default()
        };
        let custom_rich = create_rich_paragraph(&custom_params, &font_reg, 600.0);
        assert_eq!(custom_rich.mono_highlights.len(), 1);
        let custom_hl = &custom_rich.mono_highlights[0];
        assert!(custom_hl.mark);
        let col = custom_hl.mark_color.unwrap();
        // #fed7aa in float rgb
        assert!((col.r - 0.996).abs() < 0.05);
    }

    #[test]
    fn test_mark_explicit_text_color_and_dark_bg_contrast() {
        // Explicit `bg=` + `color=`: text color honored verbatim (white on dark).
        let segs = parse_segments("<mark bg=\"#0f172a\" color=\"#ffffff\">hi</mark>");
        assert_eq!(segs.len(), 1);
        assert!(segs[0].state.mark);
        let white = Color4f::new(1.0, 1.0, 1.0, 1.0);
        assert_eq!(segs[0].state.color, Some(white));

        // Dark pill without explicit text: auto-contrast forces white text.
        let dark = parse_segments("<mark bg=\"#0f172a\">hi</mark>");
        assert_eq!(dark.len(), 1);
        assert_eq!(dark[0].state.color, Some(white));

        // Light pill without explicit text: auto-contrast forces dark text.
        let light = parse_segments("<mark bg=\"#fef08a\">hi</mark>");
        assert_eq!(light.len(), 1);
        assert_eq!(
            light[0].state.color,
            Some(Color4f::new(0.06, 0.09, 0.16, 1.0))
        );

        // Legacy lone `color=` still drives the pill background (compat).
        let legacy = parse_segments("<mark color=\"#fed7aa\">urgent</mark>");
        assert!(legacy[0].state.mark);
    }

    #[test]
    fn test_mark_annotation_spec_resolution() {
        use crate::annotate::AnnotationType;
        // Stroke kinds keep the inherited text color (no pill is painted, so
        // the legacy pill auto-contrast must not fire).
        let segs = parse_segments("<mark annotate=\"circle\">hi</mark>");
        assert_eq!(segs.len(), 1);
        assert!(segs[0].state.color.is_none());
        let spec = segs[0].state.annotation.clone().unwrap();
        assert_eq!(spec.kind, AnnotationType::Circle);
        assert!(spec.enabled);
        assert_eq!(spec.color, Some(Color4f::new(1.0, 1.0, 1.0, 1.0)));
        // Highlight fills default to the pill background (dark text contrast).
        let segs = parse_segments("<mark annotate>hi</mark>");
        let spec = segs[0].state.annotation.clone().unwrap();
        assert_eq!(spec.kind, AnnotationType::Highlight);
        assert_eq!(spec.color, segs[0].state.mark_color);
        assert_eq!(
            segs[0].state.color,
            Some(Color4f::new(0.06, 0.09, 0.16, 1.0))
        );
        // Explicit color wins.
        let segs = parse_segments("<mark annotate=\"underline\" annotate-color=\"#f97316\">hi</mark>");
        let spec = segs[0].state.annotation.clone().unwrap();
        assert_eq!(spec.kind, AnnotationType::Underline);
        assert!((spec.color.unwrap().r - 0.976).abs() < 0.05);
        // A lone `color=` acts as the stroke text color (no pill painted).
        let segs = parse_segments("<mark annotate=\"circle\" color=\"#f97316\">hi</mark>");
        assert!((segs[0].state.color.unwrap().r - 0.976).abs() < 0.05);
        // Opt-out keeps the static pill and blocks inheritance.
        let segs = parse_segments("<mark annotate=\"none\">hi</mark>");
        let spec = segs[0].state.annotation.clone().unwrap();
        assert!(!spec.enabled);
        // No attrs: no annotation (node default may still apply at paint).
        let segs = parse_segments("<mark>hi</mark>");
        assert!(segs[0].state.annotation.is_none());
    }

    #[test]
    fn test_mark_annotation_ranges_split_on_spec_change() {
        let params = TextRenderParams {
            text: "<mark annotate=\"circle\">a</mark><mark annotate=\"box\">b</mark><mark>c</mark>",
            font_family: "Google Sans",
            font_size: 24.0,
            ..Default::default()
        };
        let font_reg = FontRegistry::new();
        let rich = create_rich_paragraph(&params, &font_reg, 600.0);
        assert_eq!(rich.mono_highlights.len(), 3);
        assert!(rich.mono_highlights[0].annotation.as_ref().map_or(false, |s| {
            s.kind == crate::annotate::AnnotationType::Circle
        }));
        assert!(rich.mono_highlights[1].annotation.as_ref().map_or(false, |s| {
            s.kind == crate::annotate::AnnotationType::Box
        }));
        assert!(rich.mono_highlights[2].annotation.is_none());
    }

    #[test]
    fn test_annotate_color_does_not_leak_into_text_color() {
        // `annotate-color=` must not satisfy the legacy `color=` lookup.
        assert!(parse_tag_color("mark annotate=\"circle\" annotate-color=\"#f97316\"").is_none());
        assert!(parse_tag_color("mark color=\"#f97316\"").is_some());
        // Full pipeline: stroke text stays inherited, spec takes the color.
        let segs = parse_segments("<mark annotate=\"circle\" annotate-color=\"#f97316\">hi</mark>");
        assert!(segs[0].state.color.is_none());
        assert!((segs[0].state.annotation.clone().unwrap().color.unwrap().r - 0.976).abs() < 0.05);
    }

    #[test]
    fn test_timing_only_mark_inherits_node_default_kind() {
        use crate::annotate::{AnnotationSpec, AnnotationType};
        let mut def = AnnotationSpec::default();
        def.kind = AnnotationType::Underline;
        def.color = Some(Color4f::new(0.98, 0.8, 0.08, 1.0));
        def.duration = 0.6;
        // Timing-only mark: node kind/style, own `at`.
        let segs = parse_segments_with_default("<mark annotate-at=\"0.5s\">hi</mark>", Some(&def));
        let spec = segs[0].state.annotation.clone().unwrap();
        assert_eq!(spec.kind, AnnotationType::Underline);
        assert_eq!(spec.duration, 0.6);
        assert_eq!(spec.at, 0.5);
        // Stroke inheritance keeps the inherited (white) text: no pill force.
        assert!(segs[0].state.color.is_none());
        // Bare mark under a stroke default also keeps inherited text.
        let segs = parse_segments_with_default("<mark>hi</mark>", Some(&def));
        assert!(segs[0].state.annotation.is_none());
        assert!(segs[0].state.color.is_none());
        // Own type wins over the node default.
        let segs = parse_segments_with_default(
            "<mark annotate=\"box\">hi</mark>",
            Some(&def),
        );
        assert_eq!(
            segs[0].state.annotation.clone().unwrap().kind,
            AnnotationType::Box
        );
    }

    #[test]
    fn test_word_highlight_progression() {
        let segs = parse_segments("Stop manual attendance tracking");
        let base_col = Color4f::new(1.0, 1.0, 1.0, 1.0);
        let hl_col = Color4f::new(0.96, 0.62, 0.04, 1.0);
        let dim_col = Color4f::new(1.0, 1.0, 1.0, 0.35);

        // At progress 0.0, all words are dim
        let wh0 = WordHighlightParams {
            progress: 0.0,
            highlight_color: hl_col,
            dim_color: dim_col,
            cumulative: false,
        };
        let r0 = apply_word_highlights(&segs, &wh0, base_col);
        let word_segs0: Vec<_> = r0.iter().filter(|s| !s.text.trim().is_empty()).collect();
        assert_eq!(word_segs0.len(), 4);
        for s in word_segs0 {
            assert_eq!(s.state.color, Some(dim_col));
        }

        // At progress 0.35 (word 1 "manual" active)
        let wh35 = WordHighlightParams {
            progress: 0.35,
            highlight_color: hl_col,
            dim_color: dim_col,
            cumulative: false,
        };
        let r35 = apply_word_highlights(&segs, &wh35, base_col);
        let word_segs35: Vec<_> = r35.iter().filter(|s| !s.text.trim().is_empty()).collect();
        assert_eq!(word_segs35[0].state.color, Some(base_col)); // "Stop" is spoken
        assert_eq!(word_segs35[1].state.color, Some(hl_col));   // "manual" is current
        assert!(word_segs35[1].state.bold);
        assert_eq!(word_segs35[2].state.color, Some(dim_col));  // "attendance" is future
        assert_eq!(word_segs35[3].state.color, Some(dim_col));  // "tracking" is future

        // At progress 1.0 (all spoken)
        let wh1 = WordHighlightParams {
            progress: 1.0,
            highlight_color: hl_col,
            dim_color: dim_col,
            cumulative: false,
        };
        let r1 = apply_word_highlights(&segs, &wh1, base_col);
        let word_segs1: Vec<_> = r1.iter().filter(|s| !s.text.trim().is_empty()).collect();
        for s in word_segs1 {
            assert_eq!(s.state.color, Some(base_col));
        }
    }

    #[test]
    fn test_paragraph_cache_no_thrash_drop_cleanup_and_reentrancy() {
        use std::cell::Cell;

        let font_reg = FontRegistry::new();
        let params_a = TextRenderParams {
            text: "Cache A text",
            font_family: "sans-serif",
            ..Default::default()
        };
        let params_b = TextRenderParams {
            text: "Cache B text",
            ..Default::default()
        };

        let cache_a = ParagraphCache::new();
        let id_a = cache_a.inner.id;
        let cache_b = ParagraphCache::new();
        let id_b = cache_b.inner.id;

        let key_a = hash_paragraph_key("a", &params_a, 200.0);
        let key_b = hash_paragraph_key("b", &params_b, 200.0);

        // Alternating between two live caches on the same thread must retain both.
        cache_a.with_cached_or_create(key_a, &params_a, &font_reg, 200.0, |_| {});
        cache_b.with_cached_or_create(key_b, &params_b, &font_reg, 200.0, |_| {});

        TL_PARAGRAPH_CACHE.with(|cell| {
            let store = cell.borrow();
            assert!(store.buckets.contains_key(&id_a));
            assert!(store.buckets.contains_key(&id_b));
        });

        // Re-entering ParagraphCache from inside a cached hit callback must not panic.
        let inner_ran = Cell::new(false);
        cache_a.with_cached_or_create(key_a, &params_a, &font_reg, 200.0, |_| {
            cache_b.with_cached_or_create(key_b, &params_b, &font_reg, 200.0, |_| {
                inner_ran.set(true);
            });
        });
        assert!(inner_ran.get());

        // Dropping `cache_a` removes its bucket immediately.
        drop(cache_a);
        TL_PARAGRAPH_CACHE.with(|cell| {
            let store = cell.borrow();
            assert!(!store.buckets.contains_key(&id_a));
            assert!(store.buckets.contains_key(&id_b));
        });
    }

    #[test]
    fn test_static_400_font_at_weight_700_preserves_fallback_glyphs() {
        let Some(fonts_dir) = crate::asset_fonts::resolve_bundled_fonts_dir() else {
            return;
        };
        let static_ttf = fonts_dir.join("Noto_Sans_Symbols_2/NotoSansSymbols2-Regular.ttf");
        let emoji_ttf = fonts_dir.join("Noto_Color_Emoji/NotoColorEmoji-Regular.ttf");
        let var_ttf = fonts_dir.join("Google_Sans/GoogleSans-VariableFont_GRAD,opsz,wght.ttf");
        assert!(static_ttf.exists());
        assert!(emoji_ttf.exists());
        assert!(var_ttf.exists());

        let font_mgr = skia_safe::FontMgr::default();
        let static_tf = font_mgr
            .new_from_data(skia_safe::Data::from_filename(&static_ttf).unwrap(), None)
            .unwrap();
        let emoji_tf = font_mgr
            .new_from_data(skia_safe::Data::from_filename(&emoji_ttf).unwrap(), None)
            .unwrap();

        // Isolated FontCollection containing ONLY our static 400-only font and
        // bundled Noto Color Emoji (no system default font manager). If
        // weight_variation_typeface erroneously triggers variation_collection,
        // Noto Color Emoji is dropped and 🚀 renders as tofu (0 chromatic pixels).
        let mut provider = skia_safe::textlayout::TypefaceFontProvider::new();
        provider.register_typeface(static_tf.clone(), Some("Static400Only"));
        provider.register_typeface(emoji_tf, Some("Noto Color Emoji"));
        let mut coll = skia_safe::textlayout::FontCollection::new();
        coll.set_asset_font_manager(Some(provider.into()));

        {
            let _guard = crate::fonts::font_lock();
            let style_700 = SkFontStyle::new(
                Weight::from(700),
                skia_safe::font_style::Width::NORMAL,
                Slant::Upright,
            );
            assert!(
                weight_variation_typeface(&coll, &["Static400Only", "Noto Color Emoji"], style_700, 700).is_none(),
                "static 400-only font must not produce a weight variation clone"
            );
        }

        let reg = FontRegistry::from_collection(coll);
        let params = TextRenderParams {
            text: "🚀",
            font_family: "Static400Only",
            font_size: 40.0,
            font_weight: 700,
            ..Default::default()
        };
        let rich = create_rich_paragraph(&params, &reg, 300.0);

        let mut surface = skia_safe::surfaces::raster_n32_premul((120, 120)).expect("surface");
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        rich.paragraph.paint(canvas, Point::new(10.0, 10.0));

        let mut pixels = vec![0u8; 120 * 120 * 4];
        let info = skia_safe::ImageInfo::new_n32_premul((120, 120), None);
        assert!(surface.read_pixels(&info, &mut pixels, 120 * 4, (0, 0)));
        let chromatic_pixels = pixels
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[2].abs_diff(px[1]) > 10 || px[1].abs_diff(px[0]) > 10))
            .count();
        assert!(
            chromatic_pixels > 20,
            "fallback color emoji must render chromatic pixels instead of tofu (got {chromatic_pixels})"
        );

        // Also verify weight 400 instantiation works when a variable font's
        // registered default instance is not 400 (e.g., 700).
        let var_tf = font_mgr
            .new_from_data(skia_safe::Data::from_filename(&var_ttf).unwrap(), None)
            .unwrap();
        let wght_tag = skia_safe::FourByteTag::from_chars('w', 'g', 'h', 't');
        let coords = [skia_safe::font_arguments::variation_position::Coordinate {
            axis: wght_tag,
            value: 700.0,
        }];
        let args = skia_safe::FontArguments::new().set_variation_design_position(
            skia_safe::font_arguments::VariationPosition {
                coordinates: &coords,
            },
        );
        if let Some(bold_default_var_tf) = var_tf.clone_with_arguments(&args) {
            if *bold_default_var_tf.font_style().weight() == 700
                && crate::fonts::typeface_has_wght_axis(&bold_default_var_tf)
            {
                let mut var_provider = skia_safe::textlayout::TypefaceFontProvider::new();
                var_provider.register_typeface(bold_default_var_tf, Some("VarBoldDefault"));
                let mut var_coll = skia_safe::textlayout::FontCollection::new();
                var_coll.set_asset_font_manager(Some(var_provider.into()));

                let _guard = crate::fonts::font_lock();
                let instantiated = weight_variation_typeface(
                    &var_coll,
                    &["VarBoldDefault"],
                    SkFontStyle::default(),
                    400,
                );
                let instantiated = instantiated.expect("variable font with 700 default must instantiate 400");
                assert_eq!(*instantiated.font_style().weight(), 400);
            }
        }
    }

    #[test]
    fn test_variation_collection_preserves_bundled_fallback_glyphs() {
        let Some(fonts_dir) = crate::asset_fonts::resolve_bundled_fonts_dir() else {
            return;
        };
        let var_ttf = fonts_dir.join("Google_Sans/GoogleSans-VariableFont_GRAD,opsz,wght.ttf");
        assert!(var_ttf.exists());

        // Use FontRegistry::new() (which populates `bundled_provider` with Noto Color Emoji
        // and registers variable Google Sans) and force the `variation_collection` path via
        // `font_variation_settings`.
        let reg = FontRegistry::new();
        let params = TextRenderParams {
            text: "Hi 🚀",
            font_family: "Google Sans",
            font_size: 40.0,
            font_weight: 700,
            font_variation_settings: Some("'wght' 750"),
            color: skia_safe::Color4f::new(1.0, 1.0, 1.0, 1.0),
            ..Default::default()
        };
        let rich = create_rich_paragraph(&params, &reg, 300.0);

        let mut surface = skia_safe::surfaces::raster_n32_premul((200, 120)).expect("surface");
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        rich.paragraph.paint(canvas, Point::new(10.0, 10.0));

        let mut pixels = vec![0u8; 200 * 120 * 4];
        let info = skia_safe::ImageInfo::new_n32_premul((200, 120), None);
        assert!(surface.read_pixels(&info, &mut pixels, 200 * 4, (0, 0)));
        let chromatic_pixels = pixels
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[2].abs_diff(px[1]) > 10 || px[1].abs_diff(px[0]) > 10))
            .count();
        assert!(
            chromatic_pixels > 20,
            "variation_collection must keep bundled fallback fonts (Noto Color Emoji) alive; got {chromatic_pixels} chromatic pixels"
        );
    }
}
