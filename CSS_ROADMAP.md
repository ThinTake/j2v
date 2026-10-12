# J2V Native Rust — CSS Styles Support Matrix & Roadmap

> **Status Overview**  
> Total CSS Properties Cataloged: **92**  
> Currently Supported: **64** (Marked `[x]` Done)  
> Upcoming / Planned: **28** (Marked `[ ]` Planned across 5 Phases)  
> Core Engines: **Taffy 0.6** (Flexbox/Grid layout) + **Google Skia (skia-safe)** (2D GPU/CPU rasterization)

---

## 1. Supported CSS Styles (`[x] Done`)

All 64 properties below are fully implemented, parsed, and rendered in the native Rust engine.

### 1.1 Flexbox & Flow Layout (10 properties)
- [x] **`display`**: `flex`, `grid`, `none`
- [x] **`flexDirection`**: `row`, `column`, `row-reverse` (`rowReverse`), `column-reverse` (`columnReverse`)
- [x] **`flexWrap`**: `nowrap`, `wrap`, `wrap-reverse` (`wrapReverse`)
- [x] **`justifyContent`**: `flex-start` (`start`), `center`, `flex-end` (`end`), `space-between`, `space-around`, `space-evenly`
- [x] **`alignItems`**: `flex-start` (`start`), `center`, `flex-end` (`end`), `baseline`, `stretch`
- [x] **`alignSelf`**: `auto`, `flex-start` (`start`), `center`, `flex-end` (`end`), `baseline`, `stretch`
- [x] **`alignContent`**: `flex-start` (`start`), `center`, `flex-end` (`end`), `space-between`, `space-around`, `stretch`
- [x] **`flexGrow`**: Floating point weight (`f32`, e.g. `1.0`, `2.0`)
- [x] **`flexShrink`**: Floating point shrinkage factor (`f32`, e.g. `0.0`, `1.0`)
- [x] **`flexBasis`**: Length or percentage (`px`, `%`, `auto`)

### 1.2 CSS Grid Engine (4 properties)
- [x] **`gridTemplateColumns`**: Track templates with `fr`, `px`, `%`, `repeat()` (e.g. `"1fr 1fr 1fr"`, `"250px 1fr"`)
- [x] **`gridTemplateRows`**: Track templates with `fr`, `px`, `%` (e.g. `"repeat(2, 1fr)"`)
- [x] **`gridColumn`**: Item placement and span syntax (e.g. `"span 2"`, `"1 / 3"`)
- [x] **`gridRow`**: Item placement and span syntax (e.g. `"span 2"`)

### 1.3 Box Dimensions & Aspect Ratio (7 properties)
- [x] **`width`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`height`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`minWidth`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`minHeight`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`maxWidth`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`maxHeight`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`aspectRatio`**: Float ratio multiplier (e.g. `1.777` for 16:9, `1.0` for square)

### 1.4 Spacing: Padding, Margin & Gap (13 properties)
- [x] **`padding`**: Shorthand uniform length (`px`, `%`)
- [x] **`paddingTop`**: Directional padding (`px`, `%`)
- [x] **`paddingRight`**: Directional padding (`px`, `%`)
- [x] **`paddingBottom`**: Directional padding (`px`, `%`)
- [x] **`paddingLeft`**: Directional padding (`px`, `%`)
- [x] **`margin`**: Shorthand uniform margin (`px`, `%`, `auto`)
- [x] **`marginTop`**: Directional margin (`px`, `%`, `auto`)
- [x] **`marginRight`**: Directional margin (`px`, `%`, `auto`)
- [x] **`marginBottom`**: Directional margin (`px`, `%`, `auto`)
- [x] **`marginLeft`**: Directional margin (`px`, `%`, `auto`)
- [x] **`gap`**: Shorthand flex/grid gap (`px`, `%`)
- [x] **`rowGap`**: Row gap spacing (`px`, `%`)
- [x] **`columnGap`**: Column gap spacing (`px`, `%`)

### 1.5 Positioning & Stacking (6 properties)
- [x] **`position`**: `relative`, `absolute`
- [x] **`top`**: Length or percentage offset (`px`, `%`, `auto`)
- [x] **`right`**: Length or percentage offset (`px`, `%`, `auto`)
- [x] **`bottom`**: Length or percentage offset (`px`, `%`, `auto`)
- [x] **`left`**: Length or percentage offset (`px`, `%`, `auto`)
- [x] **`zIndex`**: Integer stacking order (`i32`)

### 1.6 Typography & Text Formatting (10 properties)
- [x] **`color`**: Text color via Hex (`#fff`, `#6366f1`), `rgb(...)`, `rgba(...)`
- [x] **`fontSize`**: Type size in points or pixels (`px`, `pt`)
- [x] **`fontFamily`**: Font family name (e.g. `"Inter"`, `"Fira Code"`, `"sans-serif"`)
- [x] **`fontWeight`**: Numeric weights (`100` to `900`) or named (`normal`, `bold`, `bolder`, `lighter`)
- [x] **`fontStyle`**: Slant angle (`normal`, `italic`, `oblique`)
- [x] **`lineHeight`**: Unitless leading multiplier (e.g. `1.5`, `1.8`)
- [x] **`letterSpacing`**: Kerning / tracking in pixels (e.g. `2.0`, `4.0`)
- [x] **`textAlign`**: Text alignment (`left`, `center`, `right`, `justify`)
- [x] **`direction`**: Writing direction (`ltr`, `rtl`) with full HarfBuzz BiDi shaping (Arabic & Hebrew)
- [x] **`textDecoration`**: Line decorations (`none`, `underline`, `line-through`, `overline`)

### 1.7 Visual Decoration, Borders & Backgrounds (12 properties)
- [x] **`backgroundColor`**: Solid fill color (Hex, `rgb(...)`, `rgba(...)`)
- [x] **`background`**: Complex fills including `linear-gradient(...)` and `radial-gradient(...)`
- [x] **`borderRadius`**: Uniform rounded corner radius (`px`, `%`)
- [x] **`borderTopLeftRadius`**: Specific top-left corner radius
- [x] **`borderTopRightRadius`**: Specific top-right corner radius
- [x] **`borderBottomLeftRadius`**: Specific bottom-left corner radius
- [x] **`borderBottomRightRadius`**: Specific bottom-right corner radius
- [x] **`borderWidth`**: Stroke border thickness in pixels (`f32`)
- [x] **`borderColor`**: Stroke border color (Hex, `rgb(...)`, `rgba(...)`)
- [x] **`boxShadow`**: CSS box-shadow string (`offsetX offsetY blurRadius color`)
- [x] **`opacity`**: Layer transparency (`0.0` to `1.0`)
- [x] **`overflow`**: Box clipping (`visible`, `hidden`, `clip`)

### 1.8 Transforms & Media Fitting (2 properties)
- [x] **`transform`**: CSS transform functions (`translateX()`, `translateY()`, `scale()`, `scaleX()`, `scaleY()`, `rotate()`) parsed into 4x4 Glam matrix
- [x] **`objectFit`**: Image/video scale fitting (`contain`, `cover`, `fill`, `none`)

### 1.9 Inline HTML/CSS Text Spans & Tags
- [x] **`<b>` / `<strong>`**: Inline bold weight override
- [x] **`<i>` / `<em>`**: Inline italic slant override
- [x] **`<u>`**: Inline underline decoration
- [x] **`<s>` / `<del>` / `<strike>`**: Inline strikethrough decoration
- [x] **`<mark>`**: Inline highlight badge with golden background
- [x] **`<span color="...">` / `<span style="color: ...">`**: Inline token color overrides
- [x] **`<br>`**: Explicit line breaks inside text paragraphs

---

## 2. Planned CSS Styles Roadmap (`[ ] TODO`)

### Phase 1: High-Impact Visual FX & Cinematic Styling (Upcoming)
*Focus: Modern glassmorphism, gradient typography, and post-processing filters.*

- [ ] **`backdropFilter`**: Frosted glassmorphism over underlying video and scene layers.
  - *Syntax:* `"blur(20px)"`, `"blur(12px) brightness(0.85)"`
  - *Engine:* Skia `save_layer` with backdrop `skia::image_filters::blur`.
- [ ] **`backgroundClip: "text"`** (`-webkit-background-clip`): Gradient and metallic text headlines.
  - *Syntax:* `"backgroundClip": "text"`, `"background": "linear-gradient(90deg, #6366f1, #ec4899)"`
  - *Engine:* Skia `Shader` applied to `TextStyle::set_foreground_paint`.
- [ ] **`filter`**: Element post-processing filters.
  - *Syntax:* `"blur(10px)"`, `"brightness(1.2)"`, `"contrast(1.1)"`, `"grayscale(1)"`, `"drop-shadow(0 10px 20px rgba(0,0,0,0.5))"`
  - *Engine:* Skia `image_filters` (Blur, DropShadow) and `color_filters` (Grayscale, Brightness/Contrast matrix).
- [ ] **Multiple `boxShadow` (Comma-separated)**: Layered ambient depth and neon glows.
  - *Syntax:* `"0 0 20px #6366f1, 0 0 60px #a855f7, 0 20px 40px rgba(0,0,0,0.6)"`
  - *Engine:* Split by comma and iterate Skia blur paint passes.
- [ ] **`mixBlendMode`**: Cinematic compositing blend modes.
  - *Syntax:* `screen`, `multiply`, `overlay`, `lighten`, `color-dodge`, `soft-light`
  - *Engine:* `Paint::set_blend_mode(SkBlendMode::*)`.

---

### Phase 2: Typography & Editorial Polish
*Focus: Subtitle readability, dynamic text truncation, and casing control.*

- [ ] **`textShadow`**: Text drop-shadows and neon glows.
  - *Syntax:* `"0 4px 12px rgba(0,0,0,0.9)"`, `"0 0 20px #38bdf8"`
  - *Engine:* Skia `TextStyle::add_shadow(TextShadow)`.
- [ ] **`textTransform`**: Automated character casing.
  - *Syntax:* `uppercase`, `lowercase`, `capitalize`, `none`
  - *Engine:* Pre-shaping string casing transformer in `text.rs`.
- [ ] **`whiteSpace`**: Whitespace collapse and line break control.
  - *Syntax:* `normal`, `nowrap`, `pre`, `pre-wrap`
  - *Engine:* Taffy layout whitespace rules + Skia paragraph break policy.
- [ ] **`textOverflow` & `lineClamp`**: Ellipsis truncation for dynamic user subtitles.
  - *Syntax:* `"textOverflow": "ellipsis"`, `"lineClamp": 2`
  - *Engine:* Skia `ParagraphStyle::set_max_lines` and `set_ellipsis`.
- [ ] **`wordBreak` / `overflowWrap`**: Word break rules.
  - *Syntax:* `normal`, `break-word`, `break-all`
  - *Engine:* Skia paragraph word break policy.

---

### Phase 3: Borders, Outlines & Stroke Styles
*Focus: Technical HUDs, blueprints, and modular card framing.*

- [ ] **`borderStyle`**: Border stroke patterns.
  - *Syntax:* `solid`, `dashed`, `dotted`, `none`
  - *Engine:* Skia `PathEffect::dash(&[dash, gap], 0.0)`.
- [ ] **Directional Borders**: Individual side border control.
  - *Syntax:* `borderTopWidth`, `borderRightWidth`, `borderBottomWidth`, `borderLeftWidth`, `borderTopColor`, etc.
  - *Engine:* Per-edge Skia stroke line segment rasterization.
- [ ] **`outline` & `outlineOffset`**: Framing lines outside border-box.
  - *Syntax:* `"outline": "2px solid #38bdf8"`, `"outlineOffset": "4px"`
  - *Engine:* Expanded `RRect` stroke without altering Taffy layout measurements.

---

### Phase 4: Vector Clipping & Advanced Masking
*Focus: Geometric video cutouts, radar sweeps, and feathered edge fades.*

- [ ] **`clipPath`**: Arbitrary geometric clipping.
  - *Syntax:* `"circle(50%)"`, `"polygon(0 0, 100% 0, 85% 100%, 0 100%)"`, `"inset(10% round 20px)"`
  - *Engine:* Skia `canvas.clip_path(&path, ClipOp::Intersect, true)`.
- [ ] **`conicGradient` / `sweepGradient`**: Angular circular gradients.
  - *Syntax:* `"conic-gradient(from 0deg, #6366f1, #ec4899, #6366f1)"`
  - *Engine:* Skia `Shader::sweep_gradient`.
- [ ] **`maskImage` / `mask`**: Alpha gradient feathering.
  - *Syntax:* `"linear-gradient(to bottom, black 80%, transparent 100%)"`
  - *Engine:* Skia `save_layer` with `BlendMode::DstIn` alpha mask pass.

---

### Phase 5: Modern Color Models & Writing Modes
*Focus: Color science and international layouts.*

- [ ] **Modern Color Functions**: Extended color spaces.
  - *Syntax:* `hsl(...)`, `hsla(...)`, `oklch(...)`, `color-mix(...)`
  - *Engine:* Extended color parser in `j2v-types::values::Color`.
- [ ] **`writingMode`**: Vertical typography.
  - *Syntax:* `horizontal-tb`, `vertical-rl`, `vertical-lr` (East Asian vertical text)
  - *Engine:* Skia paragraph coordinate orientation.
