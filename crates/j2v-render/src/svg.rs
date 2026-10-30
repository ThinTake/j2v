use j2v_types::data_uri;
use j2v_types::style::ObjectFit;
use skia_safe::{
    canvas::SaveLayerRec, gradient::{self, Colors, Gradient, Interpolation}, BlendMode, Canvas,
    Color4f, Data, Image, Matrix, Paint, PaintCap, PaintJoin, PaintStyle, Path as SkiaPath,
    PathBuilder as SkiaPathBuilder, PathEffect, PathFillType, Point, Rect, TileMode,
};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Cache for parsed SVG document trees to avoid re-parsing on every frame.
#[derive(Clone, Default)]
pub struct SvgCache {
    cache: Arc<Mutex<HashMap<String, Arc<usvg::Tree>>>>,
    base_dir: Option<PathBuf>,
}

impl SvgCache {
    pub fn new() -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
            base_dir: None,
        }
    }

    pub fn with_base_dir(base_dir: impl AsRef<Path>) -> Self {
        Self {
            cache: Arc::new(Mutex::new(HashMap::new())),
            base_dir: Some(base_dir.as_ref().to_path_buf()),
        }
    }

    pub fn set_base_dir(&mut self, base_dir: impl AsRef<Path>) {
        self.base_dir = Some(base_dir.as_ref().to_path_buf());
    }

    pub fn get_or_parse(&self, key: &str, svg_bytes: &[u8]) -> Result<Arc<usvg::Tree>, String> {
        let mut map = self.cache.lock().map_err(|e| e.to_string())?;
        if let Some(tree) = map.get(key) {
            return Ok(tree.clone());
        }

        let tree = parse_svg(svg_bytes)?;
        let arc_tree = Arc::new(tree);
        map.insert(key.to_string(), arc_tree.clone());
        Ok(arc_tree)
    }

    pub fn get_or_parse_str(&self, key: &str, svg_str: &str) -> Result<Arc<usvg::Tree>, String> {
        self.get_or_parse(key, svg_str.as_bytes())
    }

    pub fn get_or_load(&self, src: &str) -> Result<Arc<usvg::Tree>, String> {
        let src = src.trim();
        let mut map = self.cache.lock().map_err(|e| e.to_string())?;
        if let Some(tree) = map.get(src) {
            return Ok(tree.clone());
        }

        let inline = src.trim_start_matches('\u{feff}').trim_start();
        let bytes = if data_uri::is_data_uri(src) {
            data_uri::decode(src).map_err(|e| format!("Failed to decode SVG data URI: {}", e))?
        } else if inline.starts_with('<') {
            inline.as_bytes().to_vec()
        } else if src.starts_with("http://") || src.starts_with("https://") {
            let client = reqwest::blocking::Client::builder()
                .user_agent("J2V-Engine/1.0 (https://j2v.dev)")
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .map_err(|e| format!("Failed to create HTTP client: {}", e))?;
            client
                .get(src)
                .send()
                .map_err(|e| format!("Failed to fetch SVG '{}': {}", src, e))?
                .error_for_status()
                .map_err(|e| format!("HTTP error fetching SVG '{}': {}", src, e))?
                .bytes()
                .map_err(|e| format!("Failed to read response body for SVG '{}': {}", src, e))?
                .to_vec()
        } else {
            let path = if let Some(ref base) = self.base_dir {
                let candidate = base.join(src);
                if candidate.exists() {
                    candidate
                } else {
                    PathBuf::from(src)
                }
            } else {
                PathBuf::from(src)
            };

            std::fs::read(&path)
                .map_err(|e| format!("Failed to read SVG file '{:?}': {}", path, e))?
        };

        let tree = parse_svg(&bytes)?;
        let arc_tree = Arc::new(tree);
        map.insert(src.to_string(), arc_tree.clone());
        Ok(arc_tree)
    }
}

/// Detects SVG sources for `<img>`/`<image>` and `<svg>`:
///
/// - `data:` URIs with an `image/svg+xml` MIME type or a raw payload that starts
///   with `<`
/// - inline markup (`<svg`, `<?xml ...?><svg`, comments)
/// - paths/URLs whose extension is `.svg`, ignoring query strings/fragments and
///   letter case
pub fn is_svg_source(src: &str) -> bool {
    let src = src.trim();
    let src = src.strip_prefix('\u{feff}').unwrap_or(src).trim();
    if src.is_empty() {
        return false;
    }

    if data_uri::is_data_uri(src) {
        return match data_uri::DataUri::parse(src) {
            Ok(uri) => uri.mime_eq("image/svg+xml") || uri.payload.trim_start().starts_with('<'),
            Err(_) => false,
        };
    }

    if src.starts_with('<') {
        return true;
    }

    let cut = src.find(|c| c == '?' || c == '#').unwrap_or(src.len());
    src[..cut].to_ascii_lowercase().ends_with(".svg")
}

fn shared_svg_fontdb() -> Arc<usvg::fontdb::Database> {
    static FONTDB: std::sync::OnceLock<Arc<usvg::fontdb::Database>> = std::sync::OnceLock::new();
    FONTDB
        .get_or_init(|| {
            let _guard = crate::fonts::font_lock();
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            let cache_dir = crate::fonts::default_font_cache_dir();
            if cache_dir.exists() {
                db.load_fonts_dir(&cache_dir);
            }
            if db
                .query(&usvg::fontdb::Query {
                    families: &[usvg::fontdb::Family::Name("Inter")],
                    ..Default::default()
                })
                .is_some()
            {
                db.set_sans_serif_family("Inter");
            } else {
                db.set_sans_serif_family("Arial");
            }
            db.set_serif_family("Georgia");
            if db
                .query(&usvg::fontdb::Query {
                    families: &[usvg::fontdb::Family::Name("JetBrains Mono")],
                    ..Default::default()
                })
                .is_some()
            {
                db.set_monospace_family("JetBrains Mono");
            } else {
                db.set_monospace_family("Consolas");
            }
            Arc::new(db)
        })
        .clone()
}

/// Parses raw SVG byte data into a normalized `usvg::Tree`.
pub fn parse_svg(svg_data: &[u8]) -> Result<usvg::Tree, String> {
    let mut opt = usvg::Options::default();
    opt.font_family = "sans-serif".to_string();
    opt.fontdb = shared_svg_fontdb();
    usvg::Tree::from_data(svg_data, &opt).map_err(|e| format!("Failed to parse SVG: {}", e))
}

/// Parses an SVG string into a normalized `usvg::Tree`.
pub fn parse_svg_str(svg_str: &str) -> Result<usvg::Tree, String> {
    parse_svg(svg_str.as_bytes())
}

/// Directly renders a `usvg::Tree` vector scene onto a Skia `Canvas`.
///
/// This provides native vector rendering directly onto Skia surfaces with
/// infinite sharpness at any scale/3D transformation, zero intermediate pixmap
/// allocation, and direct GPU pipeline acceleration.
pub fn render_usvg_tree(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
) {
    render_usvg_tree_in_box(canvas, tree, dest_rect, object_fit, None);
}

/// Renders a `usvg::Tree` inside `dest_rect`, honoring CSS `object-position`
/// exactly like the raster image path does.
///
/// `Contain` and `None` letterbox inside the box; `Cover` overflows and is
/// clipped to the box. `Fill` stretches to the full box and ignores position.
pub fn render_usvg_tree_in_box(
    canvas: &Canvas,
    tree: &usvg::Tree,
    dest_rect: Rect,
    object_fit: ObjectFit,
    object_position: Option<&str>,
) {
    let svg_w = tree.size().width();
    let svg_h = tree.size().height();

    if svg_w <= 0.0 || svg_h <= 0.0 || dest_rect.width() <= 0.0 || dest_rect.height() <= 0.0 {
        return;
    }

    let box_w = dest_rect.width();
    let box_h = dest_rect.height();
    let (pos_x, pos_y) = crate::image_node::parse_object_position(object_position);

    let (scale_x, scale_y, drawn_w, drawn_h, clip) = match object_fit {
        ObjectFit::Fill => (box_w / svg_w, box_h / svg_h, box_w, box_h, false),
        ObjectFit::Contain => {
            let scale = (box_w / svg_w).min(box_h / svg_h);
            (scale, scale, svg_w * scale, svg_h * scale, false)
        }
        ObjectFit::Cover => {
            let scale = (box_w / svg_w).max(box_h / svg_h);
            (scale, scale, svg_w * scale, svg_h * scale, true)
        }
        ObjectFit::None => (
            1.0,
            1.0,
            svg_w,
            svg_h,
            svg_w > box_w + 0.01 || svg_h > box_h + 0.01,
        ),
    };

    let offset_x = if matches!(object_fit, ObjectFit::Fill) {
        dest_rect.left()
    } else {
        dest_rect.left() + (box_w - drawn_w) * pos_x
    };
    let offset_y = if matches!(object_fit, ObjectFit::Fill) {
        dest_rect.top()
    } else {
        dest_rect.top() + (box_h - drawn_h) * pos_y
    };

    canvas.save();

    if clip {
        canvas.clip_rect(dest_rect, skia_safe::ClipOp::Intersect, true);
    }

    canvas.translate((offset_x, offset_y));
    canvas.scale((scale_x, scale_y));

    render_group(canvas, tree.root());

    canvas.restore();
}

fn render_node(canvas: &Canvas, node: &usvg::Node) {
    match node {
        usvg::Node::Group(ref group) => render_group(canvas, group),
        usvg::Node::Path(ref path) => render_path(canvas, path),
        usvg::Node::Image(ref img) => render_image_node(canvas, img),
        usvg::Node::Text(ref text) => render_text_node(canvas, text),
    }
}

fn render_group(canvas: &Canvas, group: &usvg::Group) {
    canvas.save();

    // 1. Group Transform
    let ts = group.transform();
    if ts != usvg::Transform::identity() {
        let matrix = Matrix::new_all(
            ts.sx, ts.kx, ts.tx,
            ts.ky, ts.sy, ts.ty,
            0.0, 0.0, 1.0,
        );
        canvas.concat(&matrix);
    }

    // 2. Clip Path
    if let Some(ref clip) = group.clip_path() {
        apply_clip_path(canvas, clip);
    }

    // 3. Opacity & Blend Mode Compositing Layer
    let opacity = group.opacity().get();
    let blend_mode = convert_blend_mode(group.blend_mode());
    let needs_layer = opacity < 0.999 || blend_mode != BlendMode::SrcOver;

    if needs_layer {
        let mut layer_paint = Paint::default();
        layer_paint.set_alpha_f(opacity);
        layer_paint.set_blend_mode(blend_mode);
        let mut rec = SaveLayerRec::default();
        rec = rec.paint(&layer_paint);
        canvas.save_layer(&rec);
    }

    // 4. Render children in document order
    for child in group.children() {
        render_node(canvas, child);
    }

    if needs_layer {
        canvas.restore();
    }

    canvas.restore();
}

fn render_path(canvas: &Canvas, path: &usvg::Path) {
    let mut builder = SkiaPathBuilder::new();

    // Convert tiny_skia_path segments directly to Skia Path
    for seg in path.data().segments() {
        match seg {
            usvg::tiny_skia_path::PathSegment::MoveTo(p) => {
                builder.move_to((p.x, p.y));
            }
            usvg::tiny_skia_path::PathSegment::LineTo(p) => {
                builder.line_to((p.x, p.y));
            }
            usvg::tiny_skia_path::PathSegment::QuadTo(p1, p2) => {
                builder.quad_to((p1.x, p1.y), (p2.x, p2.y));
            }
            usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => {
                builder.cubic_to((p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
            }
            usvg::tiny_skia_path::PathSegment::Close => {
                builder.close();
            }
        }
    }
    let mut skia_path = builder.detach();

    let is_antialiased = path.rendering_mode() != usvg::ShapeRendering::CrispEdges;

    let draw_fill = |canvas: &Canvas, skia_path: &mut SkiaPath| {
        if let Some(ref fill) = path.fill() {
            let mut paint = Paint::default();
            paint.set_style(PaintStyle::Fill);
            paint.set_anti_alias(is_antialiased);

            match fill.rule() {
                usvg::FillRule::NonZero => {
                    skia_path.set_fill_type(PathFillType::Winding);
                }
                usvg::FillRule::EvenOdd => {
                    skia_path.set_fill_type(PathFillType::EvenOdd);
                }
            }

            apply_paint(&mut paint, fill.paint(), fill.opacity().get());
            canvas.draw_path(skia_path, &paint);
        }
    };

    let draw_stroke = |canvas: &Canvas, skia_path: &SkiaPath| {
        if let Some(ref stroke) = path.stroke() {
            let mut paint = Paint::default();
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(stroke.width().get());
            paint.set_stroke_miter(stroke.miterlimit().get());
            paint.set_anti_alias(is_antialiased);

            paint.set_stroke_cap(match stroke.linecap() {
                usvg::LineCap::Butt => PaintCap::Butt,
                usvg::LineCap::Round => PaintCap::Round,
                usvg::LineCap::Square => PaintCap::Square,
            });

            paint.set_stroke_join(match stroke.linejoin() {
                usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => PaintJoin::Miter,
                usvg::LineJoin::Round => PaintJoin::Round,
                usvg::LineJoin::Bevel => PaintJoin::Bevel,
            });

            if let Some(dashes) = stroke.dasharray() {
                if let Some(pe) = PathEffect::dash(dashes, stroke.dashoffset()) {
                    paint.set_path_effect(pe);
                }
            }

            apply_paint(&mut paint, stroke.paint(), stroke.opacity().get());
            canvas.draw_path(skia_path, &paint);
        }
    };

    // Obey PaintOrder
    match path.paint_order() {
        usvg::PaintOrder::FillAndStroke => {
            draw_fill(canvas, &mut skia_path);
            draw_stroke(canvas, &skia_path);
        }
        usvg::PaintOrder::StrokeAndFill => {
            draw_stroke(canvas, &skia_path);
            draw_fill(canvas, &mut skia_path);
        }
    }
}

fn apply_paint(paint: &mut Paint, usvg_paint: &usvg::Paint, opacity: f32) {
    match usvg_paint {
        usvg::Paint::Color(c) => {
            let col = Color4f::new(
                c.red as f32 / 255.0,
                c.green as f32 / 255.0,
                c.blue as f32 / 255.0,
                opacity,
            );
            paint.set_color4f(col, None);
        }
        usvg::Paint::LinearGradient(ref lg) => {
            let pts = (
                Point::new(lg.x1(), lg.y1()),
                Point::new(lg.x2(), lg.y2()),
            );

            let colors: Vec<Color4f> = lg
                .stops()
                .iter()
                .map(|s| {
                    Color4f::new(
                        s.color().red as f32 / 255.0,
                        s.color().green as f32 / 255.0,
                        s.color().blue as f32 / 255.0,
                        s.opacity().get() * opacity,
                    )
                })
                .collect();

            let positions: Vec<f32> = lg.stops().iter().map(|s| s.offset().get()).collect();

            let tile_mode = match lg.spread_method() {
                usvg::SpreadMethod::Pad => TileMode::Clamp,
                usvg::SpreadMethod::Reflect => TileMode::Mirror,
                usvg::SpreadMethod::Repeat => TileMode::Repeat,
            };

            let colors_spec = Colors::new(
                &colors,
                Some(positions.as_slice()),
                tile_mode,
                None,
            );
            let grad = Gradient::new(colors_spec, Interpolation::default());
            let shader = gradient::shaders::linear_gradient(pts, &grad, None);
            paint.set_shader(shader);
        }
        usvg::Paint::RadialGradient(ref rg) => {
            let center = Point::new(rg.cx(), rg.cy());
            let radius = rg.r().get();

            let colors: Vec<Color4f> = rg
                .stops()
                .iter()
                .map(|s| {
                    Color4f::new(
                        s.color().red as f32 / 255.0,
                        s.color().green as f32 / 255.0,
                        s.color().blue as f32 / 255.0,
                        s.opacity().get() * opacity,
                    )
                })
                .collect();

            let positions: Vec<f32> = rg.stops().iter().map(|s| s.offset().get()).collect();

            let tile_mode = match rg.spread_method() {
                usvg::SpreadMethod::Pad => TileMode::Clamp,
                usvg::SpreadMethod::Reflect => TileMode::Mirror,
                usvg::SpreadMethod::Repeat => TileMode::Repeat,
            };

            let colors_spec = Colors::new(
                &colors,
                Some(positions.as_slice()),
                tile_mode,
                None,
            );
            let grad = Gradient::new(colors_spec, Interpolation::default());
            let shader = gradient::shaders::radial_gradient((center, radius), &grad, None);
            paint.set_shader(shader);
        }
        usvg::Paint::Pattern(_) => {
            // Fallback for pattern fill
            paint.set_color4f(Color4f::new(0.5, 0.5, 0.5, opacity), None);
        }
    }
}

fn apply_clip_path(canvas: &Canvas, clip: &usvg::ClipPath) {
    let ts = clip.transform();
    if ts != usvg::Transform::identity() {
        let matrix = Matrix::new_all(
            ts.sx, ts.kx, ts.tx,
            ts.ky, ts.sy, ts.ty,
            0.0, 0.0, 1.0,
        );
        canvas.concat(&matrix);
    }

    for child in clip.root().children() {
        if let usvg::Node::Path(ref path) = child {
            let mut builder = SkiaPathBuilder::new();
            for seg in path.data().segments() {
                match seg {
                    usvg::tiny_skia_path::PathSegment::MoveTo(p) => {
                        builder.move_to((p.x, p.y));
                    }
                    usvg::tiny_skia_path::PathSegment::LineTo(p) => {
                        builder.line_to((p.x, p.y));
                    }
                    usvg::tiny_skia_path::PathSegment::QuadTo(p1, p2) => {
                        builder.quad_to((p1.x, p1.y), (p2.x, p2.y));
                    }
                    usvg::tiny_skia_path::PathSegment::CubicTo(p1, p2, p3) => {
                        builder.cubic_to((p1.x, p1.y), (p2.x, p2.y), (p3.x, p3.y));
                    }
                    usvg::tiny_skia_path::PathSegment::Close => {
                        builder.close();
                    }
                }
            }
            let skia_path = builder.detach();
            canvas.clip_path(&skia_path, skia_safe::ClipOp::Intersect, true);
        }
    }
}

fn render_image_node(canvas: &Canvas, img: &usvg::Image) {
    match img.kind() {
        usvg::ImageKind::PNG(ref d)
        | usvg::ImageKind::JPEG(ref d)
        | usvg::ImageKind::GIF(ref d)
        | usvg::ImageKind::WEBP(ref d) => {
            if let Some(skia_img) = Image::from_encoded(Data::new_copy(d.as_slice())) {
                let dest = Rect::from_wh(img.size().width(), img.size().height());
                canvas.draw_image_rect(&skia_img, None, dest, &Paint::default());
            }
        }
        usvg::ImageKind::SVG(ref sub_tree) => {
            let dest = Rect::from_wh(img.size().width(), img.size().height());
            render_usvg_tree(canvas, sub_tree, dest, ObjectFit::Contain);
        }
    }
}

fn render_text_node(canvas: &Canvas, text: &usvg::Text) {
    render_group(canvas, text.flattened());
}

fn convert_blend_mode(bm: usvg::BlendMode) -> BlendMode {
    match bm {
        usvg::BlendMode::Normal => BlendMode::SrcOver,
        usvg::BlendMode::Multiply => BlendMode::Multiply,
        usvg::BlendMode::Screen => BlendMode::Screen,
        usvg::BlendMode::Overlay => BlendMode::Overlay,
        usvg::BlendMode::Darken => BlendMode::Darken,
        usvg::BlendMode::Lighten => BlendMode::Lighten,
        usvg::BlendMode::ColorDodge => BlendMode::ColorDodge,
        usvg::BlendMode::ColorBurn => BlendMode::ColorBurn,
        usvg::BlendMode::HardLight => BlendMode::HardLight,
        usvg::BlendMode::SoftLight => BlendMode::SoftLight,
        usvg::BlendMode::Difference => BlendMode::Difference,
        usvg::BlendMode::Exclusion => BlendMode::Exclusion,
        usvg::BlendMode::Hue => BlendMode::Hue,
        usvg::BlendMode::Saturation => BlendMode::Saturation,
        usvg::BlendMode::Color => BlendMode::Color,
        usvg::BlendMode::Luminosity => BlendMode::Luminosity,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use skia_safe::surfaces;

    #[test]
    fn test_parse_and_render_basic_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">
            <rect x="10" y="10" width="180" height="180" rx="20" fill="#38bdf8" stroke="#0284c7" stroke-width="4"/>
            <circle cx="100" cy="100" r="50" fill="#f43f5e"/>
        </svg>"##;

        let tree = parse_svg_str(svg).expect("Failed to parse basic SVG");
        assert_eq!(tree.size().width(), 200.0);
        assert_eq!(tree.size().height(), 200.0);

        let mut surface = surfaces::raster_n32_premul((200, 200)).expect("surface");
        let dest = Rect::from_wh(200.0, 200.0);
        render_usvg_tree(surface.canvas(), &tree, dest, ObjectFit::Contain);
    }

    #[test]
    fn test_parse_and_render_gradient_and_dashes_svg() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="150">
            <defs>
                <linearGradient id="grad1" x1="0%" y1="0%" x2="100%" y2="0%">
                    <stop offset="0%" stop-color="#4f46e5" stop-opacity="1"/>
                    <stop offset="100%" stop-color="#ec4899" stop-opacity="1"/>
                </linearGradient>
            </defs>
            <rect width="300" height="150" fill="url(#grad1)"/>
            <line x1="20" y1="75" x2="280" y2="75" stroke="#ffffff" stroke-width="6" stroke-dasharray="10 5" stroke-linecap="round"/>
        </svg>"##;

        let tree = parse_svg_str(svg).expect("Failed to parse gradient SVG");
        let mut surface = surfaces::raster_n32_premul((300, 150)).expect("surface");
        let dest = Rect::from_wh(300.0, 150.0);
        render_usvg_tree(surface.canvas(), &tree, dest, ObjectFit::Fill);
    }

    fn percent_encode(bytes: &[u8]) -> String {
        let mut out = String::new();
        for byte in bytes {
            out.push_str(&format!("%{:02X}", byte));
        }
        out
    }

    fn svg_rect() -> &'static str {
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#ff0000"/></svg>"##
    }

    #[test]
    fn test_svg_cache_accepts_data_uris() {
        use base64::Engine;

        let svg = svg_rect();
        let cache = SvgCache::new();

        let b64 = base64::engine::general_purpose::STANDARD.encode(svg);
        let tree = cache
            .get_or_load(&format!("data:image/svg+xml;base64,{}", b64))
            .expect("base64 SVG data URI");
        assert_eq!(tree.size().width(), 40.0);

        let encoded = percent_encode(svg.as_bytes());
        let tree = cache
            .get_or_load(&format!("data:image/svg+xml,{}", encoded))
            .expect("percent-encoded SVG data URI");
        assert_eq!(tree.size().height(), 40.0);

        let tree = cache
            .get_or_load(&format!("DATA:IMAGE/SVG+XML,{}", encoded))
            .expect("uppercase SVG data URI");
        assert_eq!(tree.size().width(), 40.0);
    }

    #[test]
    fn test_is_svg_source() {
        assert!(is_svg_source("icon.svg"));
        assert!(is_svg_source("ICON.SVG"));
        assert!(is_svg_source("icon.svg?v=1"));
        assert!(is_svg_source("icon.svg#frag"));
        assert!(is_svg_source("C:\\assets\\icon.SVG"));
        assert!(is_svg_source("<svg/>"));
        assert!(is_svg_source("<?xml version=\"1.0\"?><svg/>"));
        assert!(is_svg_source("data:image/svg+xml;base64,PHN2Zy8+"));
        assert!(is_svg_source("data:text/plain,<svg/>"));

        assert!(!is_svg_source("photo.png"));
        assert!(!is_svg_source("photo.svg.png"));
        assert!(!is_svg_source("data:text/plain,%3Csvg%2F%3E"));
        assert!(!is_svg_source(""));
        assert!(!is_svg_source("   "));
    }

    fn render_at_position(pos: &str, probe_x: i32) -> bool {
        let tree = parse_svg_str(svg_rect()).unwrap();
        let mut surface = surfaces::raster_n32_premul((200, 100)).expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_usvg_tree_in_box(
            surface.canvas(),
            &tree,
            Rect::from_wh(200.0, 100.0),
            ObjectFit::Contain,
            Some(pos),
        );
        let color = surface
            .peek_pixels()
            .expect("pixels")
            .get_color((probe_x, 50));
        color.a() > 0 && color.r() > 200
    }

    #[test]
    fn test_svg_object_position_offsets() {
        assert!(render_at_position("left center", 25));
        assert!(!render_at_position("left center", 125));

        assert!(render_at_position("center", 75));
        assert!(render_at_position("center", 125));
        assert!(!render_at_position("center", 25));

        assert!(render_at_position("right center", 125));
        assert!(!render_at_position("right center", 25));
    }

    #[test]
    fn test_svg_text_renders_with_system_fonts() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 80"><text x="100" y="50" text-anchor="middle" fill="#ff0000" font-family="sans-serif" font-size="36" font-weight="800">HELLO</text></svg>"##;
        let tree = parse_svg_str(svg).expect("parse SVG with <text>");
        let mut surface = surfaces::raster_n32_premul((200, 80)).expect("surface");
        surface.canvas().clear(skia_safe::Color::TRANSPARENT);
        render_usvg_tree(
            surface.canvas(),
            &tree,
            Rect::from_wh(200.0, 80.0),
            ObjectFit::Contain,
        );
        let mut pixels = vec![0u8; 200 * 80 * 4];
        let info = skia_safe::ImageInfo::new_n32_premul((200, 80), None);
        assert!(surface.read_pixels(&info, &mut pixels, 200 * 4, (0, 0)));
        let non_empty = pixels.chunks_exact(4).filter(|px| px[3] > 0).count();
        assert!(non_empty > 40, "SVG <text> must render visible glyph pixels, got {}", non_empty);
    }
}
