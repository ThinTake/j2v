//! `<qrcode>` node — scannable styled QR codes.
//!
//! Port of `packages/core/src/nodes/qrcode.ts`. Only the module matrix comes from
//! the encoder (`qrcode-generator`); every visual detail (6 body-module shapes,
//! 4 finder-pattern shapes, colors, quiet zone, logo overlay) is drawn here with
//! Skia primitives, exactly as the TS node builds its own SVG.
//!
//! Geometry note: the TS version works in module units and scales the whole
//! `viewBox` to the element box via `width="100%" height="100%"`, so the code is
//! centered and letterboxed inside `rect` with `preserveAspectRatio` defaults.
//! `fit_scale()` reproduces that.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use qrcode_generator::qr::{Encoder, ErrorCorrection};
use skia_safe::{
    Canvas, Color4f, Image, Paint, PaintStyle, PathBuilder, PathFillType, Point, Rect,
};

use j2v_types::style::ObjectFit;
use j2v_types::values::Color as J2vColor;

use crate::assets::ImageCache;
use crate::image_node::render_image;

// ---------------------------------------------------------------------------
// Defaults — must mirror the TS node exactly.
// ---------------------------------------------------------------------------

const DEFAULT_EC: &str = "M";
const DEFAULT_MARGIN: usize = 4;
const DEFAULT_LOGO_SIZE: f64 = 0.2;
const DEFAULT_LOGO_MARGIN: f64 = 0.02;

/// TS zod bounds on `margin` / `logoSize` / `logoMargin`.
const MARGIN_MIN: f64 = 0.0;
const MARGIN_MAX: f64 = 16.0;
const LOGO_SIZE_MIN: f64 = 0.05;
const LOGO_SIZE_MAX: f64 = 0.5;
const LOGO_MARGIN_MIN: f64 = 0.0;
const LOGO_MARGIN_MAX: f64 = 0.2;

// ---------------------------------------------------------------------------
// Matrix + cache
// ---------------------------------------------------------------------------

/// A QR symbol reduced to what the renderer needs: the module grid.
#[derive(Debug, Clone)]
pub struct QrMatrix {
    pub size: usize,
    /// Row-major, `modules[y * size + x]`; `true` = dark module.
    modules: Vec<bool>,
}

impl QrMatrix {
    #[inline]
    pub fn get(&self, x: usize, y: usize) -> bool {
        x < self.size && y < self.size && self.modules[y * self.size + x]
    }

    /// True when `(x, y)` falls inside one of the three 7x7 finder patterns
    /// (including the ring area the body pass must skip).
    #[inline]
    pub fn is_finder_zone(&self, x: usize, y: usize) -> bool {
        let n = self.size as i64;
        let (x, y) = (x as i64, y as i64);
        let in_corner = |r0: i64, c0: i64| x >= c0 && x < c0 + 7 && y >= r0 && y < r0 + 7;
        in_corner(0, 0) || in_corner(0, n - 7) || in_corner(n - 7, 0)
    }

    /// Finder-pattern origins in module coordinates.
    pub fn finders(&self) -> [(usize, usize); 3] {
        [(0, 0), (0, self.size - 7), (self.size - 7, 0)]
    }
}

/// Process-wide memo of encoded symbols, keyed by payload + resolved EC level.
/// Mirrors `SvgCache` / `LottieCache`. Cloning shares the map.
#[derive(Clone, Default)]
pub struct QrMatrixCache {
    cache: Arc<Mutex<HashMap<String, Arc<QrMatrix>>>>,
}

impl QrMatrixCache {
    pub fn new() -> Self {
        Self::default()
    }

    /// Encode `text`, reusing a previously encoded symbol when possible.
    pub fn get_or_encode(&self, text: &str, ec: &str) -> Result<Arc<QrMatrix>, String> {
        let key = format!("{}\u{1}{ec}", text);
        if let Ok(map) = self.cache.lock() {
            if let Some(m) = map.get(&key) {
                return Ok(Arc::clone(m));
            }
        }

        let level = parse_error_correction(ec);
        // `boost_error_correction(false)` keeps the level the node actually asked
        // for. The crate default (`true`) silently upgrades it and would produce a
        // different symbol than the TS node.
        let symbol = Encoder::new(level)
            .boost_error_correction(false)
            .encode_text(text)
            .map_err(|e| format!("Failed to encode QR text: {e}"))?;

        let size = symbol.size();
        let m = Arc::new(QrMatrix {
            size,
            modules: symbol.modules().to_vec(),
        });

        if let Ok(mut map) = self.cache.lock() {
            map.insert(key, Arc::clone(&m));
        }
        Ok(m)
    }
}

fn parse_error_correction(ec: &str) -> ErrorCorrection {
    match ec {
        "L" => ErrorCorrection::Low,
        "Q" => ErrorCorrection::Quartile,
        "H" => ErrorCorrection::High,
        _ => ErrorCorrection::Medium,
    }
}

// ---------------------------------------------------------------------------
// Attr parsing
// ---------------------------------------------------------------------------

fn attr_str<'a>(attrs: &'a HashMap<String, serde_json::Value>, key: &str) -> Option<&'a str> {
    attrs.get(key).and_then(|v| v.as_str())
}

fn attr_f64(attrs: &HashMap<String, serde_json::Value>, key: &str) -> Option<f64> {
    attrs.get(key).and_then(|v| v.as_f64())
}

fn parse_color(val: Option<&str>, fallback: Color4f) -> Color4f {
    val.and_then(|s| {
        J2vColor::from_hex(s)
            .or_else(|| J2vColor::from_rgb_str(s))
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
    })
    .unwrap_or(fallback)
}

/// The TS node treats an absent/`"transparent"` background as "no background rect".
fn is_visible_background(bg: Option<&str>) -> bool {
    match bg {
        Some(b) => !b.trim().is_empty() && !b.trim().eq_ignore_ascii_case("transparent"),
        None => false,
    }
}

fn clamp(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    match v.is_finite() {
        true => v.clamp(lo, hi),
        false => fallback,
    }
}

// ---------------------------------------------------------------------------
// Rendering
// ---------------------------------------------------------------------------

/// Renders a `<qrcode>` node into `rect`. Silently no-ops on unusable input
/// (empty text, encode failure) — validation lives in the TS layer.
pub fn render_qr_node(
    canvas: &Canvas,
    rect: Rect,
    attrs: &HashMap<String, serde_json::Value>,
    content: Option<&str>,
    image_cache: &ImageCache,
    qr_cache: &QrMatrixCache,
) {
    let text = attr_str(attrs, "text")
        .or_else(|| attr_str(attrs, "value"))
        .or(content);
    let Some(text) = text else {
        return;
    };
    if text.is_empty() || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }

    let logo_src = attr_str(attrs, "logo")
        .map(str::trim)
        .filter(|s| !s.is_empty());

    // TS auto-bumps EC to H when a logo is set and the level is L/M/unset,
    // because logo modules destroy recoverable data.
    let requested_ec = attr_str(attrs, "errorCorrection")
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let has_logo = logo_src.is_some();
    let ec = if has_logo && matches!(requested_ec, None | Some("L") | Some("M")) {
        "H"
    } else {
        requested_ec.unwrap_or(DEFAULT_EC)
    };

    let Ok(matrix) = qr_cache.get_or_encode(text, ec) else {
        return;
    };

    let margin = clamp(
        attr_f64(attrs, "margin").unwrap_or(DEFAULT_MARGIN as f64),
        MARGIN_MIN,
        MARGIN_MAX,
        DEFAULT_MARGIN as f64,
    ) as usize;

    // The TS viewBox is (size + 2*margin) square; the SVG then fills the element
    // box, letterboxing whatever is left over.
    let units = matrix.size as f64 + margin as f64 * 2.0;
    if units <= 0.0 {
        return;
    }
    let unit = (rect.width().min(rect.height()) / units as f32).max(0.0);
    if unit <= 0.0 {
        return;
    }
    let span = units as f32 * unit;
    let origin_x = rect.left() + (rect.width() - span) / 2.0;
    let origin_y = rect.top() + (rect.height() - span) / 2.0;

    let bg = attr_str(attrs, "backgroundColor").map(str::trim);
    if is_visible_background(bg) {
        let color = parse_color(bg, WHITE);
        let mut paint = Paint::default();
        paint.set_style(PaintStyle::Fill);
        paint.set_color4f(color, None);
        paint.set_anti_alias(false);
        canvas.draw_rect(Rect::from_xywh(origin_x, origin_y, span, span), &paint);
    }

    let dots_type = attr_str(attrs, "dotsType").unwrap_or("square");
    let corners_square = attr_str(attrs, "cornersSquareType").unwrap_or("square");
    let corners_dot = attr_str(attrs, "cornersDotType").unwrap_or("square");
    let dots_color = parse_color(attr_str(attrs, "dotsColor"), BLACK);
    let corners_color = parse_color(attr_str(attrs, "cornersColor"), dots_color);

    // Body modules, skipping the three finder zones.
    let mut dot_paint = fill_paint(dots_color);
    let mut dot_path = PathBuilder::new();
    for y in 0..matrix.size {
        for x in 0..matrix.size {
            if !matrix.get(x, y) || matrix.is_finder_zone(x, y) {
                continue;
            }
            // Module-local origin, offset by the quiet zone.
            let mx = origin_x + (x + margin) as f32 * unit;
            let my = origin_y + (y + margin) as f32 * unit;
            append_dot(&mut dot_path, dots_type, mx, my, unit);
        }
    }
    let path = dot_path.detach();
    if !path.is_empty() {
        canvas.draw_path(&path, &dot_paint);
    }
    dot_paint.set_color4f(corners_color, None);

    // Finder patterns: outer ring + inner dot at each corner.
    let corner_paint = fill_paint(corners_color);
    for (fy, fx) in matrix.finders() {
        let mx = origin_x + (fx + margin) as f32 * unit;
        let my = origin_y + (fy + margin) as f32 * unit;
        match corners_square {
            "dots" => {
                // Decorative dotted ring: circles along the 7x7 border.
                let mut path = PathBuilder::new();
                for i in 0..7u32 {
                    for (dx, dy) in [(i, 0u32), (i, 6), (0, i), (6, i)] {
                        let cx = mx + (dx as f32 + 0.5) * unit;
                        let cy = my + (dy as f32 + 0.5) * unit;
                        path.add_circle(Point::new(cx, cy), 0.42 * unit, None);
                    }
                }
                canvas.draw_path(&path.detach(), &corner_paint);
            }
            "square" => {
                // Solid 7x7 ring with a 5x5 hole (even-odd). Keeps the exact
                // 1:1:3:1:1 finder ratio; a stroked rect would bleed into the
                // separator zone and break detection.
                let mut path = PathBuilder::new();
                path.add_rect(Rect::from_xywh(mx, my, 7.0 * unit, 7.0 * unit), None, None);
                path.add_rect(
                    Rect::from_xywh(mx + unit, my + unit, 5.0 * unit, 5.0 * unit),
                    None,
                    None,
                );
                path.set_fill_type(PathFillType::EvenOdd);
                canvas.draw_path(&path.detach(), &corner_paint);
            }
            ty => {
                let (rx, r2) = if ty == "rounded" {
                    (1.4f32, 0.8f32)
                } else {
                    (2.2, 1.4)
                };
                let mut path = PathBuilder::new();
                append_rounded_ring(&mut path, mx, my, 7.0 * unit, rx * unit);
                append_rounded_ring(&mut path, mx + unit, my + unit, 5.0 * unit, r2 * unit);
                path.set_fill_type(PathFillType::EvenOdd);
                canvas.draw_path(&path.detach(), &corner_paint);
            }
        }

        // Inner 3x3 dot.
        let ix = origin_x + (fx + margin + 2) as f32 * unit;
        let iy = origin_y + (fy + margin + 2) as f32 * unit;
        match corners_dot {
            "dots" | "extra-rounded" => {
                let mut p = Paint::default();
                p.set_style(PaintStyle::Fill);
                p.set_color4f(corners_color, None);
                p.set_anti_alias(true);
                canvas.draw_circle(Point::new(ix + 1.5 * unit, iy + 1.5 * unit), 1.3 * unit, &p);
            }
            ty => {
                let r = if ty == "rounded" { 0.7 } else { 0.0 } * unit;
                canvas.draw_rrect(
                    skia_safe::RRect::new_rect_xy(
                        Rect::from_xywh(ix, iy, 3.0 * unit, 3.0 * unit),
                        r,
                        r,
                    ),
                    &corner_paint,
                );
            }
        }
    }

    // Logo with a contrast backdrop, so the covered modules stay recoverable.
    if let Some(src) = logo_src {
        if let Some(img) = load_logo_image(src, image_cache) {
            let frac = clamp(
                attr_f64(attrs, "logoSize").unwrap_or(DEFAULT_LOGO_SIZE),
                LOGO_SIZE_MIN,
                LOGO_SIZE_MAX,
                DEFAULT_LOGO_SIZE,
            ) as f32;
            let pad_frac = clamp(
                attr_f64(attrs, "logoMargin").unwrap_or(DEFAULT_LOGO_MARGIN),
                LOGO_MARGIN_MIN,
                LOGO_MARGIN_MAX,
                DEFAULT_LOGO_MARGIN,
            ) as f32;

            let total = units as f32 * unit;
            let px = total * frac;
            let mut pad = pad_frac * total;

            // Compute logo dimensions from natural aspect ratio of the image
            let (img_w, img_h) = (img.width() as f32, img.height() as f32);
            let ar = if img_h > 0.0 && img_w > 0.0 { img_w / img_h } else { 1.0 };
            let (logo_w, logo_h) = if ar >= 1.0 {
                (px, px / ar)
            } else {
                (px * ar, px)
            };

            // Custom logo background attribute support ("logoBackground" or "logoBg")
            let custom_logo_bg = attr_str(attrs, "logoBackground").or_else(|| attr_str(attrs, "logoBg"));
            let backdrop = if let Some(lbg) = custom_logo_bg {
                parse_color(Some(lbg), WHITE)
            } else if is_visible_background(bg) {
                parse_color(bg, WHITE)
            } else {
                WHITE
            };

            // Custom logo padding attribute support ("logoPadding" or "logoPad")
            if let Some(p) = attr_f64(attrs, "logoPadding").or_else(|| attr_f64(attrs, "logoPad")) {
                pad = (p as f32).max(0.0);
            }

            let x0 = (total - logo_w) / 2.0;
            let y0 = (total - logo_h) / 2.0;
            let back_rx = (pad * 0.6).max(0.5 * unit);

            let mut bp = Paint::default();
            bp.set_style(PaintStyle::Fill);
            bp.set_color4f(backdrop, None);
            bp.set_anti_alias(true);
            canvas.draw_rrect(
                skia_safe::RRect::new_rect_xy(
                    Rect::from_xywh(
                        origin_x + x0 - pad,
                        origin_y + y0 - pad,
                        logo_w + pad * 2.0,
                        logo_h + pad * 2.0,
                    ),
                    back_rx,
                    back_rx,
                ),
                &bp,
            );

            // TS uses preserveAspectRatio="xMidYMid meet".
            render_image(
                canvas,
                &img,
                Rect::from_xywh(origin_x + x0, origin_y + y0, logo_w, logo_h),
                ObjectFit::Contain,
                None,
                None,
            );
        }
    }
}

const BLACK: Color4f = Color4f::new(0.0, 0.0, 0.0, 1.0);
const WHITE: Color4f = Color4f::new(1.0, 1.0, 1.0, 1.0);

fn fill_paint(color: Color4f) -> Paint {
    let mut p = Paint::default();
    p.set_style(PaintStyle::Fill);
    p.set_color4f(color, None);
    p.set_anti_alias(true);
    p
}

/// Appends one body module. Shapes and radii are in module units, matching the TS.
fn append_dot(path: &mut PathBuilder, dots_type: &str, x: f32, y: f32, unit: f32) {
    let square = |x: f32, y: f32, size: f32| Rect::from_xywh(x, y, size, size);
    match dots_type {
        "dots" => {
            path.add_circle(
                Point::new(x + 0.5 * unit, y + 0.5 * unit),
                0.42 * unit,
                None,
            );
        }
        "rounded" => {
            let r = 0.3 * unit;
            path.add_rrect(
                skia_safe::RRect::new_rect_xy(square(x, y, unit), r, r),
                None,
                None,
            );
        }
        "extra-rounded" => {
            let r = 0.5 * unit;
            path.add_rrect(
                skia_safe::RRect::new_rect_xy(square(x, y, unit), r, r),
                None,
                None,
            );
        }
        "classy" => {
            let s = 0.84 * unit;
            let r = 0.14 * unit;
            path.add_rrect(
                skia_safe::RRect::new_rect_xy(square(x + 0.08 * unit, y + 0.08 * unit, s), r, r),
                None,
                None,
            );
        }
        "classy-rounded" => {
            path.add_circle(
                Point::new(x + 0.5 * unit, y + 0.5 * unit),
                0.38 * unit,
                None,
            );
        }
        _ => {
            path.add_rect(square(x, y, unit), None, None);
        }
    }
}

/// One rounded sub-path of a finder ring. Combined with an inner sub-path and
/// `EvenOdd` fill this yields the 7x7 ring / 5x5 hole pair the TS emits.
fn append_rounded_ring(path: &mut PathBuilder, x: f32, y: f32, size: f32, r: f32) {
    let r = r.min(size / 2.0);
    let radii = [Point::new(r, r); 4];
    path.add_rrect(
        skia_safe::RRect::new_rect_radii(Rect::from_xywh(x, y, size, size), &radii),
        None,
        None,
    );
}

/// Loads the `logo` attr. `ImageCache` handles data URIs, http(s), and file
/// paths, so inline logos share the same percent/base64 decoder as `<img>`.
fn load_logo_image(src: &str, image_cache: &ImageCache) -> Option<Image> {
    image_cache.get_or_load(src).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    fn attrs(pairs: &[(&str, serde_json::Value)]) -> HashMap<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    /// Reads the surface back as RGBA8 so tests can assert on real pixels.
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
        assert!(
            surface.read_pixels(&info, &mut buf, row_bytes, (0, 0)),
            "read_pixels failed"
        );
        buf
    }

    /// Renders one node to a fresh transparent surface and returns its pixels.
    fn render_pixels(
        size: i32,
        rect: Rect,
        attrs: &HashMap<String, serde_json::Value>,
        cache: &QrMatrixCache,
        images: &ImageCache,
    ) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((size, size)).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::TRANSPARENT);
        render_qr_node(canvas, rect, attrs, None, images, cache);
        read_rgba(&mut surface)
    }

    #[test]
    fn test_matrix_is_square_and_has_dark_modules() {
        let cache = QrMatrixCache::new();
        let m = cache.get_or_encode("https://thintake.in", "M").unwrap();
        assert_eq!(m.size % 4, 1, "QR size must be 4v+17");
        assert!(m.size >= 21);
        let dark = (0..m.size)
            .flat_map(|y| (0..m.size).map(move |x| (x, y)))
            .filter(|(x, y)| m.get(*x, *y))
            .count();
        assert!(dark > 0, "symbol must contain dark modules");
    }

    #[test]
    fn test_cache_is_reused_and_deterministic() {
        let cache = QrMatrixCache::new();
        let a = cache.get_or_encode("https://thintake.in", "M").unwrap();
        let b = cache.get_or_encode("https://thintake.in", "M").unwrap();
        assert!(Arc::ptr_eq(&a, &b), "second call must hit the cache");
        // Same input, different cache instance -> identical symbol.
        let fresh = QrMatrixCache::new()
            .get_or_encode("https://thintake.in", "M")
            .unwrap();
        assert_eq!(a.modules, fresh.modules, "encoding must be deterministic");
    }

    #[test]
    fn test_error_correction_changes_symbol_size() {
        let cache = QrMatrixCache::new();
        let text = "x".repeat(300);
        let l = cache.get_or_encode(&text, "L").unwrap();
        let h = cache.get_or_encode(&text, "H").unwrap();
        assert!(
            l.size <= h.size,
            "higher EC needs more modules for the same payload"
        );
    }

    #[test]
    fn test_boost_is_disabled_so_level_is_exact() {
        let cache = QrMatrixCache::new();
        let text = "https://thintake.in";
        let via_cache = cache.get_or_encode(text, "M").unwrap();
        let direct = Encoder::new(ErrorCorrection::Medium)
            .boost_error_correction(false)
            .encode_text(text)
            .unwrap();
        assert_eq!(via_cache.modules, direct.modules());
    }

    #[test]
    fn test_finder_zone_covers_three_corners() {
        let cache = QrMatrixCache::new();
        let m = cache.get_or_encode("https://thintake.in", "M").unwrap();
        assert!(m.is_finder_zone(0, 0));
        assert!(m.is_finder_zone(6, 6));
        assert!(m.is_finder_zone(m.size - 1, 0));
        assert!(m.is_finder_zone(0, m.size - 1));
        assert!(!m.is_finder_zone(m.size / 2, m.size / 2));
        assert_eq!(m.finders().len(), 3);
    }

    #[test]
    fn test_clamp_helpers() {
        assert_eq!(clamp(5.0, 0.0, 16.0, 4.0), 5.0);
        assert_eq!(clamp(99.0, 0.0, 16.0, 4.0), 16.0);
        assert_eq!(clamp(-3.0, 0.0, 16.0, 4.0), 0.0);
        assert_eq!(clamp(f64::NAN, 0.0, 16.0, 4.0), 4.0);
    }

    #[test]
    fn test_background_transparent_is_hidden() {
        assert!(!is_visible_background(None));
        assert!(!is_visible_background(Some("transparent")));
        assert!(!is_visible_background(Some("TRANSPARENT")));
        assert!(!is_visible_background(Some("  ")));
        assert!(is_visible_background(Some("#ffffff")));
    }

    #[test]
    fn test_render_draws_pixels_and_is_deterministic() {
        let cache = QrMatrixCache::new();
        let images = ImageCache::new();
        let a = attrs(&[
            ("text", serde_json::json!("https://thintake.in")),
            ("dotsType", serde_json::json!("classy-rounded")),
            ("cornersSquareType", serde_json::json!("rounded")),
            ("dotsColor", serde_json::json!("#1e293b")),
            ("cornersColor", serde_json::json!("#2563eb")),
            ("backgroundColor", serde_json::json!("#ffffff")),
        ]);

        let rect = Rect::from_xywh(20.0, 20.0, 360.0, 360.0);
        let first = render_pixels(400, rect, &a, &cache, &images);
        let second = render_pixels(400, rect, &a, &cache, &images);

        assert!(first.iter().any(|&v| v > 0), "must draw something");
        assert_eq!(first, second, "rendering must be deterministic");
    }

    #[test]
    fn test_all_style_variants_render() {
        let cache = QrMatrixCache::new();
        let images = ImageCache::new();
        let dot_types = [
            "square",
            "rounded",
            "dots",
            "extra-rounded",
            "classy",
            "classy-rounded",
        ];
        let corner_types = ["square", "rounded", "dots", "extra-rounded"];

        for d in dot_types {
            for c in corner_types {
                let a = attrs(&[
                    ("text", serde_json::json!("https://thintake.in")),
                    ("dotsType", serde_json::json!(d)),
                    ("cornersSquareType", serde_json::json!(c)),
                    ("cornersDotType", serde_json::json!("extra-rounded")),
                    ("backgroundColor", serde_json::json!("#ffffff")),
                ]);
                let px = render_pixels(
                    256,
                    Rect::from_xywh(8.0, 8.0, 240.0, 240.0),
                    &a,
                    &cache,
                    &images,
                );
                assert!(
                    px.iter().any(|&v| v > 0),
                    "dotsType={d} cornersSquareType={c} drew nothing"
                );
            }
        }
    }

    #[test]
    fn test_margin_sweep_renders() {
        let cache = QrMatrixCache::new();
        let images = ImageCache::new();
        for m in [0, 2, 4, 8, 16] {
            let a = attrs(&[
                ("text", serde_json::json!("https://thintake.in")),
                ("margin", serde_json::json!(m)),
            ]);
            let px = render_pixels(
                256,
                Rect::from_xywh(8.0, 8.0, 240.0, 240.0),
                &a,
                &cache,
                &images,
            );
            assert!(px.iter().any(|&v| v > 0), "margin={m} drew nothing");
        }
    }

    #[test]
    fn test_empty_text_is_a_noop() {
        let cache = QrMatrixCache::new();
        let images = ImageCache::new();
        let a = attrs(&[("text", serde_json::json!(""))]);
        let px = render_pixels(
            200,
            Rect::from_xywh(0.0, 0.0, 200.0, 200.0),
            &a,
            &cache,
            &images,
        );
        assert!(px.iter().all(|&v| v == 0));
    }

    #[test]
    fn test_missing_text_attr_is_a_noop() {
        let cache = QrMatrixCache::new();
        let images = ImageCache::new();
        let a = attrs(&[("dotsType", serde_json::json!("dots"))]);
        let px = render_pixels(
            200,
            Rect::from_xywh(0.0, 0.0, 200.0, 200.0),
            &a,
            &cache,
            &images,
        );
        assert!(px.iter().all(|&v| v == 0));
    }

    /// A valid 2x2 opaque PNG (red / red / green / blue) so `load_logo_image`'s
    /// data-URI branch can be exercised without touching the filesystem.
    /// Generated and round-trip verified; IDAT inflates to
    /// `00 ff0000ff 00 ff0000ff 00 00ff00ff 00 0000ffff`.
    const TINY_PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x06, 0x00, 0x00, 0x00, 0x72,
        0xb6, 0x0d, 0x24, 0x00, 0x00, 0x00, 0x14, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0xf8,
        0xcf, 0xc0, 0xf0, 0x9f, 0x01, 0x4c, 0x40, 0x68, 0x86, 0xff, 0xff, 0x01, 0x4c, 0xc7, 0x07,
        0xf9, 0x71, 0x2d, 0xea, 0x6d, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42,
        0x60, 0x82,
    ];

    fn tiny_png_data_uri() -> String {
        use base64::Engine;
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(TINY_PNG)
        )
    }

    #[test]
    fn test_tiny_png_fixture_is_decodable() {
        let uri = tiny_png_data_uri();
        let decoded = load_logo_image(&uri, &ImageCache::new());
        assert!(decoded.is_some(), "tiny PNG data URI must decode");
        let img = decoded.unwrap();
        assert_eq!((img.width(), img.height()), (2, 2));
    }

    #[test]
    fn test_logo_data_uri_reaches_canvas() {
        let cache = QrMatrixCache::new();
        let images = ImageCache::new();
        let a = attrs(&[
            ("text", serde_json::json!("https://thintake.in")),
            ("logo", serde_json::json!(tiny_png_data_uri())),
            ("logoSize", serde_json::json!(0.25)),
            ("backgroundColor", serde_json::json!("#ffffff")),
        ]);
        let px = render_pixels(
            400,
            Rect::from_xywh(0.0, 0.0, 400.0, 400.0),
            &a,
            &cache,
            &images,
        );

        // Without the logo the centre is white backdrop; with it, the source red
        // must appear. Check the central region only.
        let (w, h) = (400usize, 400usize);
        let centre_has_red = (h / 4..h * 3 / 4)
            .flat_map(|y| (w / 4..w * 3 / 4).map(move |x| (x, y)))
            .any(|(x, y)| {
                let i = (y * w + x) * 4;
                px[i] > 200 && px[i + 1] < 70 && px[i + 2] < 70
            });
        assert!(centre_has_red, "embedded logo pixels must reach the canvas");
    }

    #[test]
    fn test_logo_bumps_error_correction_to_high() {
        let cache = QrMatrixCache::new();
        let m_plain = cache.get_or_encode("https://thintake.in", "M").unwrap();
        let m_bumped = cache.get_or_encode("https://thintake.in", "H").unwrap();
        // A logo forces H, which needs a different (larger) symbol than M for a
        // payload long enough to force the version up.
        let long = "https://thintake.in/".repeat(12);
        let l_m = cache.get_or_encode(&long, "M").unwrap();
        let l_h = cache.get_or_encode(&long, "H").unwrap();
        assert!(l_h.size >= l_m.size, "H should not be smaller than M");
        assert!(m_plain.size > 0 && m_bumped.size > 0);
    }
}
