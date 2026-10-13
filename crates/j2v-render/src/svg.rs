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
        let mut map = self.cache.lock().map_err(|e| e.to_string())?;
        if let Some(tree) = map.get(src) {
            return Ok(tree.clone());
        }

        let bytes = if src.starts_with("data:image/svg+xml") {
            let data_part = if let Some(idx) = src.find(',') {
                &src[idx + 1..]
            } else {
                src
            };
            if src.contains(";base64,") {
                use base64::Engine;
                base64::engine::general_purpose::STANDARD
                    .decode(data_part)
                    .map_err(|e| format!("Base64 decode error: {}", e))?
            } else {
                data_part.as_bytes().to_vec()
            }
        } else if src.trim_start().starts_with('<') {
            src.as_bytes().to_vec()
        } else if src.starts_with("http://") || src.starts_with("https://") {
            reqwest::blocking::get(src)
                .map_err(|e| format!("Failed to fetch SVG '{}': {}", src, e))?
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

/// Parses raw SVG byte data into a normalized `usvg::Tree`.
pub fn parse_svg(svg_data: &[u8]) -> Result<usvg::Tree, String> {
    let mut opt = usvg::Options::default();
    opt.font_family = "sans-serif".to_string();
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
    let svg_w = tree.size().width();
    let svg_h = tree.size().height();

    if svg_w <= 0.0 || svg_h <= 0.0 || dest_rect.width() <= 0.0 || dest_rect.height() <= 0.0 {
        return;
    }

    let box_w = dest_rect.width();
    let box_h = dest_rect.height();

    let (scale_x, scale_y, offset_x, offset_y) = match object_fit {
        ObjectFit::Fill => (
            box_w / svg_w,
            box_h / svg_h,
            dest_rect.left(),
            dest_rect.top(),
        ),
        ObjectFit::Contain => {
            let scale = (box_w / svg_w).min(box_h / svg_h);
            let w = svg_w * scale;
            let h = svg_h * scale;
            (
                scale,
                scale,
                dest_rect.left() + (box_w - w) * 0.5,
                dest_rect.top() + (box_h - h) * 0.5,
            )
        }
        ObjectFit::Cover => {
            let scale = (box_w / svg_w).max(box_h / svg_h);
            let w = svg_w * scale;
            let h = svg_h * scale;
            (
                scale,
                scale,
                dest_rect.left() + (box_w - w) * 0.5,
                dest_rect.top() + (box_h - h) * 0.5,
            )
        }
        ObjectFit::None => (
            1.0,
            1.0,
            dest_rect.left() + (box_w - svg_w) * 0.5,
            dest_rect.top() + (box_h - svg_h) * 0.5,
        ),
    };

    canvas.save();

    // Clip to destination rectangle if Cover mode overflows
    if matches!(object_fit, ObjectFit::Cover) {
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
}
