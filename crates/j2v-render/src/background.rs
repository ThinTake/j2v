use j2v_types::style::{BackgroundClip, MixBlendMode, RepeatAxes, RepeatStyle};
use skia_safe::{
    surfaces, Canvas, Color4f, Image, Paint, PaintStyle, Point, RRect, Rect,
};
use crate::filters::to_skia_blend_mode;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// True when the background paints every pixel of the canvas opaquely.
///
/// An opaque background makes a preceding `clear()` redundant: the fill
/// overwrites the whole canvas anyway. That saves a full-frame memset
/// (~8 MB at 1080p) on every frame.
/// Splits a comma-separated CSS list on top-level commas only — commas
/// inside parens (`linear-gradient(90deg, red, blue)`, `rgba(0,0,0,0.5)`)
/// or quotes (`url("a,b.png")`) never split. Used for `background-image`,
/// `background-size`, `background-position`, and `background-repeat` lists.
pub fn split_background_layers(s: &str) -> Vec<&str> {
    let mut layers = Vec::new();
    let mut depth: i32 = 0;
    let mut quote: Option<char> = None;
    let mut start = 0usize;
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' {
                i += 1; // skip escaped char inside quote
            }
        } else {
            match c {
                '\'' | '"' => quote = Some(c),
                '(' => depth += 1,
                ')' => depth = (depth - 1).max(0),
                ',' if depth == 0 => {
                    let layer = s[start..i].trim();
                    if !layer.is_empty() {
                        layers.push(layer);
                    }
                    start = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    let tail = s[start..].trim();
    if !tail.is_empty() {
        layers.push(tail);
    }
    layers
}

pub fn background_is_opaque(bg: &str) -> bool {
    let layers = split_background_layers(bg);
    if layers.len() > 1 {
        // A fully-covering opaque layer anywhere in the stack makes the
        // composite opaque (scene backgrounds paint layers at full size).
        return layers.iter().any(|layer| background_is_opaque(layer));
    }
    if let Some(spec) = crate::gradient::parse_gradient(bg) {
        return crate::gradient::gradient_is_opaque(&spec);
    }
    // `Color::parse` also understands `transparent` and the named colours,
    // which `from_hex`/`from_rgb_str` alone would reject (and a rejected
    // background used to be painted opaque black).
    j2v_types::values::Color::parse(bg)
        .map(|c| c.a >= 1.0)
        .unwrap_or(false)
}

fn draw_image_tiled(canvas: &Canvas, tile_img: &Image, width: i32, height: i32) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    let tile_w = tile_img.width() as f32;
    let tile_h = tile_img.height() as f32;
    if tile_w <= 0.0 || tile_h <= 0.0 {
        return;
    }
    let mut y = 0.0;
    while y < height as f32 {
        let mut x = 0.0;
        while x < width as f32 {
            canvas.draw_image(tile_img, (x, y), Some(&paint));
            x += tile_w;
        }
        y += tile_h;
    }
}

/// Cache of pre-shaded static backgrounds (gradients).
///
/// Shading a 1080p gradient evaluates every pixel through the raster
/// pipeline (~20 ms/frame at 1920x1080). A scene background is constant
/// for the whole scene, so the shaded result is rendered once into a
/// raster image and blitted afterwards (~2 ms/frame).
///
/// Entries are keyed by `background string + surface size` and evicted in
/// least-recently-used order so a long project never grows the cache
/// without bound (each 1080p entry costs ~8 MB).
#[derive(Clone, Default)]
pub struct BackgroundCache {
    entries: Arc<Mutex<BackgroundCacheInner>>,
}

#[derive(Default)]
struct BackgroundCacheInner {
    /// Insertion-ordered LRU list: index 0 is the most recently used.
    order: Vec<String>,
    images: HashMap<String, Image>,
}

impl BackgroundCache {
    /// Number of shaded backgrounds kept alive at once. Render workers may
    /// be on different scenes at the same time, so the cache holds a few
    /// more entries than there are workers.
    pub const CAPACITY: usize = 8;

    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the shaded background image for `bg` at `width`x`height`,
    /// rendering (and caching) it on first use. Returns `None` when the
    /// background is neither a gradient nor a procedural pattern, in which
    /// case the caller paints it directly (solid colors are a cheap fill).
    pub fn get_or_shaded(&self, bg: &str, width: i32, height: i32) -> Option<Image> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let key = format!("{}|{}x{}", bg, width, height);

        if let Ok(mut inner) = self.entries.lock() {
            if let Some(img) = inner.images.get(&key).cloned() {
                inner.touch(&key);
                return Some(img);
            }
        }

        // Multi-layer scene backgrounds: paint back-to-front (last CSS
        // layer first), each layer at full size.
        let layers = split_background_layers(bg);
        if layers.len() > 1 {
            let mut surface = surfaces::raster_n32_premul((width, height))?;
            {
                let canvas = surface.canvas();
                canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));
                let rect = Rect::from_wh(width as f32, height as f32);
                for layer in layers.iter().rev() {
                    if let Some(spec) = crate::gradient::parse_gradient(layer) {
                        if let Some(shader) = crate::gradient::create_gradient_shader(&spec, rect) {
                            let mut paint = Paint::default();
                            paint.set_shader(shader);
                            paint.set_dither(true);
                            paint.set_anti_alias(true);
                            canvas.draw_rect(rect, &paint);
                        }
                    } else if let Some(tile) = create_procedural_texture(layer)
                        .or_else(|| extract_image_url(Some(layer), None).and_then(|u| create_procedural_texture(&u)))
                    {
                        draw_image_tiled(canvas, &tile, width, height);
                    } else if let Some(c) = j2v_types::values::Color::parse(layer) {
                        let mut paint = Paint::default();
                        paint.set_color4f(Color4f::new(c.r, c.g, c.b, c.a), None);
                        canvas.draw_rect(rect, &paint);
                    }
                }
            }
            let image = surface.image_snapshot();
            if let Ok(mut inner) = self.entries.lock() {
                inner.insert(key, image.clone());
            }
            return Some(image);
        }

        if let Some(tile_img) = create_procedural_texture(bg) {
            let mut surface = surfaces::raster_n32_premul((width, height))?;
            {
                let canvas = surface.canvas();
                canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));
                draw_image_tiled(canvas, &tile_img, width, height);
            }
            let image = surface.image_snapshot();
            if let Ok(mut inner) = self.entries.lock() {
                inner.insert(key, image.clone());
            }
            return Some(image);
        }

        let spec = crate::gradient::parse_gradient(bg)?;

        let rect = Rect::from_wh(width as f32, height as f32);
        let shader = crate::gradient::create_gradient_shader(&spec, rect)?;
        let mut surface = surfaces::raster_n32_premul((width, height))?;
        {
            let canvas = surface.canvas();
            let mut paint = Paint::default();
            paint.set_shader(shader);
            paint.set_dither(true);
            paint.set_anti_alias(true);
            canvas.draw_rect(rect, &paint);
        }
        let image = surface.image_snapshot();

        if let Ok(mut inner) = self.entries.lock() {
            inner.insert(key, image.clone());
        }
        Some(image)
    }

    /// Drops every cached background (e.g. after a font or project change).
    pub fn clear(&self) {
        if let Ok(mut inner) = self.entries.lock() {
            inner.order.clear();
            inner.images.clear();
        }
    }
}

impl BackgroundCacheInner {
    fn touch(&mut self, key: &str) {
        if let Some(pos) = self.order.iter().position(|k| k == key) {
            self.order.remove(pos);
        }
        self.order.insert(0, key.to_string());
    }

    fn insert(&mut self, key: String, image: Image) {
        self.touch(&key);
        self.images.insert(key.clone(), image);
        while self.order.len() > BackgroundCache::CAPACITY {
            if let Some(evicted) = self.order.pop() {
                self.images.remove(&evicted);
            }
        }
    }
}

/// Extracts an image path or URL from `background-image` or `background` properties.
/// Handles `url("...")`, `url('...')`, `url(...)`, procedural patterns
/// (including parameterized `pattern:dots(...)` with spaces/commas), and raw paths.
pub fn extract_image_url(bg_image: Option<&str>, bg: Option<&str>) -> Option<String> {
    if let Some(img_str) = bg_image {
        if let Some(url) = parse_url_token(img_str) {
            return Some(url);
        }
        let trimmed = img_str.trim();
        let lower = trimmed.to_lowercase();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("none")
            && !lower.starts_with("linear-gradient(")
            && !lower.starts_with("radial-gradient(")
            && !lower.starts_with("conic-gradient(")
            && !lower.starts_with("sweep-gradient(")
            && !lower.starts_with("repeating-linear-gradient(")
            && !lower.starts_with("repeating-radial-gradient(")
            && !lower.starts_with("repeating-conic-gradient(")
        {
            return Some(trimmed.to_string());
        }
    }

    if let Some(bg_str) = bg {
        if let Some(url) = parse_url_token(bg_str) {
            return Some(url);
        }
        if let Some(pattern) = extract_pattern_token(bg_str) {
            return Some(pattern);
        }
    }

    None
}

/// Extracts a procedural pattern token (e.g. `pattern:dots(...)`) from a
/// `background` shorthand string, paren-aware so parameterized patterns
/// containing spaces/commas (e.g. `pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0)`)
/// survive intact. A naive `split_whitespace` would truncate at the first space.
fn extract_pattern_token(s: &str) -> Option<String> {
    // Longest first so `pattern:*` wins over bare names.
    const BASES: &[&str] = &[
        "pattern:checkerboard",
        "pattern:blueprint",
        "pattern:stripes",
        "pattern:grid",
        "pattern:dots",
        "checkerboard",
        "blueprint",
        "stripes",
        "grid",
        "dots",
    ];
    let lower = s.to_lowercase();
    let bytes = lower.as_bytes();
    let orig = s.as_bytes();

    let mut best: Option<(usize, usize)> = None;
    for base in BASES {
        let mut search_from = 0;
        while let Some(rel) = lower[search_from..].find(base) {
            let start = search_from + rel;
            let end_base = start + base.len();
            // Boundary checks: don't match inside longer words (e.g. `gridlock`).
            let prev_ok = start == 0
                || matches!(
                    bytes[start - 1],
                    b' ' | b'\t' | b'\n' | b'\r' | b',' | b';' | b'(' | b'"' | b'\''
                );
            let next = bytes.get(end_base).copied().unwrap_or(b' ');
            let next_ok = matches!(next, b' ' | b'\t' | b'\n' | b'\r' | b',' | b';' | b')' | b'(')
                || end_base >= bytes.len();
            // Bare names must not swallow the `pattern:` prefix form twice;
            // `pattern:` variants already matched above, so skip a bare match
            // whose preceding char is `:` (part of `pattern:`).
            let is_bare = !base.starts_with("pattern:");
            let prefix_ok = !is_bare || start == 0 || bytes[start - 1] != b':';
            if prev_ok && next_ok && prefix_ok {
                if best.map_or(true, |(bs, _)| start < bs) {
                    best = Some((start, end_base));
                }
                break;
            }
            search_from = start + 1;
            if search_from >= lower.len() {
                break;
            }
        }
    }

    let (start, end_base) = best?;
    // If followed by `(`, consume the balanced paren group (handles nested
    // `rgba(...)` args). Otherwise the token is the bare name.
    let mut end = end_base;
    if orig.get(end) == Some(&b'(') {
        let mut depth = 0;
        for (i, &b) in orig.iter().enumerate().skip(end) {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
                if depth == 0 {
                    end = i + 1;
                    break;
                }
            }
        }
        // Unbalanced: fall back to the bare name so the caller gets a
        // recognizable token instead of a truncated fragment.
        if depth != 0 {
            end = end_base;
        }
    }
    let mut token = s[start..end].trim().to_string();
    // Strip trailing shorthand separators (`pattern:grid,`).
    while token.ends_with(',') || token.ends_with(';') {
        token.pop();
    }
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn parse_url_token(s: &str) -> Option<String> {
    let trimmed = s.trim();
    let bytes = trimmed.as_bytes();
    let open = (0..bytes.len().saturating_sub(3)).find(|&i| {
        bytes[i].eq_ignore_ascii_case(&b'u')
            && bytes[i + 1].eq_ignore_ascii_case(&b'r')
            && bytes[i + 2].eq_ignore_ascii_case(&b'l')
            && bytes[i + 3] == b'('
    })?;

    let rest = trimmed[open + 4..].trim_start();
    if let Some(quote) = rest.chars().next().filter(|c| *c == '\'' || *c == '"') {
        let after = &rest[quote.len_utf8()..];
        if let Some(end) = after.find(quote) {
            let inner = after[..end].trim();
            if !inner.is_empty() {
                return Some(inner.to_string());
            }
        }
        return None;
    }

    let close = rest.find(')')?;
    let inner = rest[..close].trim();
    if !inner.is_empty() {
        Some(inner.to_string())
    } else {
        None
    }
}

/// Parses or falls back to background-repeat for one layer.
pub fn resolve_background_repeat(
    explicit: Option<&str>,
    bg_str: Option<&str>,
) -> RepeatAxes {
    if let Some(rep) = explicit {
        return RepeatAxes::for_layer(Some(rep), 0);
    }

    if let Some(s) = bg_str {
        let lower = s.to_lowercase();
        if lower.contains("no-repeat") {
            return RepeatAxes {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::NoRepeat,
            };
        } else if lower.contains("repeat-x") {
            return RepeatAxes {
                x: RepeatStyle::Repeat,
                y: RepeatStyle::NoRepeat,
            };
        } else if lower.contains("repeat-y") {
            return RepeatAxes {
                x: RepeatStyle::NoRepeat,
                y: RepeatStyle::Repeat,
            };
        } else if lower.contains("round") {
            return RepeatAxes {
                x: RepeatStyle::Round,
                y: RepeatStyle::Round,
            };
        } else if lower.contains("space") {
            return RepeatAxes {
                x: RepeatStyle::Space,
                y: RepeatStyle::Space,
            };
        } else if lower.contains("repeat") {
            return RepeatAxes::default();
        }
    }

    RepeatAxes::default()
}

/// First layer's blend mode from a canonical `background-blend-mode` list.
pub fn first_blend_mode(css: &str) -> Option<MixBlendMode> {
    let first = css.split(',').next()?;
    MixBlendMode::from_css_str(first.trim())
}

/// Per-layer blend mode from a canonical list (cycling by index).
pub fn blend_mode_for_layer(css: Option<&str>, index: usize) -> Option<MixBlendMode> {
    let css = css?;
    let layers: Vec<&str> = css.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let layer = layers.get(index % layers.len().max(1))?;
    MixBlendMode::from_css_str(layer)
}

/// First layer's clip box from a canonical `background-clip` list.
pub fn first_background_clip(css: &str) -> BackgroundClip {
    clip_for_layer(Some(css), 0)
}

/// Per-layer `background-origin` box (cycling; default `padding-box`,
/// cleanly separate from `background-clip`).
pub fn origin_for_layer(css: Option<&str>, index: usize) -> BackgroundClip {
    let Some(css) = css else {
        return BackgroundClip::PaddingBox;
    };
    let layers: Vec<&str> = css.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let Some(layer) = layers.get(index % layers.len().max(1)) else {
        return BackgroundClip::PaddingBox;
    };
    match BackgroundClip::from_css_str(layer) {
        Some(origin @ (BackgroundClip::BorderBox | BackgroundClip::PaddingBox | BackgroundClip::ContentBox)) => origin,
        _ => BackgroundClip::PaddingBox,
    }
}

/// First layer's origin box from a canonical `background-origin` list.
pub fn first_background_origin(css: &str) -> BackgroundClip {
    origin_for_layer(Some(css), 0)
}

/// Per-layer clip box from a canonical `background-clip` list (cycling).
/// A layer of bare `text` maps to `Text`; `border-area text` maps to
/// `BorderArea` (the text-clip foreground path checks the full list).
pub fn clip_for_layer(css: Option<&str>, index: usize) -> BackgroundClip {
    let Some(css) = css else {
        return BackgroundClip::BorderBox;
    };
    let layers: Vec<&str> = css.split(',').map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let Some(layer) = layers.get(index % layers.len().max(1)) else {
        return BackgroundClip::BorderBox;
    };
    let mut found: Option<BackgroundClip> = None;
    for tok in layer.split_whitespace() {
        match BackgroundClip::from_css_str(tok) {
            Some(BackgroundClip::Text) => {
                if found.is_none() {
                    found = Some(BackgroundClip::Text);
                }
            }
            Some(clip) => found = Some(clip),
            None => {}
        }
    }
    found.unwrap_or(BackgroundClip::BorderBox)
}

/// Computes `(start, size)` tile placements along one axis for a repeat
/// style. `space` distributes whole tiles flush to both edges with even
/// gaps (a single tile honors the position offset); `round` scales the
/// tile size so an integer count fits the box exactly.
pub fn tile_axis_positions(
    box_start: f32,
    box_len: f32,
    tile_len: f32,
    pos: f32,
    style: RepeatStyle,
) -> Vec<(f32, f32)> {
    const MAX_TILES_PER_AXIS: usize = 4096;
    if box_len <= 0.0 || tile_len <= 0.0 || !tile_len.is_finite() {
        return Vec::new();
    }
    match style {
        RepeatStyle::NoRepeat => vec![(box_start + pos, tile_len)],
        RepeatStyle::Repeat => {
            let rem = pos.rem_euclid(tile_len);
            let mut start = box_start + if rem == 0.0 { 0.0 } else { rem - tile_len };
            let mut out = Vec::new();
            while start < box_start + box_len && out.len() < MAX_TILES_PER_AXIS {
                out.push((start, tile_len));
                start += tile_len;
            }
            out
        }
        RepeatStyle::Space => {
            let count = (box_len / tile_len).floor();
            if count < 2.0 {
                return vec![(box_start + pos, tile_len)];
            }
            let count = count.min(MAX_TILES_PER_AXIS as f32) as usize;
            let gap = (box_len - count as f32 * tile_len) / (count - 1) as f32;
            (0..count)
                .map(|i| (box_start + i as f32 * (tile_len + gap), tile_len))
                .collect()
        }
        RepeatStyle::Round => {
            let count = (box_len / tile_len).round().max(1.0);
            let count = count.min(MAX_TILES_PER_AXIS as f32) as usize;
            let scaled = box_len / count as f32;
            (0..count)
                .map(|i| (box_start + i as f32 * scaled, scaled))
                .collect()
        }
    }
}

/// Calculates destination tile size (tile_w, tile_h) from CSS background-size.
///
/// Supports:
/// - `"cover"`: scales proportionally so the image completely covers the box.
/// - `"contain"`: scales proportionally so the image fits entirely within the box.
/// - `"auto"`: intrinsic image size.
/// - Explicit lengths/percentages: `"100px 100px"`, `"50% auto"`, `"auto 60px"`, `"80px"`.
pub fn parse_background_size(
    size_str: Option<&str>,
    box_w: f32,
    box_h: f32,
    img_w: f32,
    img_h: f32,
) -> (f32, f32) {
    if img_w <= 0.0 || img_h <= 0.0 || box_w <= 0.0 || box_h <= 0.0 {
        return (img_w, img_h);
    }

    let s = match size_str {
        Some(s) if !s.trim().is_empty() => s.trim().to_lowercase(),
        _ => return (img_w, img_h),
    };

    match s.as_str() {
        "cover" => {
            let scale = (box_w / img_w).max(box_h / img_h);
            (img_w * scale, img_h * scale)
        }
        "contain" => {
            let scale = (box_w / img_w).min(box_h / img_h);
            (img_w * scale, img_h * scale)
        }
        "auto" => (img_w, img_h),
        _ => {
            let parts: Vec<&str> = s.split_whitespace().collect();
            if parts.len() == 1 {
                let w = parse_size_dim(parts[0], box_w, img_w);
                let h = img_h * (w / img_w);
                (w, h)
            } else if parts.len() >= 2 {
                let w_opt = parse_dim_or_auto(parts[0], box_w);
                let h_opt = parse_dim_or_auto(parts[1], box_h);
                match (w_opt, h_opt) {
                    (Some(w), Some(h)) => (w, h),
                    (Some(w), None) => (w, img_h * (w / img_w)),
                    (None, Some(h)) => (img_w * (h / img_h), h),
                    (None, None) => (img_w, img_h),
                }
            } else {
                (img_w, img_h)
            }
        }
    }
}

fn parse_size_dim(token: &str, container_size: f32, fallback: f32) -> f32 {
    let t = token.trim();
    if let Some(pct) = t.strip_suffix('%') {
        pct.trim()
            .parse::<f32>()
            .ok()
            .map(|p| container_size * (p / 100.0))
            .unwrap_or(fallback)
    } else if let Some(px) = t.strip_suffix("px") {
        px.trim().parse::<f32>().ok().unwrap_or(fallback)
    } else {
        t.parse::<f32>().ok().unwrap_or(fallback)
    }
}

fn parse_dim_or_auto(token: &str, container_size: f32) -> Option<f32> {
    let t = token.trim();
    if t.eq_ignore_ascii_case("auto") {
        None
    } else if let Some(pct) = t.strip_suffix('%') {
        pct.trim()
            .parse::<f32>()
            .ok()
            .map(|p| container_size * (p / 100.0))
    } else if let Some(px) = t.strip_suffix("px") {
        px.trim().parse::<f32>().ok()
    } else {
        t.parse::<f32>().ok()
    }
}

/// Calculates offset (offset_x, offset_y) relative to container origin.
///
/// Follows CSS background-position rules:
/// - Percentage $P$: `offset = (container_size - tile_size) * (P / 100)`
/// - Pixels: `offset = px`
/// - Keywords: `center`, `top`, `bottom`, `left`, `right`
pub fn parse_background_position(
    pos_str: Option<&str>,
    box_w: f32,
    box_h: f32,
    tile_w: f32,
    tile_h: f32,
) -> (f32, f32) {
    let s = match pos_str {
        Some(s) if !s.trim().is_empty() => s.trim().to_lowercase(),
        _ => return (0.0, 0.0),
    };

    let owned: Vec<String> = split_position_tokens(&s);
    let parts: Vec<&str> = owned.iter().map(|p| p.as_str()).collect();
    if parts.len() == 1 {
        match parts[0] {
            "center" => ((box_w - tile_w) * 0.5, ((box_h - tile_h) * 0.5)),
            "top" => ((box_w - tile_w) * 0.5, 0.0),
            "bottom" => ((box_w - tile_w) * 0.5, box_h - tile_h),
            "left" => (0.0, (box_h - tile_h) * 0.5),
            "right" => (box_w - tile_w, (box_h - tile_h) * 0.5),
            _ => {
                let x = parse_pos_coord(parts[0], box_w, tile_w);
                (x, (box_h - tile_h) * 0.5)
            }
        }
    } else if parts.len() >= 2 {
        let p0 = parts[0];
        let p1 = parts[1];
        if p0 == "top" || p0 == "bottom" {
            let y = parse_pos_coord(p0, box_h, tile_h);
            let x = parse_pos_coord(p1, box_w, tile_w);
            (x, y)
        } else {
            let x = parse_pos_coord(p0, box_w, tile_w);
            let y = parse_pos_coord(p1, box_h, tile_h);
            (x, y)
        }
    } else {
        (0.0, 0.0)
    }
}

/// Splits a position value on top-level whitespace (paren-aware so
/// `calc(100% - 10px)` stays one token).
fn split_position_tokens(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    for ch in s.chars() {
        match quote {
            Some(q) => {
                cur.push(ch);
                if ch == q {
                    quote = None;
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    cur.push(ch);
                }
                '(' => {
                    depth += 1;
                    cur.push(ch);
                }
                ')' => {
                    depth -= 1;
                    cur.push(ch);
                }
                c if c.is_whitespace() && depth == 0 => {
                    if !cur.trim().is_empty() {
                        out.push(cur.trim().to_string());
                        cur.clear();
                    }
                }
                c => cur.push(c),
            },
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Evaluates a simple mixed `calc()` position term (`100% - 10px`,
/// `10px + 5%`) against the CSS percentage position formula. Other units
/// were resolved to px by the computed pass.
fn eval_calc_position(inner: &str, container_size: f32, tile_size: f32) -> Option<f32> {
    let mut pct = 0.0f32;
    let mut px = 0.0f32;
    let mut sign = 1.0f32;
    let mut term = String::new();
    let flush = |term: &str, sign: f32, pct: &mut f32, px: &mut f32| -> bool {
        let t = term.trim();
        if t.is_empty() {
            return true;
        }
        if let Some(p) = t.strip_suffix('%') {
            match p.trim().parse::<f32>() {
                Ok(v) => {
                    *pct += sign * v;
                    true
                }
                Err(_) => false,
            }
        } else if let Some(p) = t.strip_suffix("px") {
            match p.trim().parse::<f32>() {
                Ok(v) => {
                    *px += sign * v;
                    true
                }
                Err(_) => false,
            }
        } else {
            match t.parse::<f32>() {
                Ok(v) => {
                    *px += sign * v;
                    true
                }
                Err(_) => false,
            }
        }
    };
    for ch in inner.chars() {
        match ch {
            '+' | '-' => {
                if !flush(&term, sign, &mut pct, &mut px) {
                    return None;
                }
                term.clear();
                sign = if ch == '-' { -1.0 } else { 1.0 };
            }
            c => term.push(c),
        }
    }
    if !flush(&term, sign, &mut pct, &mut px) {
        return None;
    }
    Some((container_size - tile_size) * (pct / 100.0) + px)
}

fn parse_pos_coord(token: &str, container_size: f32, tile_size: f32) -> f32 {
    let t = token.trim();
    match t {
        "left" | "top" | "x-start" | "y-start" => 0.0,
        "center" => (container_size - tile_size) * 0.5,
        "right" | "bottom" | "x-end" | "y-end" => container_size - tile_size,
        _ => {
            if t.to_ascii_lowercase().starts_with("calc(") && t.ends_with(')') {
                return eval_calc_position(&t[5..t.len() - 1], container_size, tile_size)
                    .unwrap_or(0.0);
            }
            if let Some(pct) = t.strip_suffix('%') {
                if let Ok(p) = pct.trim().parse::<f32>() {
                    (container_size - tile_size) * (p / 100.0)
                } else {
                    0.0
                }
            } else if let Some(px) = t.strip_suffix("px") {
                px.trim().parse::<f32>().unwrap_or(0.0)
            } else {
                t.parse::<f32>().unwrap_or(0.0)
            }
        }
    }
}

fn parse_pattern_signature(name: &str) -> (String, Vec<String>) {
    let trimmed = name.trim();
    if let Some(open) = trimmed.find('(') {
        if let Some(close) = trimmed.rfind(')') {
            if close > open {
                let base = trimmed[..open].trim().to_lowercase();
                let inner = &trimmed[open + 1..close];
                let mut args = Vec::new();
                let mut current = String::new();
                let mut depth = 0;
                for c in inner.chars() {
                    match c {
                        '(' => {
                            depth += 1;
                            current.push(c);
                        }
                        ')' => {
                            if depth > 0 { depth -= 1; }
                            current.push(c);
                        }
                        ',' if depth == 0 => {
                            let arg = strip_pattern_arg(&current);
                            if !arg.is_empty() {
                                args.push(arg);
                            }
                            current.clear();
                        }
                        _ => current.push(c),
                    }
                }
                let arg = strip_pattern_arg(&current);
                if !arg.is_empty() {
                    args.push(arg);
                }
                return (base, args);
            }
        }
    }
    (trimmed.to_lowercase(), Vec::new())
}

/// Trims whitespace and surrounding single/double quotes from a pattern
/// argument so `pattern:dots('#000000', 1.5, 32)` and
/// `pattern:grid("rgba(0,0,0,0.1)")` parse instead of falling back.
fn strip_pattern_arg(arg: &str) -> String {
    arg.trim()
        .trim_matches(|c| c == '\'' || c == '"')
        .trim()
        .to_string()
}

/// Returns true when `name` is a procedural pattern spec (bare or
/// `pattern:`-prefixed, with or without `(args)`). Used to avoid painting
/// an opaque black fallback for unrenderable pattern strings.
pub fn is_procedural_pattern(name: &str) -> bool {
    let (base, _) = parse_pattern_signature(name);
    matches!(
        base.as_str(),
        "pattern:grid"
            | "grid"
            | "pattern:checkerboard"
            | "checkerboard"
            | "pattern:dots"
            | "dots"
            | "pattern:blueprint"
            | "blueprint"
            | "pattern:stripes"
            | "stripes"
    )
}

/// Creates procedural in-memory patterns for high-tech HUDs, grids, blueprints, and textures.
/// Supports parameterized color, sizing, and stroke width (e.g. `pattern:dots(#000000, 1.5, 28)` or `pattern:grid(rgba(0,0,0,0.08))`).
pub fn create_procedural_texture(name: &str) -> Option<Image> {
    let (base_name, args) = parse_pattern_signature(name);
    match base_name.as_str() {
        "pattern:grid" | "grid" => {
            let mut color = Color4f::new(1.0, 1.0, 1.0, 0.25);
            let mut stroke_width = 1.5f32;
            let mut size = 40.0f32;

            if let Some(arg) = args.get(0) {
                if let Some(c) = j2v_types::values::Color::parse(arg) {
                    color = Color4f::new(c.r, c.g, c.b, c.a);
                }
            }
            if let Some(arg) = args.get(1) {
                if let Ok(w) = arg.parse::<f32>() {
                    stroke_width = w;
                }
            }
            if let Some(arg) = args.get(2) {
                if let Ok(s) = arg.parse::<f32>() {
                    size = s.max(4.0);
                }
            }

            let sz_i = size.round().max(4.0) as i32;
            let mut surface = surfaces::raster_n32_premul((sz_i, sz_i))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(color, None);
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(stroke_width);
            paint.set_anti_alias(true);

            let half = size / 2.0;
            canvas.draw_rect(Rect::from_xywh(0.0, 0.0, size, size), &paint);
            canvas.draw_line(Point::new(0.0, half), Point::new(size, half), &paint);
            canvas.draw_line(Point::new(half, 0.0), Point::new(half, size), &paint);
            Some(surface.image_snapshot())
        }
        "pattern:checkerboard" | "checkerboard" => {
            let mut color = Color4f::new(1.0, 1.0, 1.0, 0.2);
            let mut size = 32.0f32;

            if let Some(arg) = args.get(0) {
                if let Some(c) = j2v_types::values::Color::parse(arg) {
                    color = Color4f::new(c.r, c.g, c.b, c.a);
                }
            }
            if let Some(arg) = args.get(1) {
                if let Ok(s) = arg.parse::<f32>() {
                    size = s.max(4.0);
                }
            }

            let sz_i = size.round().max(4.0) as i32;
            let mut surface = surfaces::raster_n32_premul((sz_i, sz_i))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(color, None);
            paint.set_style(PaintStyle::Fill);

            let half = size / 2.0;
            canvas.draw_rect(Rect::from_xywh(0.0, 0.0, half, half), &paint);
            canvas.draw_rect(Rect::from_xywh(half, half, half, half), &paint);
            Some(surface.image_snapshot())
        }
        "pattern:dots" | "dots" => {
            let mut color = Color4f::new(1.0, 1.0, 1.0, 0.3);
            let mut radius = 2.0f32;
            let mut size = 24.0f32;

            if let Some(arg) = args.get(0) {
                if let Some(c) = j2v_types::values::Color::parse(arg) {
                    color = Color4f::new(c.r, c.g, c.b, c.a);
                }
            }
            if let Some(arg) = args.get(1) {
                if let Ok(r) = arg.parse::<f32>() {
                    radius = r.max(0.5);
                }
            }
            if let Some(arg) = args.get(2) {
                if let Ok(s) = arg.parse::<f32>() {
                    size = s.max(4.0);
                }
            }

            let sz_i = size.round().max(4.0) as i32;
            let mut surface = surfaces::raster_n32_premul((sz_i, sz_i))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(color, None);
            paint.set_style(PaintStyle::Fill);
            paint.set_anti_alias(true);

            let half = size / 2.0;
            canvas.draw_circle(Point::new(half, half), radius, &paint);
            Some(surface.image_snapshot())
        }
        "pattern:blueprint" | "blueprint" => {
            let mut main_color = Color4f::new(0.2, 0.8, 1.0, 0.35);
            let mut sub_color = Color4f::new(0.2, 0.8, 1.0, 0.12);

            if let Some(arg) = args.get(0) {
                if let Some(c) = j2v_types::values::Color::parse(arg) {
                    main_color = Color4f::new(c.r, c.g, c.b, c.a * 0.35);
                    sub_color = Color4f::new(c.r, c.g, c.b, c.a * 0.12);
                }
            }

            let mut surface = surfaces::raster_n32_premul((50, 50))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut sub_paint = Paint::default();
            sub_paint.set_color4f(sub_color, None);
            sub_paint.set_style(PaintStyle::Stroke);
            sub_paint.set_stroke_width(1.0);

            canvas.draw_line(Point::new(25.0, 0.0), Point::new(25.0, 50.0), &sub_paint);
            canvas.draw_line(Point::new(0.0, 25.0), Point::new(50.0, 25.0), &sub_paint);

            let mut main_paint = Paint::default();
            main_paint.set_color4f(main_color, None);
            main_paint.set_style(PaintStyle::Stroke);
            main_paint.set_stroke_width(1.5);

            canvas.draw_line(Point::new(0.0, 0.0), Point::new(50.0, 0.0), &main_paint);
            canvas.draw_line(Point::new(0.0, 0.0), Point::new(0.0, 50.0), &main_paint);
            Some(surface.image_snapshot())
        }
        "pattern:stripes" | "stripes" => {
            let mut color = Color4f::new(1.0, 1.0, 1.0, 0.15);
            let mut stroke_width = 6.0f32;
            let mut size = 32.0f32;

            if let Some(arg) = args.get(0) {
                if let Some(c) = j2v_types::values::Color::parse(arg) {
                    color = Color4f::new(c.r, c.g, c.b, c.a);
                }
            }
            if let Some(arg) = args.get(1) {
                if let Ok(w) = arg.parse::<f32>() {
                    stroke_width = w;
                }
            }
            if let Some(arg) = args.get(2) {
                if let Ok(s) = arg.parse::<f32>() {
                    size = s.max(4.0);
                }
            }

            let sz_i = size.round().max(4.0) as i32;
            let mut surface = surfaces::raster_n32_premul((sz_i, sz_i))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(color, None);
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(stroke_width);
            paint.set_anti_alias(true);

            let offset = size * 0.25;
            canvas.draw_line(Point::new(-offset, offset), Point::new(offset, -offset), &paint);
            canvas.draw_line(Point::new(0.0, size), Point::new(size, 0.0), &paint);
            canvas.draw_line(Point::new(size - offset, size + offset), Point::new(size + offset, size - offset), &paint);
            Some(surface.image_snapshot())
        }
        _ => None,
    }
}

/// Renders a background image or texture pattern onto the Skia canvas.
pub fn render_background_texture(
    canvas: &Canvas,
    rect: Rect,
    rrect: RRect,
    image: &Image,
    bg_size_str: Option<&str>,
    bg_pos_str: Option<&str>,
    repeat: RepeatAxes,
    blend_mode: Option<MixBlendMode>,
    sampling: skia_safe::SamplingOptions,
) {
    let img_w = image.width() as f32;
    let img_h = image.height() as f32;
    if img_w <= 0.0 || img_h <= 0.0 || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let (tile_w, tile_h) = parse_background_size(bg_size_str, rect.width(), rect.height(), img_w, img_h);
    if tile_w <= 0.0 || tile_h <= 0.0 {
        return;
    }

    let (pos_x, pos_y) = parse_background_position(bg_pos_str, rect.width(), rect.height(), tile_w, tile_h);

    canvas.save();
    canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);

    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if let Some(mode) = blend_mode {
        paint.set_blend_mode(to_skia_blend_mode(mode));
    }

    let src_rect = Rect::from_wh(img_w, img_h);

    let xs = tile_axis_positions(rect.left(), rect.width(), tile_w, pos_x, repeat.x);
    let ys = tile_axis_positions(rect.top(), rect.height(), tile_h, pos_y, repeat.y);
    for (y, th) in &ys {
        for (x, tw) in &xs {
            let dest_rect = Rect::from_xywh(*x, *y, *tw, *th);
            canvas.draw_image_rect_with_sampling_options(
                image,
                Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                dest_rect,
                sampling,
                &paint,
            );
        }
    }

    canvas.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_image_url() {
        assert_eq!(
            extract_image_url(Some("url('https://example.com/bg.png')"), None),
            Some("https://example.com/bg.png".to_string())
        );
        assert_eq!(
            extract_image_url(Some("url(\"grid.png\")"), None),
            Some("grid.png".to_string())
        );
        assert_eq!(
            extract_image_url(Some("pattern:grid"), None),
            Some("pattern:grid".to_string())
        );
        assert_eq!(
            extract_image_url(None, Some("linear-gradient(90deg, #fff, #000)")),
            None
        );
        assert_eq!(
            extract_image_url(None, Some("url('pattern.png') no-repeat center")),
            Some("pattern.png".to_string())
        );
        assert_eq!(
            extract_image_url(Some("URL(\"data:image/png;base64,AA==\")"), None),
            Some("data:image/png;base64,AA==".to_string())
        );
    }

    #[test]
    fn test_extract_parameterized_pattern_with_spaces() {
        // Parameterized patterns contain spaces/commas and must not truncate.
        assert_eq!(
            extract_image_url(
                None,
                Some("pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0)")
            ),
            Some("pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0)".to_string())
        );
        assert_eq!(
            extract_image_url(
                None,
                Some("pattern:dots(rgba(15,23,42,0.08), 2.0, 32.0)")
            ),
            Some("pattern:dots(rgba(15,23,42,0.08), 2.0, 32.0)".to_string())
        );
        assert_eq!(
            extract_image_url(None, Some("pattern:grid(#000000, 1.0, 50.0)")),
            Some("pattern:grid(#000000, 1.0, 50.0)".to_string())
        );
        // Pattern embedded in a background shorthand with position/repeat.
        assert_eq!(
            extract_image_url(
                None,
                Some("pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0) no-repeat center")
            ),
            Some("pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0)".to_string())
        );
        // Bare names still resolve.
        assert_eq!(
            extract_image_url(None, Some("dots")),
            Some("dots".to_string())
        );
        // Non-pattern backgrounds still return None.
        assert_eq!(extract_image_url(None, Some("red")), None);
        assert_eq!(
            extract_image_url(None, Some("linear-gradient(90deg, #fff, #000)")),
            None
        );
    }

    #[test]
    fn test_pattern_quoted_args_and_bare_guard() {
        // Quoted color args strip quotes instead of falling back to defaults.
        let (base, args) = parse_pattern_signature("pattern:dots('#000000', 1.5, 32)");
        assert_eq!(base, "pattern:dots");
        assert_eq!(args, vec!["#000000".to_string(), "1.5".to_string(), "32".to_string()]);
        let (base2, args2) = parse_pattern_signature("pattern:grid(\"rgba(0,0,0,0.1)\")");
        assert_eq!(base2, "pattern:grid");
        assert_eq!(args2, vec!["rgba(0,0,0,0.1)".to_string()]);
        assert!(create_procedural_texture("pattern:dots('#000000', 1.5, 32)").is_some());
        assert!(create_procedural_texture("pattern:grid(\"rgba(0,0,0,0.1)\")").is_some());
        // Bare names count as patterns so the scene guard never paints black.
        assert!(is_procedural_pattern("dots"));
        assert!(is_procedural_pattern("grid"));
        assert!(is_procedural_pattern("pattern:dots(rgba(1,2,3,0.5), 2, 24)"));
        assert!(!is_procedural_pattern("red"));
        assert!(!is_procedural_pattern("linear-gradient(90deg, #fff, #000)"));
    }

    #[test]
    fn test_quoted_url_with_parentheses_is_not_truncated() {
        assert_eq!(
            extract_image_url(
                Some("url(\"data:image/svg+xml,%3Csvg%20viewBox%3D'0)%3E%3C/svg%3E\")"),
                None
            ),
            Some("data:image/svg+xml,%3Csvg%20viewBox%3D'0)%3E%3C/svg%3E".to_string())
        );
        assert_eq!(
            extract_image_url(Some("url('a)b.png')"), None),
            Some("a)b.png".to_string())
        );
    }

    #[test]
    fn test_parse_background_size() {
        // cover
        let (w, h) = parse_background_size(Some("cover"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((w, h), (200.0, 200.0));

        // contain
        let (w, h) = parse_background_size(Some("contain"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((w, h), (100.0, 100.0));

        // explicit px
        let (w, h) = parse_background_size(Some("80px 40px"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((w, h), (80.0, 40.0));

        // explicit percent
        let (w, h) = parse_background_size(Some("50% 50%"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((w, h), (100.0, 50.0));

        // single value auto height
        let (w, h) = parse_background_size(Some("100px"), 200.0, 100.0, 50.0, 25.0);
        assert_eq!((w, h), (100.0, 50.0));
    }

    #[test]
    fn test_parse_background_position() {
        // center
        let (x, y) = parse_background_position(Some("center"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((x, y), (75.0, 25.0));

        // top right
        let (x, y) = parse_background_position(Some("top right"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((x, y), (150.0, 0.0));

        // percentages 50% 50%
        let (x, y) = parse_background_position(Some("50% 50%"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((x, y), (75.0, 25.0));

        // explicit px
        let (x, y) = parse_background_position(Some("20px 30px"), 200.0, 100.0, 50.0, 50.0);
        assert_eq!((x, y), (20.0, 30.0));
    }

    #[test]
    fn test_procedural_textures() {
        assert!(create_procedural_texture("pattern:grid").is_some());
        assert!(create_procedural_texture("pattern:dots").is_some());
        assert!(create_procedural_texture("pattern:blueprint").is_some());
        assert!(create_procedural_texture("pattern:stripes").is_some());
        assert!(create_procedural_texture("pattern:dots(rgba(15, 23, 42, 0.08), 2.0, 32.0)").is_some());
        assert!(create_procedural_texture("pattern:grid(#000000, 1.0, 50.0)").is_some());
        assert!(create_procedural_texture("pattern:checkerboard(#112233, 20.0)").is_some());
        assert!(create_procedural_texture("pattern:stripes(#445566, 3.0, 24.0)").is_some());
        assert!(create_procedural_texture("unknown").is_none());
    }

    #[test]
    fn test_split_background_layers_top_level_commas_only() {
        assert_eq!(
            split_background_layers("linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5)), linear-gradient(#0000ff, #0000ff)"),
            vec![
                "linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5))",
                "linear-gradient(#0000ff, #0000ff)",
            ]
        );
        assert_eq!(split_background_layers("pattern:grid"), vec!["pattern:grid"]);
        assert_eq!(
            split_background_layers("url(\"a,b.png\"), url('c,d.png'), pattern:dots(rgba(1,2,3,0.5), 2, 24)"),
            vec!["url(\"a,b.png\")", "url('c,d.png')", "pattern:dots(rgba(1,2,3,0.5), 2, 24)"]
        );
        assert_eq!(split_background_layers("  cover ,  contain "), vec!["cover", "contain"]);
        assert!(split_background_layers("").is_empty());
        assert!(background_is_opaque("linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5)), linear-gradient(#0000ff, #0000ff)"));
        assert!(!background_is_opaque("linear-gradient(rgba(255,0,0,0.5), rgba(255,0,0,0.5))"));
    }

    #[test]
    fn test_background_opacity_handles_transparent_and_named_colours() {
        // Transparent backgrounds must not skip the clear: they rely on it.
        assert!(!background_is_opaque("transparent"));
        assert!(!background_is_opaque("none"));
        assert!(!background_is_opaque("#11223300"));
        assert!(!background_is_opaque("rgba(10, 20, 30, 0)"));
        // Named colours used to be treated as unparseable (and painted black).
        assert!(background_is_opaque("red"));
        assert!(background_is_opaque("white"));
        assert!(background_is_opaque("#112233"));
        assert!(background_is_opaque("rgb(1, 2, 3)"));
        // Gradients depend on their stops.
        assert!(background_is_opaque("linear-gradient(90deg, #000, #fff)"));
        assert!(!background_is_opaque("linear-gradient(90deg, #0000, #0000)"));
    }
}
