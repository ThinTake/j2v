use j2v_types::style::{BackgroundRepeat, MixBlendMode};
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
pub fn background_is_opaque(bg: &str) -> bool {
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
    /// background is not a gradient, in which case the caller paints it
    /// directly (solid colors are a cheap fill).
    pub fn get_or_shaded(&self, bg: &str, width: i32, height: i32) -> Option<Image> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let spec = crate::gradient::parse_gradient(bg)?;
        let key = format!("{}|{}x{}", bg, width, height);

        if let Ok(mut inner) = self.entries.lock() {
            if let Some(img) = inner.images.get(&key).cloned() {
                inner.touch(&key);
                return Some(img);
            }
        }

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
/// Handles `url("...")`, `url('...')`, `url(...)`, and raw paths.
pub fn extract_image_url(bg_image: Option<&str>, bg: Option<&str>) -> Option<String> {
    if let Some(img_str) = bg_image {
        if let Some(url) = parse_url_token(img_str) {
            return Some(url);
        }
        let trimmed = img_str.trim();
        if !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("none")
            && !trimmed.starts_with("linear-gradient(")
            && !trimmed.starts_with("radial-gradient(")
            && !trimmed.starts_with("conic-gradient(")
            && !trimmed.starts_with("sweep-gradient(")
        {
            return Some(trimmed.to_string());
        }
    }

    if let Some(bg_str) = bg {
        if let Some(url) = parse_url_token(bg_str) {
            return Some(url);
        }
    }

    None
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

/// Parses or falls back to background-repeat.
pub fn resolve_background_repeat(
    explicit: Option<BackgroundRepeat>,
    bg_str: Option<&str>,
) -> BackgroundRepeat {
    if let Some(rep) = explicit {
        return rep;
    }

    if let Some(s) = bg_str {
        let lower = s.to_lowercase();
        if lower.contains("no-repeat") {
            return BackgroundRepeat::NoRepeat;
        } else if lower.contains("repeat-x") {
            return BackgroundRepeat::RepeatX;
        } else if lower.contains("repeat-y") {
            return BackgroundRepeat::RepeatY;
        } else if lower.contains("repeat") {
            return BackgroundRepeat::Repeat;
        }
    }

    BackgroundRepeat::Repeat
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

    let parts: Vec<&str> = s.split_whitespace().collect();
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

fn parse_pos_coord(token: &str, container_size: f32, tile_size: f32) -> f32 {
    let t = token.trim();
    match t {
        "left" | "top" => 0.0,
        "center" => (container_size - tile_size) * 0.5,
        "right" | "bottom" => container_size - tile_size,
        _ => {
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

/// Creates procedural in-memory patterns for high-tech HUDs, grids, blueprints, and textures.
pub fn create_procedural_texture(name: &str) -> Option<Image> {
    let lower = name.trim().to_lowercase();
    match lower.as_str() {
        "pattern:grid" | "grid" => {
            // 40x40 grid tile with border and center crosshair
            let mut surface = surfaces::raster_n32_premul((40, 40))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.25), None);
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(1.5);

            canvas.draw_rect(Rect::from_xywh(0.0, 0.0, 40.0, 40.0), &paint);
            canvas.draw_line(Point::new(0.0, 20.0), Point::new(40.0, 20.0), &paint);
            canvas.draw_line(Point::new(20.0, 0.0), Point::new(20.0, 40.0), &paint);
            Some(surface.image_snapshot())
        }
        "pattern:checkerboard" | "checkerboard" => {
            // 32x32 checkerboard tile
            let mut surface = surfaces::raster_n32_premul((32, 32))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.2), None);
            paint.set_style(PaintStyle::Fill);

            canvas.draw_rect(Rect::from_xywh(0.0, 0.0, 16.0, 16.0), &paint);
            canvas.draw_rect(Rect::from_xywh(16.0, 16.0, 16.0, 16.0), &paint);
            Some(surface.image_snapshot())
        }
        "pattern:dots" | "dots" => {
            // 24x24 dot matrix tile
            let mut surface = surfaces::raster_n32_premul((24, 24))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.3), None);
            paint.set_style(PaintStyle::Fill);
            paint.set_anti_alias(true);

            canvas.draw_circle(Point::new(12.0, 12.0), 2.0, &paint);
            Some(surface.image_snapshot())
        }
        "pattern:blueprint" | "blueprint" => {
            // 50x50 blueprint tile with primary and sub-grid lines
            let mut surface = surfaces::raster_n32_premul((50, 50))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut sub_paint = Paint::default();
            sub_paint.set_color4f(Color4f::new(0.2, 0.8, 1.0, 0.12), None);
            sub_paint.set_style(PaintStyle::Stroke);
            sub_paint.set_stroke_width(1.0);

            canvas.draw_line(Point::new(25.0, 0.0), Point::new(25.0, 50.0), &sub_paint);
            canvas.draw_line(Point::new(0.0, 25.0), Point::new(50.0, 25.0), &sub_paint);

            let mut main_paint = Paint::default();
            main_paint.set_color4f(Color4f::new(0.2, 0.8, 1.0, 0.35), None);
            main_paint.set_style(PaintStyle::Stroke);
            main_paint.set_stroke_width(1.5);

            canvas.draw_line(Point::new(0.0, 0.0), Point::new(50.0, 0.0), &main_paint);
            canvas.draw_line(Point::new(0.0, 0.0), Point::new(0.0, 50.0), &main_paint);
            Some(surface.image_snapshot())
        }
        "pattern:stripes" | "stripes" => {
            // 32x32 diagonal 45deg stripes
            let mut surface = surfaces::raster_n32_premul((32, 32))?;
            let canvas = surface.canvas();
            canvas.clear(Color4f::new(0.0, 0.0, 0.0, 0.0));

            let mut paint = Paint::default();
            paint.set_color4f(Color4f::new(1.0, 1.0, 1.0, 0.15), None);
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(6.0);

            canvas.draw_line(Point::new(-8.0, 8.0), Point::new(8.0, -8.0), &paint);
            canvas.draw_line(Point::new(0.0, 32.0), Point::new(32.0, 0.0), &paint);
            canvas.draw_line(Point::new(24.0, 40.0), Point::new(40.0, 24.0), &paint);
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
    repeat: BackgroundRepeat,
    blend_mode: Option<MixBlendMode>,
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

    match repeat {
        BackgroundRepeat::NoRepeat => {
            let dest_x = rect.left() + pos_x;
            let dest_y = rect.top() + pos_y;
            let dest_rect = Rect::from_xywh(dest_x, dest_y, tile_w, tile_h);
            canvas.draw_image_rect(
                image,
                Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                dest_rect,
                &paint,
            );
        }
        BackgroundRepeat::RepeatX => {
            let start_x = rect.left() + ((pos_x % tile_w) - tile_w);
            let dest_y = rect.top() + pos_y;
            let mut curr_x = start_x;
            while curr_x < rect.right() {
                let dest_rect = Rect::from_xywh(curr_x, dest_y, tile_w, tile_h);
                canvas.draw_image_rect(
                    image,
                    Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                    dest_rect,
                    &paint,
                );
                curr_x += tile_w;
            }
        }
        BackgroundRepeat::RepeatY => {
            let dest_x = rect.left() + pos_x;
            let start_y = rect.top() + ((pos_y % tile_h) - tile_h);
            let mut curr_y = start_y;
            while curr_y < rect.bottom() {
                let dest_rect = Rect::from_xywh(dest_x, curr_y, tile_w, tile_h);
                canvas.draw_image_rect(
                    image,
                    Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                    dest_rect,
                    &paint,
                );
                curr_y += tile_h;
            }
        }
        BackgroundRepeat::Repeat | BackgroundRepeat::Round | BackgroundRepeat::Space => {
            let start_x = rect.left() + ((pos_x % tile_w) - tile_w);
            let start_y = rect.top() + ((pos_y % tile_h) - tile_h);
            let mut curr_y = start_y;
            while curr_y < rect.bottom() {
                let mut curr_x = start_x;
                while curr_x < rect.right() {
                    let dest_rect = Rect::from_xywh(curr_x, curr_y, tile_w, tile_h);
                    canvas.draw_image_rect(
                        image,
                        Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
                        dest_rect,
                        &paint,
                    );
                    curr_x += tile_w;
                }
                curr_y += tile_h;
            }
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
        assert!(create_procedural_texture("unknown").is_none());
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
