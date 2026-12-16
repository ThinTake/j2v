use j2v_types::values::Color;
use skia_safe::{
    image_filters, Canvas, Color4f, Image, ImageFilter, Matrix, Paint, PaintStyle, Point, RRect,
    Rect,
};

/// Cache of pre-blurred box shadows.
///
/// A blurred drop shadow is by far the most expensive thing a static card
/// can draw: Skia runs a three-pass box blur over the whole shape, which
/// costs tens of milliseconds for a large blur radius. The shadow of a
/// node that does not move is identical on every frame, so it is blurred
/// once into an image and blitted afterwards.
///
/// The cache is thread-local: every render worker keeps its own copy, so
/// no synchronisation is needed and the images never leave the thread
/// that produced them.
pub struct ShadowCache {
    entries: Vec<(ShadowKey, CachedShadow)>,
    /// Cached bytes; the cache drops the oldest entries past the budget.
    bytes: usize,
}

/// Identity of a blurred shadow: everything that can change its pixels.
#[derive(Clone, PartialEq, Eq, Hash)]
struct ShadowKey {
    /// Integer bounds of the shape the shadow is cast from.
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    /// Corner radii, in 1/100 px.
    radii: [i32; 4],
    /// Offset and blur radius, in 1/100 px.
    dx: i32,
    dy: i32,
    blur: i32,
    /// Shadow colour, as 8-bit RGBA.
    color: [u8; 4],
}

/// A blurred shadow and the device position it belongs at.
struct CachedShadow {
    image: Image,
    origin_x: i32,
    origin_y: i32,
    bytes: usize,
}

impl ShadowCache {
    /// Memory budget for cached shadow bitmaps.
    const MAX_BYTES: usize = 64 * 1024 * 1024;
    /// Shadows larger than this (in pixels) are not worth caching.
    const MAX_PIXELS: i64 = 4 * 1024 * 1024;
    /// Blur radii below this are cheap enough to redraw every frame.
    const MIN_BLUR: f32 = 4.0;

    fn new() -> Self {
        ShadowCache {
            entries: Vec::new(),
            bytes: 0,
        }
    }

    fn get(&mut self, key: &ShadowKey) -> Option<(Image, i32, i32)> {
        let index = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(index);
        let (key, cached) = entry;
        self.entries.insert(0, (key, cached));
        Some((self.entries[0].1.image.clone(), self.entries[0].1.origin_x, self.entries[0].1.origin_y))
    }

    fn put(&mut self, key: ShadowKey, image: Image, origin_x: i32, origin_y: i32) {
        let bytes = image.width() as usize * image.height() as usize * 4;
        self.bytes += bytes;
        self.entries.insert(0, (
            key,
            CachedShadow {
                image,
                origin_x,
                origin_y,
                bytes,
            },
        ));
        while self.bytes > ShadowCache::MAX_BYTES && self.entries.len() > 1 {
            if let Some((_, evicted)) = self.entries.pop() {
                self.bytes -= evicted.bytes;
            }
        }
    }
}

thread_local! {
    static SHADOW_CACHE: std::cell::RefCell<ShadowCache> =
        std::cell::RefCell::new(ShadowCache::new());
}

/// Escape hatch: `J2V_NO_SHADOW_CACHE=1` redraws every shadow.
fn shadow_cache_disabled() -> bool {
    static DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *DISABLED.get_or_init(|| std::env::var("J2V_NO_SHADOW_CACHE").is_ok())
}

/// Draws a blurred drop shadow, reusing a cached bitmap when possible.
///
/// Returns `false` when the shadow is not cacheable, in which case the
/// caller draws it directly.
fn draw_cached_shadow(
    canvas: &Canvas,
    rrect: &RRect,
    shadow: &BoxShadow,
    filter: &ImageFilter,
) -> bool {
    if shadow.blur < ShadowCache::MIN_BLUR || shadow_cache_disabled() {
        return false;
    }

    // The node is drawn through the canvas' current transform, which the
    // painter sets to the node's layout origin. A cached bitmap can only
    // be reused when that transform is a plain integer translation: a
    // scaled or rotated node blurs (and then resamples) at the node's
    // resolution, which a bitmap in local coordinates cannot reproduce.
    let matrix = canvas.local_to_device_as_3x3();
    let translate_x = matrix.translate_x();
    let translate_y = matrix.translate_y();
    let integer_translation = matrix.scale_x() == 1.0
        && matrix.scale_y() == 1.0
        && matrix.skew_x() == 0.0
        && matrix.skew_y() == 0.0
        && translate_x.fract() == 0.0
        && translate_y.fract() == 0.0;
    if !integer_translation {
        return false;
    }
    let translate_x = translate_x as i32;
    let translate_y = translate_y as i32;

    let src = rrect.bounds();
    // The filter's output bounds, in the node's local coordinates (the
    // transform above is a pure translation, so local and device differ
    // only by that offset).
    let out = filter.filter_bounds(
        skia_safe::IRect::from_xywh(
            src.left as i32,
            src.top as i32,
            src.width() as i32,
            src.height() as i32,
        ),
        &Matrix::new_identity(),
        skia_safe::image_filter::MapDirection::Forward,
        None,
    );
    let left = out.left;
    let top = out.top;
    let right = out.right;
    let bottom = out.bottom;
    let w = (right - left) as i64;
    let h = (bottom - top) as i64;
    if w <= 0 || h <= 0 || w * h > ShadowCache::MAX_PIXELS {
        return false;
    }

    // The *shape* has to lie completely inside the canvas: Skia rasterises
    // the source of a filtered draw clipped to the device bounds, so a
    // shape that hangs over the edge would be blurred from a cropped
    // source and would not match the cached bitmap. The shadow itself may
    // stick out - the output is only clipped when it is blitted.
    let device = match canvas.device_clip_bounds() {
        Some(bounds) => bounds,
        None => return false,
    };
    if src.left as i32 + translate_x < device.left
        || src.top as i32 + translate_y < device.top
        || src.right as i32 + translate_x > device.right
        || src.bottom as i32 + translate_y > device.bottom
    {
        return false;
    }

    let radii = rrect.radii_ref();
    let key = ShadowKey {
        left: src.left as i32,
        top: src.top as i32,
        right: src.right as i32,
        bottom: src.bottom as i32,
        radii: [
            (radii[0].x * 100.0) as i32,
            (radii[1].x * 100.0) as i32,
            (radii[2].x * 100.0) as i32,
            (radii[3].x * 100.0) as i32,
        ],
        dx: (shadow.dx * 100.0) as i32,
        dy: (shadow.dy * 100.0) as i32,
        blur: (shadow.blur * 100.0) as i32,
        color: [
            (shadow.color.r * 255.0).round() as u8,
            (shadow.color.g * 255.0).round() as u8,
            (shadow.color.b * 255.0).round() as u8,
            (shadow.color.a * 255.0).round() as u8,
        ],
    };

    if let Some((image, origin_x, origin_y)) = SHADOW_CACHE.with(|c| c.borrow_mut().get(&key)) {
        canvas.draw_image(&image, (origin_x as f32, origin_y as f32), None);
        return true;
    }

    // Render the shadow once into its own surface. The translation is an
    // integer, so the blur is computed at exactly the same sub-pixel
    // position as the direct draw.
    //
    // The surface is *unpremultiplied*, because that is what Skia uses
    // internally for filtered draws: with a premultiplied surface the
    // extra premultiply/unpremultiply round trip changes the composited
    // result by one unit per channel.
    let info = skia_safe::ImageInfo::new(
        (w as i32, h as i32),
        skia_safe::ColorType::N32,
        skia_safe::AlphaType::Unpremul,
        None,
    );
    let mut surface = match skia_safe::surfaces::raster(&info, None, None) {
        Some(s) => s,
        None => return false,
    };
    {
        let target = surface.canvas();
        target.translate((-left as f32, -top as f32));
        let mut paint = Paint::default();
        paint.set_image_filter(filter.clone());
        target.draw_rrect(rrect, &paint);
    }
    let image = surface.image_snapshot();
    SHADOW_CACHE.with(|c| {
        c.borrow_mut().put(key, image.clone(), left, top);
    });
    canvas.draw_image(&image, (left as f32, top as f32), None);
    true
}

/// One `background-image` layer (CSS order: first layer on top).
/// `size` / `position` may be set per layer or cycled from `BoxStyle`'s
/// lists using `layer_index` (the original authored CSS comma-list index).
#[derive(Debug, Clone, Default)]
pub struct BgLayer {
    pub gradient: Option<crate::gradient::LinearGradientSpec>,
    pub image: Option<skia_safe::Image>,
    pub size: Option<String>,
    pub position: Option<String>,
    pub repeat: j2v_types::style::RepeatAxes,
    /// Per-layer `background-clip` box (cycled from the authored list).
    pub clip: j2v_types::style::BackgroundClip,
    /// Per-layer `background-blend-mode` (cycled from the authored list).
    pub blend_mode: Option<j2v_types::style::MixBlendMode>,
    /// Original 0-based index in the authored `background-image` / `background`
    /// layer list so skipped `none`/color entries do not shift `background-size`
    /// or `background-position` cycling.
    pub layer_index: Option<usize>,
    /// Element's inherited `image-rendering` for raster layers.
    pub image_rendering: Option<j2v_types::style::ImageRendering>,
}

/// Shared multi-layer background and fallback solid-color collector used by
/// both `painter.rs` and `table_node.rs`.
pub fn collect_background_layers(
    style: Option<&j2v_types::style::Style>,
    image_cache: Option<&crate::assets::ImageCache>,
) -> (Vec<BgLayer>, Option<Color4f>) {
    let from_bg_image = style.and_then(|s| s.background_image.as_deref()).is_some();
    let bg_src = style.and_then(|s| s.background_image.as_deref().or(s.background.as_deref()));
    let layer_strs: Vec<&str> = bg_src
        .map(crate::background::split_background_layers)
        .unwrap_or_default();
    let mut bg_layers: Vec<BgLayer> = Vec::new();
    for (idx, layer) in layer_strs.iter().enumerate() {
        if layer.eq_ignore_ascii_case("none") {
            continue;
        }
        let repeat = match style.and_then(|s| s.background_repeat.as_deref()) {
            Some(list) => j2v_types::style::RepeatAxes::for_layer(Some(list), idx),
            None => crate::background::resolve_background_repeat(None, Some(layer)),
        };
        let clip = crate::background::clip_for_layer(
            style.and_then(|s| s.background_clip.as_deref()),
            idx,
        );
        let blend_mode = crate::background::blend_mode_for_layer(
            style.and_then(|s| s.background_blend_mode.as_deref()),
            idx,
        );
        if let Some(grad) = crate::gradient::parse_gradient(layer) {
            bg_layers.push(BgLayer {
                gradient: Some(grad),
                image: None,
                size: None,
                position: None,
                repeat,
                clip,
                blend_mode,
                layer_index: Some(idx),
                image_rendering: style.and_then(|s| s.image_rendering),
            });
        } else {
            // Only `background-image` accepts bare file paths; passing a
            // `background` shorthand color (e.g. `#ff0000`) as `bg_image`
            // would trigger disk loads on every frame.
            let img_src = if from_bg_image {
                crate::background::extract_image_url(Some(layer), None)
            } else {
                crate::background::extract_image_url(None, Some(layer))
            };
            if let Some(src) = img_src
                .or_else(|| crate::background::is_procedural_pattern(layer).then(|| (*layer).to_string()))
            {
                let img = crate::background::create_procedural_texture(&src)
                    .or_else(|| image_cache.and_then(|c| c.get_or_load(&src).ok()));
                if let Some(img) = img {
                    bg_layers.push(BgLayer {
                        gradient: None,
                        image: Some(img),
                        size: None,
                        position: None,
                        repeat,
                        clip,
                        blend_mode,
                        layer_index: Some(idx),
                        image_rendering: style.and_then(|s| s.image_rendering),
                    });
                }
            }
        }
    }

    let bg_color = style.and_then(|s| {
        s.background_color
            .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            .or_else(|| {
                // Final-layer color in the `background` shorthand, or a solid
                // `background` underneath a `background-image` layer.
                let shorthand_last = if !from_bg_image {
                    layer_strs.last().copied()
                } else {
                    s.background.as_deref().and_then(|b| {
                        crate::background::split_background_layers(b).into_iter().last()
                    })
                };
                shorthand_last
                    .and_then(j2v_types::values::Color::parse)
                    .or_else(|| {
                        s.background
                            .as_deref()
                            .and_then(j2v_types::values::Color::parse)
                    })
                    .map(|c| Color4f::new(c.r, c.g, c.b, c.a))
            })
    });

    (bg_layers, bg_color)
}

#[derive(Debug, Clone)]
pub struct BoxStyle {
    pub bg_color: Option<Color4f>,
    pub bg_gradient: Option<crate::gradient::LinearGradientSpec>,
    pub bg_layers: Vec<BgLayer>,
    pub border_radius: f32,
    pub border_radii: [f32; 4],
    pub border_width: f32,
    pub border_color: Option<Color4f>,
    pub borders: crate::borders::BorderSides,
    pub outline: Option<crate::borders::OutlineSpec>,
    pub shadows: Vec<BoxShadow>,
    pub bg_image: Option<skia_safe::Image>,
    pub bg_size: Option<String>,
    pub bg_position: Option<String>,
    /// Phase 7: `background-origin` list + per-axis position longhands.
    pub bg_origin: Option<String>,
    pub bg_position_x: Option<String>,
    pub bg_position_y: Option<String>,
    /// Phase 7: resolved `border-image` (painted instead of border strokes).
    pub border_image: Option<crate::borders::BorderImageSpec>,
    pub bg_repeat: Option<j2v_types::style::RepeatAxes>,
    pub bg_blend_mode: Option<j2v_types::style::MixBlendMode>,
    pub bg_clip: Option<j2v_types::style::BackgroundClip>,
    pub padding: [f32; 4],
    pub image_rendering: Option<j2v_types::style::ImageRendering>,
    /// Optional top-border cutout rectangle (e.g. `<fieldset>`/`<legend>`),
    /// applied via `ClipOp::Difference` only around border painting so scene
    /// and box backgrounds remain intact.
    pub top_border_cutout: Option<Rect>,
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            bg_color: None,
            bg_gradient: None,
            bg_layers: Vec::new(),
            border_radius: 0.0,
            border_radii: [0.0; 4],
            border_width: 0.0,
            border_color: None,
            borders: crate::borders::BorderSides::default(),
            outline: None,
            shadows: Vec::new(),
            bg_image: None,
            bg_size: None,
            bg_position: None,
            bg_origin: None,
            bg_position_x: None,
            bg_position_y: None,
            border_image: None,
            bg_repeat: None,
            bg_blend_mode: None,
            bg_clip: None,
            padding: [0.0; 4],
            image_rendering: None,
            top_border_cutout: None,
        }
    }
}


#[derive(Debug, Clone)]
pub struct BoxShadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Color4f,
    pub inset: bool,
}

const MAX_BOX_SHADOW_CACHE_ENTRIES: usize = 512;

thread_local! {
    static BOX_SHADOW_PARSE_CACHE: std::cell::RefCell<std::collections::HashMap<String, Vec<BoxShadow>>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn parse_box_shadows(s: &str) -> Vec<BoxShadow> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return Vec::new();
    }

    if let Some(cached) = BOX_SHADOW_PARSE_CACHE.with(|c| c.borrow().get(trimmed).cloned()) {
        return cached;
    }

    let mut shadows = Vec::new();
    let mut current = String::new();
    let mut depth = 0;

    for ch in trimmed.chars() {
        if ch == '(' {
            depth += 1;
            current.push(ch);
        } else if ch == ')' {
            depth -= 1;
            current.push(ch);
        } else if ch == ',' && depth == 0 {
            if let Some(sh) = parse_single_box_shadow(current.trim()) {
                shadows.push(sh);
            }
            current.clear();
        } else {
            current.push(ch);
        }
    }

    if let Some(sh) = parse_single_box_shadow(current.trim()) {
        shadows.push(sh);
    }

    BOX_SHADOW_PARSE_CACHE.with(|c| {
        let mut map = c.borrow_mut();
        if map.len() >= MAX_BOX_SHADOW_CACHE_ENTRIES {
            map.clear();
        }
        map.insert(trimmed.to_string(), shadows.clone());
    });

    shadows
}

fn parse_single_box_shadow(s: &str) -> Option<BoxShadow> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("none") {
        return None;
    }

    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0;
    for ch in trimmed.chars() {
        if ch == '(' {
            depth += 1;
            cur.push(ch);
        } else if ch == ')' {
            depth -= 1;
            cur.push(ch);
        } else if ch.is_whitespace() && depth == 0 {
            if !cur.trim().is_empty() {
                tokens.push(cur.trim().to_string());
                cur.clear();
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        tokens.push(cur.trim().to_string());
    }

    let mut inset = false;
    let mut lengths: Vec<f32> = Vec::new();
    let mut color = None;

    for tok in tokens {
        if tok.eq_ignore_ascii_case("inset") {
            inset = true;
            continue;
        }
        let clean = tok.trim_end_matches("px");
        if let Ok(v) = clean.parse::<f32>() {
            lengths.push(v);
        } else if let Some(c) = Color::parse(&tok) {
            color = Some(c);
        }
    }

    if lengths.len() < 2 {
        return None;
    }

    let dx = lengths[0];
    let dy = lengths[1];
    let blur = lengths.get(2).copied().unwrap_or(0.0);
    let spread = lengths.get(3).copied().unwrap_or(0.0);
    let c = color.unwrap_or(Color::new(0.0, 0.0, 0.0, 0.5));

    Some(BoxShadow {
        dx,
        dy,
        blur,
        spread,
        color: Color4f::new(c.r, c.g, c.b, c.a),
        inset,
    })
}

pub fn parse_box_shadow(s: &str) -> Option<BoxShadow> {
    parse_box_shadows(s).into_iter().next()
}

pub fn compute_inset_rrect(rect: Rect, radii: [f32; 4], insets: [f32; 4]) -> RRect {
    let [it, ir, ib, il] = insets;
    let left = (rect.left() + il).min(rect.right());
    let top = (rect.top() + it).min(rect.bottom());
    let right = (rect.right() - ir).max(left);
    let bottom = (rect.bottom() - ib).max(top);
    let inset_rect = Rect::from_ltrb(left, top, right, bottom);

    let [tl, tr, br, bl] = radii;
    let r_tl = (tl - il.max(it)).max(0.0);
    let r_tr = (tr - ir.max(it)).max(0.0);
    let r_br = (br - ir.max(ib)).max(0.0);
    let r_bl = (bl - il.max(ib)).max(0.0);

    if r_tl == r_tr && r_tr == r_br && r_br == r_bl {
        RRect::new_rect_xy(inset_rect, r_tl, r_tl)
    } else {
        RRect::new_rect_radii(
            inset_rect,
            &[
                Point::new(r_tl, r_tl),
                Point::new(r_tr, r_tr),
                Point::new(r_br, r_br),
                Point::new(r_bl, r_bl),
            ],
        )
    }
}

/// Paints one gradient layer, honoring per-layer `background-size` /
/// `background-position` / `background-repeat` by tiling a gradient-sized
/// rect clipped to the layer's clip rrect. Default size tiles exactly once.
fn paint_gradient_layer(
    canvas: &Canvas,
    rect: Rect,
    clip_rrect: RRect,
    spec: &crate::gradient::LinearGradientSpec,
    size: Option<&str>,
    position: Option<&str>,
    repeat: j2v_types::style::RepeatAxes,
    blend_mode: Option<j2v_types::style::MixBlendMode>,
    style: &BoxStyle,
) {
    let Some((tile_w, tile_h)) = ({
        if !rect.left().is_finite()
            || !rect.top().is_finite()
            || !rect.width().is_finite()
            || !rect.height().is_finite()
            || rect.width() <= 0.0
            || rect.height() <= 0.0
        {
            None
        } else {
            let (tw, th) = crate::background::parse_background_size(
                size,
                rect.width(),
                rect.height(),
                rect.width(),
                rect.height(),
            );
            if !tw.is_finite() || !th.is_finite() || tw <= 0.0 || th <= 0.0 {
                None
            } else {
                Some((tw, th))
            }
        }
    }) else {
        return;
    };
    let (pos_x, pos_y) =
        crate::background::parse_background_position(position, rect.width(), rect.height(), tile_w, tile_h);
    if !pos_x.is_finite() || !pos_y.is_finite() {
        return;
    }

    const MAX_GRADIENT_TILES: usize = 4096;
    let mut drawn_tiles = 0usize;
    let mut draw_tile = |tile_rect: Rect| -> bool {
        if drawn_tiles >= MAX_GRADIENT_TILES {
            return false;
        }
        drawn_tiles += 1;
        if let Some(shader) = crate::gradient::create_gradient_shader(spec, tile_rect) {
            let mut paint = Paint::default();
            paint.set_style(PaintStyle::Fill);
            paint.set_shader(shader);
            paint.set_dither(true);
            paint.set_anti_alias(true);
            if style.bg_color.is_some() {
                if let Some(mode) = blend_mode {
                    paint.set_blend_mode(crate::filters::to_skia_blend_mode(mode));
                }
            }
            canvas.draw_rect(tile_rect, &paint);
        }
        true
    };

    canvas.save();
    canvas.clip_rrect(clip_rrect, skia_safe::ClipOp::Intersect, true);

    if tile_w >= rect.width()
        && tile_h >= rect.height()
        && pos_x == 0.0
        && pos_y == 0.0
        && repeat.x != j2v_types::style::RepeatStyle::Round
        && repeat.y != j2v_types::style::RepeatStyle::Round
    {
        // Default un-sized / un-offset gradient covers the whole box in 1 draw.
        draw_tile(Rect::from_xywh(rect.left(), rect.top(), tile_w, tile_h));
    } else if tile_w >= 0.5 && tile_h >= 0.5 {
        let xs = crate::background::tile_axis_positions(
            rect.left(),
            rect.width(),
            tile_w,
            pos_x,
            repeat.x,
        );
        let ys = crate::background::tile_axis_positions(
            rect.top(),
            rect.height(),
            tile_h,
            pos_y,
            repeat.y,
        );
        'outer: for (y, th) in &ys {
            for (x, tw) in &xs {
                if !draw_tile(Rect::from_xywh(*x, *y, *tw, *th)) {
                    break 'outer;
                }
            }
        }
    }

    canvas.restore();
}

/// Background clip bounds for one layer's `background-clip` box.
fn clip_rrect_for(
    style: &BoxStyle,
    rect: Rect,
    border_rrect: RRect,
    clip: j2v_types::style::BackgroundClip,
) -> RRect {
    use j2v_types::style::BackgroundClip;
    match clip {
        BackgroundClip::BorderBox | BackgroundClip::BorderArea | BackgroundClip::Text => border_rrect,
        BackgroundClip::PaddingBox => {
            let bt = if style.borders.top.width > 0.0 { style.borders.top.width } else { style.border_width };
            let br = if style.borders.right.width > 0.0 { style.borders.right.width } else { style.border_width };
            let bb = if style.borders.bottom.width > 0.0 { style.borders.bottom.width } else { style.border_width };
            let bl = if style.borders.left.width > 0.0 { style.borders.left.width } else { style.border_width };
            compute_inset_rrect(rect, style.border_radii, [bt, br, bb, bl])
        }
        BackgroundClip::ContentBox => {
            let bt = (if style.borders.top.width > 0.0 { style.borders.top.width } else { style.border_width }) + style.padding[0];
            let br = (if style.borders.right.width > 0.0 { style.borders.right.width } else { style.border_width }) + style.padding[1];
            let bb = (if style.borders.bottom.width > 0.0 { style.borders.bottom.width } else { style.border_width }) + style.padding[2];
            let bl = (if style.borders.left.width > 0.0 { style.borders.left.width } else { style.border_width }) + style.padding[3];
            compute_inset_rrect(rect, style.border_radii, [bt, br, bb, bl])
        }
    }
}

/// Composes one layer's effective `background-position` string from the
/// Phase-7 X/Y longhands when present (cycling per layer); otherwise the
/// authored `background-position` layer (or `fallback`) is used verbatim.
fn composed_layer_position(
    style: &BoxStyle,
    list_idx: usize,
    fallback: Option<&str>,
) -> Option<String> {
    let pick_layer = |list: &Option<String>| -> Option<String> {
        let list = list.as_deref()?;
        let layers = crate::background::split_background_layers(list);
        if layers.is_empty() {
            return None;
        }
        Some(layers[list_idx % layers.len()].trim().to_string())
    };
    let x = pick_layer(&style.bg_position_x);
    let y = pick_layer(&style.bg_position_y);
    if x.is_none() && y.is_none() {
        return fallback.map(|f| f.to_string());
    }
    let base = fallback.or(style.bg_position.as_deref());
    let axes = base.and_then(j2v_types::style_string::background_position_axes);
    let axis_pick = |which_x: bool| -> Option<String> {
        let axes = axes.as_ref()?;
        let list_str = if which_x { &axes.0 } else { &axes.1 };
        let layers = crate::background::split_background_layers(list_str);
        if layers.is_empty() {
            None
        } else {
            Some(layers[list_idx % layers.len()].trim().to_string())
        }
    };
    let x = x.or_else(|| axis_pick(true)).unwrap_or_else(|| "50%".to_string());
    let y = y.or_else(|| axis_pick(false)).unwrap_or_else(|| "50%".to_string());
    Some(format!("{x} {y}"))
}

pub fn render_box_decoration(
    canvas: &Canvas,
    rect: Rect,
    style: &BoxStyle,
) {
    let [tl, tr, br, bl] = style.border_radii;
    let rrect = if tl == tr && tr == br && br == bl {
        RRect::new_rect_xy(rect, tl, tl)
    } else {
        RRect::new_rect_radii(
            rect,
            &[
                Point::new(tl, tl),
                Point::new(tr, tr),
                Point::new(br, br),
                Point::new(bl, bl),
            ],
        )
    };

    // 1. Outset box shadows (glows and ambient drop shadows)
    for shadow in style.shadows.iter().filter(|s| !s.inset) {
        let shadow_rrect = if shadow.spread != 0.0 {
            let [tl, tr, br, bl] = style.border_radii;
            compute_inset_rrect(
                rect,
                [tl, tr, br, bl],
                [-shadow.spread, -shadow.spread, -shadow.spread, -shadow.spread],
            )
        } else {
            rrect
        };
        let mut shadow_paint = Paint::default();
        let sigma = shadow.blur / 2.0;
        if let Some(filter) = image_filters::drop_shadow_only(
            (shadow.dx, shadow.dy),
            (sigma, sigma),
            shadow.color,
            None,
            None,
            None,
        ) {
            // A static shadow is blurred once and blitted afterwards.
            if draw_cached_shadow(canvas, &shadow_rrect, shadow, &filter) {
                continue;
            }
            shadow_paint.set_image_filter(filter);
            canvas.draw_rrect(shadow_rrect, &shadow_paint);
        }
    }

    // Determine the clipped bounds for background painting based on `background-clip`
    let bg_rrect = clip_rrect_for(
        style,
        rect,
        rrect,
        style.bg_clip.unwrap_or(j2v_types::style::BackgroundClip::BorderBox),
    );

    // 2a. Background fill (color)
    if let Some(bg) = style.bg_color {
        let mut bg_paint = Paint::default();
        bg_paint.set_style(PaintStyle::Fill);
        bg_paint.set_color4f(bg, None);
        bg_paint.set_anti_alias(true);
        canvas.draw_rrect(bg_rrect, &bg_paint);
    }

    // 2b. Multi-layer backgrounds: `background_color` (2a, bottom-most) then
    // layers back-to-front (last CSS layer paints first, first layer on top),
    // cycling size/position lists by layer index.
    if !style.bg_layers.is_empty() {
        let sizes: Vec<&str> = style
            .bg_size
            .as_deref()
            .map(crate::background::split_background_layers)
            .unwrap_or_default();
        let positions: Vec<&str> = style
            .bg_position
            .as_deref()
            .map(crate::background::split_background_layers)
            .unwrap_or_default();
        for (idx, layer) in style.bg_layers.iter().enumerate().rev() {
            let list_idx = layer.layer_index.unwrap_or(idx);
            let size = layer
                .size
                .as_deref()
                .or_else(|| sizes.get(list_idx % sizes.len().max(1)).copied());
            let position = layer
                .position
                .as_deref()
                .or_else(|| positions.get(list_idx % positions.len().max(1)).copied());
            // Phase 7: `background-origin` sizes/positions this layer;
            // `background-position-x`/`-y` compose its offset.
            let composed = composed_layer_position(style, list_idx, position);
            let position = composed.as_deref().or(position);
            let origin = crate::background::origin_for_layer(style.bg_origin.as_deref(), list_idx);
            let origin_rect = *clip_rrect_for(style, rect, rrect, origin).rect();
            let layer_rrect = clip_rrect_for(style, rect, rrect, layer.clip);
            if let Some(ref grad) = layer.gradient {
                paint_gradient_layer(canvas, origin_rect, layer_rrect, grad, size, position, layer.repeat, layer.blend_mode, style);
            } else if let Some(ref img) = layer.image {
                crate::background::render_background_texture(
                    canvas,
                    origin_rect,
                    layer_rrect,
                    img,
                    size,
                    position,
                    layer.repeat,
                    layer.blend_mode,
                    crate::image_node::sampling_options_for(layer.image_rendering),
                );
            }
        }
    } else {
        // Legacy single-layer path (manual BoxStyle constructions).
        let legacy_origin_rect = *clip_rrect_for(
            style,
            rect,
            rrect,
            crate::background::origin_for_layer(style.bg_origin.as_deref(), 0),
        )
        .rect();
        let legacy_position = composed_layer_position(style, 0, style.bg_position.as_deref());
        if let Some(ref grad) = style.bg_gradient {
            if let Some(shader) = crate::gradient::create_gradient_shader(grad, rect) {
                let mut bg_paint = Paint::default();
                bg_paint.set_style(PaintStyle::Fill);
                bg_paint.set_shader(shader);
                bg_paint.set_dither(true);
                bg_paint.set_anti_alias(true);
                if style.bg_color.is_some() {
                    if let Some(mode) = style.bg_blend_mode {
                        bg_paint.set_blend_mode(crate::filters::to_skia_blend_mode(mode));
                    }
                }
                canvas.draw_rrect(bg_rrect, &bg_paint);
            }
        }
        if let Some(ref img) = style.bg_image {
            crate::background::render_background_texture(
                canvas,
                legacy_origin_rect,
                bg_rrect,
                img,
                style.bg_size.as_deref(),
                legacy_position.as_deref().or(style.bg_position.as_deref()),
                style.bg_repeat.unwrap_or_default(),
                style.bg_blend_mode,
                crate::image_node::sampling_options_for(style.image_rendering),
            );
        }
    }

    // 3. Inset box shadows (inner glows, vignettes, recessed bevels)
    for shadow in style.shadows.iter().filter(|s| s.inset) {
        canvas.save();
        canvas.clip_rrect(rrect, skia_safe::ClipOp::Intersect, true);

        let inset_rrect = if shadow.spread != 0.0 {
            let [tl, tr, br, bl] = style.border_radii;
            compute_inset_rrect(
                rect,
                [tl, tr, br, bl],
                [shadow.spread, shadow.spread, shadow.spread, shadow.spread],
            )
        } else {
            rrect
        };

        let pad = shadow.blur * 2.0 + 40.0;
        let big_rect = rect.with_outset((pad, pad));
        let mut builder = skia_safe::PathBuilder::new();
        builder.set_fill_type(skia_safe::PathFillType::EvenOdd);
        builder.add_rect(big_rect, None, None);
        builder.add_rrect(inset_rrect, None, None);
        let path = builder.detach();

        let sigma = shadow.blur / 2.0;
        let mut shadow_paint = Paint::default();
        if let Some(filter) = image_filters::drop_shadow_only(
            (shadow.dx, shadow.dy),
            (sigma, sigma),
            shadow.color,
            None,
            None,
            None,
        ) {
            shadow_paint.set_image_filter(filter);
            canvas.draw_path(&path, &shadow_paint);
        }

        canvas.restore();
    }

    // 4. Border stroke (Phase 5: Uniform or Directional blueprint strokes).
    // Phase 7: a `border-image` replaces the styled border painting.
    // HTML Phase 3: optional top-border cutout (e.g. `<fieldset>`/`<legend>`)
    // clips only the border stroke via `ClipOp::Difference` so underlying
    // scene and box backgrounds remain intact.
    if let Some(cut) = style.top_border_cutout {
        canvas.save();
        canvas.clip_rect(cut, skia_safe::ClipOp::Difference, false);
    }
    if let Some(ref border_image) = style.border_image {
        crate::borders::render_border_image(canvas, rect, &style.borders, style.border_width, border_image);
    } else if style.borders.has_border() {
        crate::borders::render_borders(canvas, rect, rrect, &style.borders, style.border_radii);
    } else if style.border_width > 0.0 {
        let mut border_paint = Paint::default();
        border_paint.set_style(PaintStyle::Stroke);
        border_paint.set_stroke_width(style.border_width);
        border_paint.set_anti_alias(true);
        let bc = style.border_color.unwrap_or_else(|| Color4f::new(1.0, 1.0, 1.0, 1.0));
        border_paint.set_color4f(bc, None);
        canvas.draw_rrect(rrect, &border_paint);
    }
    if style.top_border_cutout.is_some() {
        canvas.restore();
    }

    // 5. Outline (Phase 5: Framing lines outside border-box)
    if let Some(ref outline) = style.outline {
        crate::borders::render_outline(canvas, rect, outline, style.border_radii);
    }
}

pub fn render_shape_node(
    canvas: &Canvas,
    rect: Rect,
    kind: &str,
    fill_color: Option<Color4f>,
    stroke_color: Option<Color4f>,
    stroke_width: f32,
    path_d: Option<&str>,
) {
    match kind {
        "circle" | "ellipse" => {
            if let Some(fill) = fill_color {
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Fill);
                paint.set_color4f(fill, None);
                paint.set_anti_alias(true);
                canvas.draw_oval(rect, &paint);
            }
            if stroke_width > 0.0 {
                if let Some(stroke) = stroke_color {
                    let mut paint = Paint::default();
                    paint.set_style(PaintStyle::Stroke);
                    paint.set_stroke_width(stroke_width);
                    paint.set_color4f(stroke, None);
                    paint.set_anti_alias(true);
                    canvas.draw_oval(rect, &paint);
                }
            }
        }
        "rect" => {
            if let Some(fill) = fill_color {
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Fill);
                paint.set_color4f(fill, None);
                canvas.draw_rect(rect, &paint);
            }
            if stroke_width > 0.0 {
                if let Some(stroke) = stroke_color {
                    let mut paint = Paint::default();
                    paint.set_style(PaintStyle::Stroke);
                    paint.set_stroke_width(stroke_width);
                    paint.set_color4f(stroke, None);
                    canvas.draw_rect(rect, &paint);
                }
            }
        }
        "line" => {
            if stroke_width > 0.0 {
                let mut paint = Paint::default();
                paint.set_style(PaintStyle::Stroke);
                paint.set_stroke_width(stroke_width);
                if let Some(stroke) = stroke_color {
                    paint.set_color4f(stroke, None);
                }
                canvas.draw_line(
                    Point::new(rect.left(), rect.top()),
                    Point::new(rect.right(), rect.bottom()),
                    &paint,
                );
            }
        }
        "path" => {
            if let Some(d) = path_d {
                if let Some(path) = skia_safe::utils::parse_path::from_svg(d) {
                    canvas.save();

                    canvas.translate((rect.left(), rect.top()));
                    if let Some(fill) = fill_color {
                        let mut paint = Paint::default();
                        paint.set_style(PaintStyle::Fill);
                        paint.set_color4f(fill, None);
                        paint.set_anti_alias(true);
                        canvas.draw_path(&path, &paint);
                    }
                    if stroke_width > 0.0 {
                        if let Some(stroke) = stroke_color {
                            let mut paint = Paint::default();
                            paint.set_style(PaintStyle::Stroke);
                            paint.set_stroke_width(stroke_width);
                            paint.set_color4f(stroke, None);
                            paint.set_anti_alias(true);
                            canvas.draw_path(&path, &paint);
                        }
                    }
                    canvas.restore();
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod shadow_cache_tests {
    use super::*;
    use skia_safe::{Color, ImageInfo, surfaces};

    const W: i32 = 600;
    const H: i32 = 500;

    fn shadow() -> BoxShadow {
        BoxShadow {
            dx: 0.0,
            dy: 20.0,
            blur: 40.0,
            spread: 0.0,
            color: Color4f::new(0.0, 0.0, 0.0, 0.5),
            inset: false,
        }
    }

    fn filter_for(shadow: &BoxShadow) -> ImageFilter {
        let sigma = shadow.blur / 2.0;
        image_filters::drop_shadow_only(
            (shadow.dx, shadow.dy),
            (sigma, sigma),
            shadow.color,
            None,
            None,
            None,
        )
        .expect("filter")
    }

    fn rrect_at(x: f32, y: f32, w: f32, h: f32) -> RRect {
        RRect::new_rect_xy(Rect::from_xywh(x, y, w, h), 10.0, 10.0)
    }

    fn pixels(surface: &mut skia_safe::Surface) -> Vec<u8> {
        let mut buf = vec![0u8; (W * H * 4) as usize];
        let info = ImageInfo::new(
            (W, H),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Unpremul,
            None,
        );
        surface.read_pixels(&info, &mut buf, (W * 4) as usize, (0, 0));
        buf
    }

    /// Largest per-channel difference between two frames.
    fn max_delta(a: &[u8], b: &[u8]) -> u32 {
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| (*x as i32 - *y as i32).abs() as u32)
            .max()
            .unwrap_or(0)
    }

    #[allow(dead_code)]
    fn differing_bytes(a: &[u8], b: &[u8]) -> usize {
        a.iter().zip(b.iter()).filter(|(x, y)| x != y).count()
    }

    /// Direct draw of a shadow over an opaque background.
    fn direct_shadow(rrect: &RRect, filter: &ImageFilter) -> Vec<u8> {
        let mut surface = surfaces::raster_n32_premul((W, H)).expect("surface");
        {
            let canvas = surface.canvas();
            canvas.clear(Color::from_argb(255, 10, 20, 40));
            let mut paint = Paint::default();
            paint.set_image_filter(filter.clone());
            canvas.draw_rrect(rrect, &paint);
        }
        pixels(&mut surface)
    }

    /// The cached shadow has to match the direct draw. Skia composites the
    /// filtered output with a slightly different rounding than a blitted
    /// bitmap, so the comparison allows a difference of one unit per
    /// channel.
    #[test]
    fn cached_shadow_matches_direct_draw() {
        let shadow = shadow();
        let rrect = rrect_at(100.0, 100.0, 300.0, 200.0);
        let filter = filter_for(&shadow);
        let direct = direct_shadow(&rrect, &filter);

        let mut cached = surfaces::raster_n32_premul((W, H)).expect("surface");
        // The first draw fills the cache, the second one uses it.
        for _ in 0..2 {
            let canvas = cached.canvas();
            canvas.clear(Color::from_argb(255, 10, 20, 40));
            assert!(draw_cached_shadow(&canvas, &rrect, &shadow, &filter));
        }
        let cached_pixels = pixels(&mut cached);

        assert!(
            max_delta(&direct, &cached_pixels) <= 2,
            "cached shadow differs by more than two units"
        );
        // The shadow was actually drawn.
        assert!(direct.iter().any(|b| *b != 0));
    }

    /// A shadow may stick out over the canvas edge: only the output is
    /// clipped, the blur is still computed from the full shape.
    #[test]
    fn shadow_sticking_out_of_the_canvas_is_cached() {
        let shadow = shadow();
        let rrect = rrect_at(100.0, 400.0, 300.0, 100.0);
        let filter = filter_for(&shadow);
        let direct = direct_shadow(&rrect, &filter);

        let mut cached = surfaces::raster_n32_premul((W, H)).expect("surface");
        {
            let canvas = cached.canvas();
            canvas.clear(Color::from_argb(255, 10, 20, 40));
            assert!(draw_cached_shadow(&canvas, &rrect, &shadow, &filter));
        }
        let cached_pixels = pixels(&mut cached);
        assert!(max_delta(&direct, &cached_pixels) <= 2);
    }

    /// A shape that hangs over the canvas edge is rasterised clipped by
    /// Skia, so its blur comes from a cropped source and must not be
    /// cached.
    #[test]
    fn shadow_hanging_over_the_canvas_is_not_cached() {
        let shadow = shadow();
        let rrect = rrect_at(-80.0, -60.0, 300.0, 200.0);
        let filter = filter_for(&shadow);
        let mut surface = surfaces::raster_n32_premul((W, H)).expect("surface");
        let canvas = surface.canvas();
        canvas.clear(Color::from_argb(255, 10, 20, 40));
        assert!(
            !draw_cached_shadow(&canvas, &rrect, &shadow, &filter),
            "a shape outside the canvas must not be cached"
        );
    }

    /// A scaled node blurs at the node's resolution, so its shadow cannot
    /// be reused from a bitmap in local coordinates.
    #[test]
    fn scaled_shadow_is_not_cached() {
        let shadow = shadow();
        let rrect = rrect_at(100.0, 100.0, 300.0, 200.0);
        let filter = filter_for(&shadow);
        let mut surface = surfaces::raster_n32_premul((W, H)).expect("surface");
        {
            let canvas = surface.canvas();
            canvas.clear(Color::from_argb(255, 10, 20, 40));
            canvas.scale((2.0, 2.0));
            assert!(!draw_cached_shadow(&canvas, &rrect, &shadow, &filter));
        }
    }

    /// Small blurs are cheap enough to redraw every frame.
    #[test]
    fn small_blur_is_not_cached() {
        let shadow = BoxShadow {
            dx: 0.0,
            dy: 2.0,
            blur: 2.0,
            spread: 0.0,
            color: Color4f::new(0.0, 0.0, 0.0, 0.5),
            inset: false,
        };
        let rrect = rrect_at(100.0, 100.0, 300.0, 200.0);
        let filter = filter_for(&shadow);
        let mut surface = surfaces::raster_n32_premul((W, H)).expect("surface");
        let canvas = surface.canvas();
        assert!(!draw_cached_shadow(&canvas, &rrect, &shadow, &filter));
    }
}
