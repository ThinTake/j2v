# Core Visual Nodes Specification & Implementation

## 1. Overview

Per project requirements, `j2v-rs` focuses strictly on **core visual nodes**, excluding audio playback and extended web widgets (Three.js 3D, Mermaid, etc.).

This document details the node data model, attribute schemas, layout contracts, and Skia rendering logic for the 7 core nodes:

| Tag | Category | Key Responsibilities |
| :--- | :--- | :--- |
| **`div` / `container`** | Layout Box | Flexbox/Grid parent, background, gradients, borders, shadows, clipping |
| **`text` / `h1`–`h6` / `p` / `span`** | Typography | Multiline text, inline `<i>`/`<b>` formatting, typing effects, HarfBuzz shaping |
| **`img`** | Raster Asset | Local/remote image decoding, caching, `object-fit` scaling |
| **`svg`** | Vector Asset | Inline SVG markup & external `.svg` rendering via Skia SVG DOM |
| **`shape`** | Geometric Primitive | Rectangles, circles, lines, polylines via direct Skia paths |
| **`lottie`** | Vector Motion | After Effects JSON animations rendered via `Skottie` |
| **`narrator` / `cue`** | Timing Anchor | Establishes speech cues & timing anchors without rendering pixels |

---

## 2. Container Node (`div` / `container`)

Containers form the structural backbone of J2V scenes.

### 2.1 Schema & Defaults
- **Tag:** `"div"` or `"container"`
- **Default Display:** `Display::Flex`
- **Default Flex Direction:** `FlexDirection::Row`
- **Default Position:** `Position::Relative`

### 2.2 Rendering Implementation
```rust
// crates/j2v-render/src/nodes/container.rs

use skia_safe::{Canvas, ClipOp, Color4f, Paint, PaintStyle, RRect, Rect};
use crate::context::RenderContext;
use crate::layout::ComputedLayoutNode;

pub fn render_container(
    canvas: &Canvas,
    node: &ComputedLayoutNode,
    style: &j2v_types::style::Style,
    opacity: f32,
) {
    let rect = Rect::from_xywh(
        node.bounds.x0 as f32,
        node.bounds.y0 as f32,
        node.bounds.width() as f32,
        node.bounds.height() as f32,
    );

    let border_radius = style.border_radius
        .and_then(|r| match r {
            j2v_types::values::LengthPercentage::Points(p) => Some(p),
            _ => None,
        })
        .unwrap_or(0.0);

    let rrect = RRect::new_rect_xy(rect, border_radius, border_radius);

    canvas.save();

    // 1. Apply Opacity
    if opacity < 1.0 {
        canvas.save_layer_alpha(rect, (opacity * 255.0) as u8);
    }

    // 2. Draw Box Shadow
    if let Some(shadow_str) = &style.box_shadow {
        if let Ok(shadow) = parse_box_shadow(shadow_str) {
            let mut shadow_paint = Paint::default();
            shadow_paint.set_image_filter(skia_safe::image_filters::drop_shadow_only(
                (shadow.dx, shadow.dy),
                (shadow.blur, shadow.blur),
                shadow.color.to_color(),
                None,
                None,
            ));
            canvas.draw_rrect(rrect, &shadow_paint);
        }
    }

    // 3. Draw Background Fill
    if let Some(color) = &style.background_color {
        let mut fill_paint = Paint::default();
        fill_paint.set_style(PaintStyle::Fill);
        fill_paint.set_color4f(color.to_skia(), None);
        canvas.draw_rrect(rrect, &fill_paint);
    }

    // 4. Clip Children if overflow: hidden
    if matches!(style.overflow, Some(j2v_types::style::Overflow::Hidden)) {
        canvas.clip_rrect(rrect, ClipOp::Intersect, true);
    }

    // 5. Draw Borders
    if let Some(width) = style.border_width {
        if width > 0.0 {
            let mut border_paint = Paint::default();
            border_paint.set_style(PaintStyle::Stroke);
            border_paint.set_stroke_width(width);
            let b_color = style.border_color.as_ref()
                .map(|c| c.to_skia())
                .unwrap_or(Color4f::new(1.0, 1.0, 1.0, 1.0));
            border_paint.set_color4f(b_color, None);
            canvas.draw_rrect(rrect, &border_paint);
        }
    }

    canvas.restore();
}
```

---

## 3. Typography Nodes (`text`, `h1`–`h6`, `p`, `span`)

### 3.1 Tag Hierarchy & Inherited Font Sizes
If `fontSize` is not explicitly declared, semantic HTML tags inherit default scales:
- `h1`: 64px, font-weight: 800
- `h2`: 48px, font-weight: 700
- `h3`: 36px, font-weight: 600
- `h4`: 28px, font-weight: 600
- `p`: 24px, font-weight: 400
- `span`: Inherited from parent

### 3.2 Inline Formatting (`<i>`, `<b>`, `<em>`, `<br>`)
Instead of launching a browser DOM parser, `j2v-rs` runs a fast streaming markup tokenizer that pushes styled spans to `ParagraphBuilder`:

```rust
// crates/j2v-render/src/nodes/text_spans.rs

use skia_safe::textlayout::{ParagraphBuilder, TextStyle};
use skia_safe::font_style::{Weight, Slant};

pub fn build_styled_text_spans(
    builder: &mut ParagraphBuilder,
    raw_content: &str,
    base_style: &TextStyle,
) {
    let mut bold = false;
    let mut italic = false;
    let mut current_slice = String::new();

    let mut chars = raw_content.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '<' {
            // Push accumulated text with current active style
            if !current_slice.is_empty() {
                builder.add_text(&current_slice);
                current_slice.clear();
            }

            let mut tag_name = String::new();
            let mut is_closing = false;
            if chars.peek() == Some(&'/') {
                is_closing = true;
                chars.next();
            }
            while let Some(&tc) = chars.peek() {
                if tc == '>' {
                    chars.next();
                    break;
                }
                tag_name.push(tc);
                chars.next();
            }

            match tag_name.to_lowercase().as_str() {
                "b" | "strong" => {
                    bold = !is_closing;
                    apply_span_style(builder, base_style, bold, italic);
                }
                "i" | "em" => {
                    italic = !is_closing;
                    apply_span_style(builder, base_style, bold, italic);
                }
                "br" => {
                    builder.add_text("\n");
                }
                _ => {}
            }
        } else {
            current_slice.push(c);
        }
    }

    if !current_slice.is_empty() {
        builder.add_text(&current_slice);
    }
}

fn apply_span_style(
    builder: &mut ParagraphBuilder,
    base: &TextStyle,
    bold: bool,
    italic: bool,
) {
    let mut span_style = base.clone();
    let weight = if bold { Weight::BOLD } else { Weight::NORMAL };
    let slant = if italic { Slant::Italic } else { Slant::Upright };
    span_style.set_font_style(skia_safe::FontStyle::new(weight, skia_safe::font_style::Width::NORMAL, slant));
    builder.push_style(&span_style);
}
```

### 3.3 Typewriter / Typing Animation Effect
If a text node has `attrs: { "typing": true }` or uses a typing animation preset:
- Let $L = \text{total characters}$.
- Given local animation progress $\tau \in [0.0, 1.0]$, visible character count is $N = \lfloor L \cdot \tau \rfloor$.
- Render substring $S[0..N]$.
- If `attrs: { "caret": true }` and $\tau < 1.0$, append cursor bar `|` with 500ms blink frequency.

---

## 4. Image Node (`img`)

### 4.1 Asset Loading & Caching
Images are loaded from disk or remote HTTPS URLs, decoded once, and cached in memory:

```rust
// crates/j2v-render/src/assets.rs

use skia_safe::{Data, Image};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

pub struct ImageCache {
    cache: Arc<Mutex<HashMap<String, Image>>>,
}

impl ImageCache {
    pub fn get_or_load(&self, src: &str) -> Result<Image, String> {
        let mut map = self.cache.lock().unwrap();
        if let Some(img) = map.get(src) {
            return Ok(img.clone());
        }

        let bytes = if src.starts_with("http://") || src.starts_with("https://") {
            reqwest::blocking::get(src)
                .map_err(|e| e.to_string())?
                .bytes()
                .map_err(|e| e.to_string())?
                .to_vec()
        } else {
            std::fs::read(src).map_err(|e| e.to_string())?
        };

        let data = Data::new_copy(&bytes);
        let image = Image::from_encoded(data)
            .ok_or_else(|| format!("Failed to decode image from '{}'", src))?;

        map.insert(src.to_string(), image.clone());
        Ok(image)
    }
}
```

### 4.2 `object-fit` Calculation (`cover`, `contain`, `fill`)
```rust
// crates/j2v-render/src/nodes/image.rs

use skia_safe::{Canvas, Image, Paint, Rect, SamplingOptions};
use j2v_types::style::ObjectFit;

pub fn render_image(
    canvas: &Canvas,
    image: &Image,
    dest_rect: Rect,
    object_fit: ObjectFit,
) {
    let img_w = image.width() as f32;
    let img_h = image.height() as f32;
    let box_w = dest_rect.width();
    let box_h = dest_rect.height();

    let (src_rect, target_rect) = match object_fit {
        ObjectFit::Fill => (
            Rect::from_xywh(0.0, 0.0, img_w, img_h),
            dest_rect,
        ),
        ObjectFit::Contain => {
            let scale = (box_w / img_w).min(box_h / img_h);
            let w = img_w * scale;
            let h = img_h * scale;
            let x = dest_rect.left() + (box_w - w) / 2.0;
            let y = dest_rect.top() + (box_h - h) / 2.0;
            (
                Rect::from_xywh(0.0, 0.0, img_w, img_h),
                Rect::from_xywh(x, y, w, h),
            )
        }
        ObjectFit::Cover => {
            let scale = (box_w / img_w).max(box_h / img_h);
            let visible_src_w = box_w / scale;
            let visible_src_h = box_h / scale;
            let sx = (img_w - visible_src_w) / 2.0;
            let sy = (img_h - visible_src_h) / 2.0;
            (
                Rect::from_xywh(sx, sy, visible_src_w, visible_src_h),
                dest_rect,
            )
        }
        ObjectFit::None => (
            Rect::from_xywh(0.0, 0.0, img_w.min(box_w), img_h.min(box_h)),
            Rect::from_xywh(dest_rect.left(), dest_rect.top(), img_w.min(box_w), img_h.min(box_h)),
        ),
    };

    let paint = Paint::default();
    canvas.draw_image_rect(
        image,
        Some((&src_rect, skia_safe::canvas::SrcRectConstraint::Strict)),
        target_rect,
        &paint,
    );
}
```

---

## 5. Shape Node (`shape`)

For declarative graphics, icons, badges, and geometric backgrounds:

```json
{
  "tag": "shape",
  "attrs": {
    "kind": "circle",
    "fill": "#38bdf8",
    "stroke": "#ffffff",
    "strokeWidth": 4
  },
  "style": { "width": "120px", "height": "120px" }
}
```

### Supported Primitives:
- **`circle` / `ellipse`:** Draws oval fitting bounds.
- **`rect`:** Draws rectangle with optional corner radii.
- **`line`:** Draws line from $(x_1, y_1)$ to $(x_2, y_2)$.
- **`path`:** Parses standard SVG path data string (`attrs.d`) via `skia_safe::Path::from_svg_path_data`.

---

## 6. Lottie Node (`lottie`)

Driven by Skia’s native `Skottie` module:
- Given local node time $t$, normalized progress is:
  $$\tau = \left(\frac{t}{\text{duration}}\right) \pmod{1.0}$$
- `skottie_animation.seek(tau)` updates internal vector transforms.
- `skottie_animation.render(canvas, dest_rect)` renders paths, fills, and strokes at full GPU resolution.
- Scalable to 4K resolution with zero pixelation.

---

## 7. Narrator / Cue Node (`narrator`)

- **Rendering Behavior:** `render()` is a complete no-op (paints zero pixels).
- **Timeline Behavior:** Supplies duration and timing anchors (`narrator@start`, `narrator@end`, `narrator@50%`) to all synchronized visual nodes via the topological DAG solver.
