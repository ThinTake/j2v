# Skia Rendering Pipeline: GPU Surfaces, Typography, SVG & Skottie

## 1. Overview

**Google Skia** is the industry-standard 2D graphics engine used by Google Chrome, Android, Flutter, and LibreOffice. Through the [`rust-skia`](https://github.com/rust-skia/rust-skia) (`skia-safe`) crate, `j2v-rs` leverages Skia’s hardware-accelerated pipeline directly without a browser.

```
       Computed Layout Boxes + Node Styles
                         │
                         ▼
┌────────────────────────────────────────────────────────┐
│               Skia Canvas Painter Pass                 │
│                                                        │
│  1. canvas.save()                                      │
│  2. Apply world transform matrix (Translate, Scale)    │
│  3. Apply opacity layer (save_layer_alpha)             │
│  4. Draw box shadow (ImageFilter::drop_shadow)         │
│  5. Draw background fill & linear/radial gradients     │
│  6. Draw border with corner radii (RRect)              │
│  7. Apply border-radius clipping (clip_rrect)          │
│  8. Draw content:                                      │
│     - Text: SkParagraph shaped glyphs                  │
│     - Image: Skia Image with object-fit scaling        │
│     - SVG: Skia SVG DOM vector tree                    │
│     - Lottie: Skottie vector frame                     │
│  9. Draw child nodes recursively                       │
│ 10. canvas.restore()                                   │
└────────────────────────┬───────────────────────────────┘
                         │
                         ▼
┌────────────────────────────────────────────────────────┐
│     Hardware Accelerated GPU Surface (Vulkan/Metal)    │
│            or High-Speed CPU Raster Surface            │
│                 (RGBA8888 Pixels)                      │
└────────────────────────┬───────────────────────────────┘
                         │
                         ▼
             FFmpeg In-Memory Video Frame
```

---

## 2. GPU Context & Surface Management

`j2v-rs` supports both hardware-accelerated GPU rendering and CPU rasterization:

### 2.1 Backend Initialization Strategy
1. **macOS:** Metal backend (`skia-safe::gpu::mtl`) via Apple Metal framework.
2. **Linux & Windows:** Vulkan backend (`skia-safe::gpu::vk`).
3. **Headless Fallback:** High-performance multi-threaded CPU raster surface (`skia-safe::surfaces::raster_n32_premul`).

```rust
// crates/j2v-render/src/context.rs

use skia_safe::{gpu, surfaces, ColorType, Surface};
use std::sync::Arc;

pub enum RenderSurfaceMode {
    Vulkan,
    Metal,
    CpuRaster,
}

pub struct RenderContext {
    pub surface: Surface,
    pub mode: RenderSurfaceMode,
    pub width: i32,
    pub height: i32,
}

impl RenderContext {
    pub fn new(width: i32, height: i32, prefer_gpu: bool) -> Result<Self, String> {
        if prefer_gpu {
            #[cfg(target_os = "macos")]
            if let Ok(ctx) = Self::init_metal_surface(width, height) {
                return Ok(ctx);
            }

            #[cfg(any(target_os = "linux", target_os = "windows"))]
            if let Ok(ctx) = Self::init_vulkan_surface(width, height) {
                return Ok(ctx);
            }
        }

        // Fallback to CPU raster
        Self::init_cpu_surface(width, height)
    }

    fn init_cpu_surface(width: i32, height: i32) -> Result<Self, String> {
        let surface = surfaces::raster_n32_premul((width, height))
            .ok_or_else(|| "Failed to allocate Skia CPU raster surface".to_string())?;

        Ok(Self {
            surface,
            mode: RenderSurfaceMode::CpuRaster,
            width,
            height,
        })
    }
}
```

---

## 3. Advanced Typography: `SkParagraph` & HarfBuzz

Text in `j2v-rs` is shaped, wrapped, and rasterized using Skia’s `textlayout` module, which bundles **HarfBuzz** and **ICU**:

### 3.1 Features Supported:
- Full Unicode BiDi (Left-to-Right and Right-to-Left Arabic/Hebrew).
- Automatic hyphenation and line breaking at word boundaries.
- OpenType font features (kerning, ligatures).
- Dynamic custom font registration from local files or Google Fonts URLs.

### 3.2 Font Collection Management
```rust
// crates/j2v-render/src/fonts.rs

use skia_safe::textlayout::{FontCollection, TypefaceFontProvider};
use skia_safe::{Data, FontMgr, Typeface};
use std::sync::Arc;

pub struct FontRegistry {
    pub collection: Arc<FontCollection>,
    font_provider: TypefaceFontProvider,
}

impl FontRegistry {
    pub fn new() -> Self {
        let mut font_provider = TypefaceFontProvider::new();
        
        // Register embedded default font (Inter Regular & Bold)
        const INTER_REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
        const INTER_BOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-Bold.ttf");
        
        if let Some(tf) = Typeface::from_data(Data::new_copy(INTER_REGULAR), None) {
            font_provider.register_typeface(tf, Some("Inter"));
        }
        if let Some(tf) = Typeface::from_data(Data::new_copy(INTER_BOLD), None) {
            font_provider.register_typeface(tf, Some("Inter"));
        }

        let mut collection = FontCollection::new();
        collection.set_asset_font_manager(Some(font_provider.clone().into()));
        collection.set_default_font_manager(FontMgr::default());

        Self {
            collection: Arc::new(collection),
            font_provider,
        }
    }

    pub fn load_font(&mut self, family: &str, data: &[u8]) -> Result<(), String> {
        let typeface = Typeface::from_data(Data::new_copy(data), None)
            .ok_or_else(|| "Failed to parse typeface data".to_string())?;
        self.font_provider.register_typeface(typeface, Some(family));
        Ok(())
    }
}
```

### 3.3 Text Painting
```rust
// crates/j2v-render/src/nodes/text.rs

use skia_safe::textlayout::{Paragraph, ParagraphBuilder, ParagraphStyle, TextStyle};
use skia_safe::{Canvas, Color4f, Point};
use crate::fonts::FontRegistry;

pub fn render_text_paragraph(
    canvas: &Canvas,
    text: &str,
    font_registry: &FontRegistry,
    origin: Point,
    width: f32,
    font_size: f32,
    color: Color4f,
    font_family: &str,
    font_weight: u16,
    text_align: skia_safe::textlayout::TextAlign,
) {
    let mut para_style = ParagraphStyle::new();
    para_style.set_text_align(text_align);

    let mut text_style = TextStyle::new();
    text_style.set_font_size(font_size);
    text_style.set_color(color.to_color());
    text_style.set_font_families(&[font_family]);
    text_style.set_font_style(skia_safe::FontStyle::new(
        skia_safe::font_style::Weight::from(font_weight as i32),
        skia_safe::font_style::Width::NORMAL,
        skia_safe::font_style::Slant::Upright,
    ));

    para_style.set_text_style(&text_style);

    let mut builder = ParagraphBuilder::new(&para_style, font_registry.collection.clone());
    builder.add_text(text);
    let mut paragraph = builder.build();

    paragraph.layout(width);
    paragraph.paint(canvas, origin);
}
```

---

## 4. Vector Graphics & SVG Rendering

`j2v-rs` supports inline SVG markup and standalone SVG icons natively:

```rust
// crates/j2v-render/src/nodes/svg.rs

use skia_safe::svg::Dom;
use skia_safe::{Canvas, Rect, Size};
use std::io::Cursor;

pub struct SvgRenderer;

impl SvgRenderer {
    pub fn render_svg_markup(
        canvas: &Canvas,
        markup: &str,
        dest_rect: Rect,
    ) -> Result<(), String> {
        let mut cursor = Cursor::new(markup.as_bytes());
        let mut dom = Dom::read(&mut cursor)
            .map_err(|e| format!("Failed to parse SVG: {:?}", e))?;

        dom.set_container_size(Size::new(dest_rect.width(), dest_rect.height()));

        canvas.save();
        canvas.translate((dest_rect.left(), dest_rect.top()));
        dom.render(canvas);
        canvas.restore();

        Ok(())
    }
}
```

---

## 5. Vector Motion with Skottie (Lottie Support)

`rust-skia` includes the **Skottie** animation module, providing native, hardware-accelerated playback of Adobe After Effects Lottie JSON files:

```rust
// crates/j2v-render/src/nodes/lottie.rs

use skia_safe::modules::skottie::Animation;
use skia_safe::{Canvas, Rect};

pub struct LottieNode {
    pub animation: Animation,
}

impl LottieNode {
    pub fn from_json_str(json: &str) -> Result<Self, String> {
        let animation = Animation::from_str(json)
            .ok_or_else(|| "Failed to parse Lottie JSON".to_string())?;
        Ok(Self { animation })
    }

    pub fn render_frame(&self, canvas: &Canvas, dest_rect: Rect, normalized_progress: f32) {
        // progress is 0.0 to 1.0
        self.animation.seek(normalized_progress);
        self.animation.render(canvas, Some(dest_rect));
    }
}
```

---

## 6. Container Painting: Shapes, Gradients, Shadows & Borders

```rust
// crates/j2v-render/src/nodes/container.rs

use skia_safe::{
    image_filters, Canvas, Color4f, Paint, PaintStyle, Path, Point, RRect, Rect,
};

pub fn paint_container_box(
    canvas: &Canvas,
    rect: Rect,
    bg_color: Option<Color4f>,
    border_radius: f32,
    border_width: f32,
    border_color: Option<Color4f>,
    shadow: Option<(f32, f32, f32, Color4f)>, // (dx, dy, blur, color)
) {
    let rrect = RRect::new_rect_xy(rect, border_radius, border_radius);

    // 1. Draw Drop Shadow
    if let Some((dx, dy, blur, shadow_color)) = shadow {
        let mut shadow_paint = Paint::default();
        shadow_paint.set_image_filter(image_filters::drop_shadow_only(
            (dx, dy),
            (blur, blur),
            shadow_color.to_color(),
            None,
            None,
        ));
        canvas.draw_rrect(rrect, &shadow_paint);
    }

    // 2. Draw Background Fill
    if let Some(color) = bg_color {
        let mut fill_paint = Paint::default();
        fill_paint.set_style(PaintStyle::Fill);
        fill_paint.set_color4f(color, None);
        canvas.draw_rrect(rrect, &fill_paint);
    }

    // 3. Draw Border
    if border_width > 0.0 {
        if let Some(b_color) = border_color {
            let mut border_paint = Paint::default();
            border_paint.set_style(PaintStyle::Stroke);
            border_paint.set_stroke_width(border_width);
            border_paint.set_color4f(b_color, None);
            canvas.draw_rrect(rrect, &border_paint);
        }
    }
}
```

---

## 7. Scene-Cut Compositing (`transition_blend.rs`)

During a transition overlap both scenes render to reused scratch surfaces (`RenderContext::scratch_pair`, allocated once at context size), then composite once onto the main canvas. Steady-state frames skip this and draw directly.

```rust
// crates/j2v-render/src/renderer.rs (overlap branch)

let (surf_a, surf_b) = ctx.scratch_pair()?;
render_scene_into(surf_a.canvas(), project, out_scene, out_local, &caches);
render_scene_into(surf_b.canvas(), project, in_scene, in_local, &caches);
let (img_a, img_b) = (surf_a.image_snapshot(), surf_b.image_snapshot());
ctx.surface.canvas().clear(Color::TRANSPARENT);
blend_transition(ctx.surface.canvas(), &img_a, &img_b, ov.spec, ov.progress, frame_index, w, h);
```

Blending vocabulary (all CPU-raster safe, 1080p measured 5–90ms per cut frame):
- **Transform/clip cuts** (slides, hard wipes, zooms): offset draws, clip rects, centered scales — no offscreen layers.
- **Soft reveals** (diagonalWipe): `save_layer` + `DstIn` axial gradient mask. The layer paint stays normal; only the mask draw uses `DstIn` (a `DstIn` layer paint would re-apply on restore and erase the base).
- **Multi-region reveals** (blinds, paintBrush, liquidDrops): union of open regions as one multi-contour `PathBuilder` clip — partial `DstIn` shapes cannot erase, so masks must be complete (full-rect gradient) or clips.
- **Pixel effects** (pixelate, glitch, liquidStreaks): coarse downscale/upscale (`FilterMode::Nearest` image shader), per-slice `draw_image_rect` displacement, RGB channel-split via matrix color filters.
- **Page curl** (pageTurn): half-plane clip of $A$, viewport-clipped blurred fold shadow on $B$ (blur sigma capped — large radii are brutally expensive on CPU), gradient backface flap.

Every blend arm overdraws opaquely so no previous-frame pixel can leak through a translucent first draw (regression-tested via byte-identical repeat renders).

---

## 8. Frame Buffer Extraction

After all active nodes in a frame are painted to the surface, the pixel data is read as RGBA8888 and delivered directly to the video encoder without copying through intermediate files:

```rust
// crates/j2v-render/src/surface.rs

use skia_safe::{ImageInfo, Surface};

pub fn extract_surface_pixels(surface: &mut Surface, buffer: &mut [u8]) -> Result<(), String> {
    let info = ImageInfo::new_n32_premul(
        (surface.width(), surface.height()),
        None,
    );
    let row_bytes = (surface.width() * 4) as usize;

    let success = surface.read_pixels(&info, buffer, row_bytes, (0, 0));
    if !success {
        return Err("Failed to read pixels from Skia surface".to_string());
    }
    Ok(())
}
```
This zero-copy surface extraction provides the foundation for 150+ fps video encoding.
