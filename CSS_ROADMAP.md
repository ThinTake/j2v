# J2V Native Rust — CSS Styles Support Matrix & Roadmap

> **Status Overview**  
> Total CSS Properties Cataloged: **104**  
> Currently Supported: **69** (Marked `[x]` Done)  
> Upcoming / Planned: **35** (Marked `[ ]` Planned across 5 Phases)  
> Core Engines: **Taffy 0.6** (Flexbox/Grid layout) + **Google Skia (skia-safe)** (2D GPU/CPU rasterization)

---

## 1. Supported CSS Styles (`[x] Done`)

All 69 properties below are fully implemented, parsed, and rendered in the native Rust engine.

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
- [x] **`boxShadow`**: CSS box-shadow with multiple comma-separated halos and `inset` vignette shadows
- [x] **`opacity`**: Layer transparency (`0.0` to `1.0`)
- [x] **`overflow`**: Box clipping (`visible`, `hidden`, `clip`)

### 1.8 Phase 1: Cinematic Visual FX (5 properties — DONE)
- [x] **`backdropFilter`**: Real frosted glassmorphism blurring underlying scene layers (`blur(px)`, `brightness()`, etc.) via Skia `SaveLayerRec::backdrop` with rounded corner clipping
- [x] **`backgroundClip: "text"`**: Iridescent gradient & metallic shaded typography via Skia text foreground shaders
- [x] **`filter`**: Element post-processing filters (`blur`, `brightness`, `contrast`, `grayscale`, `invert`, `saturate`, `sepia`, `hue-rotate`, `drop-shadow`)
- [x] **Multiple `boxShadow` & `inset`**: Layered ambient core + halo glows, and mathematical even-odd `inset` shadows
- [x] **`mixBlendMode`**: Cinematic compositing modes (`screen`, `multiply`, `overlay`, `darken`, `lighten`, `color-dodge`, `color-burn`, `hard-light`, `soft-light`, `difference`, `exclusion`, `hue`, `saturation`, `color`, `luminosity`, `plus-lighter`)

### 1.9 Transforms & Media Fitting (2 properties)
- [x] **`transform`**: CSS transform functions (`translateX()`, `translateY()`, `scale()`, `scaleX()`, `scaleY()`, `rotate()`) parsed into 4x4 Glam matrix
- [x] **`objectFit`**: Image/video scale fitting (`contain`, `cover`, `fill`, `none`)

### 1.10 Inline HTML/CSS Text Spans & Tags
- [x] **`<b>` / `<strong>`**: Inline bold weight override
- [x] **`<i>` / `<em>`**: Inline italic slant override
- [x] **`<u>`**: Inline underline decoration
- [x] **`<s>` / `<del>` / `<strike>`**: Inline strikethrough decoration
- [x] **`<mark>`**: Inline highlight badge with golden background
- [x] **`<span color="...">` / `<span style="color: ...">`**: Inline token color overrides
- [x] **`<br>`**: Explicit line breaks inside text paragraphs

---

## 2. Planned CSS Styles Roadmap (`[ ] TODO`)

### Phase 2: Kinetic Typography & Viral Subtitles (Next)
*Focus: Outlined video captions, ticker numbers without jitter, and balanced lines.*

- [ ] **`textStroke` / `-webkit-text-stroke`**: Black outline on white text for viral video captions.
  - *Syntax:* `textStroke: "3px black"`
  - *Engine:* Skia `TextStyle` stroke paint or dual-pass stroke/fill text rendering.
- [ ] **`fontVariantNumeric: "tabular-nums"`** (`fontFeatureSettings: "'tnum'"`): Jitter-free animated numbers.
  - *Syntax:* `"tabular-nums"`
  - *Engine:* HarfBuzz font feature setting `tnum 1`.
- [ ] **`textShadow`**: Text drop-shadows and neon glows.
  - *Syntax:* `"0 4px 12px rgba(0,0,0,0.9)"`, `"0 0 20px #38bdf8"`
  - *Engine:* Skia `TextStyle::add_shadow(TextShadow)`.
- [ ] **`textTransform`**: Automated character casing.
  - *Syntax:* `uppercase`, `lowercase`, `capitalize`, `none`
  - *Engine:* Pre-shaping string casing transformer in `text.rs`.
- [ ] **`whiteSpace`**: Whitespace collapse and line break control.
  - *Syntax:* `normal`, `nowrap`, `pre`, `pre-wrap`
  - *Engine:* Taffy layout whitespace rules + Skia paragraph break policy.
- [ ] **`textWrap: "balance"`**: Prevents orphan words on headline wraps.
  - *Syntax:* `balance`, `pretty`
  - *Engine:* Skia paragraph balanced line breaker.
- [ ] **`textOverflow` & `lineClamp`**: Ellipsis truncation for dynamic user subtitles.
  - *Syntax:* `"textOverflow": "ellipsis"`, `"lineClamp": 2`
  - *Engine:* Skia `ParagraphStyle::set_max_lines` and `set_ellipsis`.

---

### Phase 3: Transform Pivots & 3D Depth
*Focus: Clocks, pendulums, 3D card flips, and isometric projection.*

- [ ] **`transformOrigin`**: Custom rotation/scale pivot points.
  - *Syntax:* `"top left"`, `"center bottom"`, `"50% 100%"`, `"120px 40px"`
  - *Engine:* Pivot translation offset in Glam transform matrix before scaling/rotating.
- [ ] **`perspective` & `perspectiveOrigin`**: 3D camera distance.
  - *Syntax:* `perspective: 1000px`, `perspectiveOrigin: "50% 50%"`
  - *Engine:* Glam 4x4 perspective projection matrix.
- [ ] **3D Rotations (`rotateX`, `rotateY`)**: True 3D tilts.
  - *Syntax:* `transform: "rotateY(45deg) rotateX(15deg)"`
  - *Engine:* Glam `Mat4::from_rotation_x` and `Mat4::from_rotation_y`.
- [ ] **`backfaceVisibility`**: Hide back face during card flips.
  - *Syntax:* `hidden`, `visible`
  - *Engine:* Matrix normal z-vector culling.

---

### Phase 4: Background Textures & Patterns
*Focus: Grid textures, repeating tiles, and background compositing.*

- [ ] **`backgroundSize`**: `cover`, `contain`, `auto`, `100px 100px`
- [ ] **`backgroundPosition`**: `center`, `top right`, `50% 50%`
- [ ] **`backgroundRepeat`**: `repeat`, `no-repeat`, `repeat-x`
- [ ] **`backgroundBlendMode`**: `overlay`, `multiply`, `screen`

---

### Phase 5: Borders & Blueprint Strokes
*Focus: Technical HUDs, blueprints, and modular card framing.*

- [ ] **`borderStyle`**: `solid`, `dashed`, `dotted`, `none` (Skia `PathEffect::dash`)
- [ ] **Directional Borders**: `borderTopWidth`, `borderRightWidth`, `borderBottomWidth`, `borderLeftWidth`, `borderTopColor`, etc.
- [ ] **`outline` & `outlineOffset`**: Framing lines outside border-box.

---

### Phase 6: Vector Clipping & Advanced Masking
*Focus: Geometric video cutouts, radar sweeps, and feathered edge fades.*

- [ ] **`clipPath`**: `circle(50%)`, `polygon(...)`, `inset(...)` (Skia `canvas.clip_path`)
- [ ] **`conicGradient` / `sweepGradient`**: Angular circular gradients (Skia `Shader::sweep_gradient`)
- [ ] **`maskImage` / `mask`**: Alpha gradient feathering (Skia `save_layer` with `BlendMode::DstIn`)
