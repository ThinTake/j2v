# J2V Native Rust — CSS Styles Support Matrix & Roadmap

> **Status Overview**
> Total CSS Properties Cataloged: **156**
> Currently Supported: **156** (All Marked `[x]` Done)
> Core Engines: **Taffy 0.7** (Flexbox/Grid layout) + **Google Skia (skia-safe 0.153.3)** (2D GPU/CPU & M44 3D projective rasterization) + **HarfBuzz / SkParagraph** (Advanced Typography)
> Styling Ingestion: **lightningcss** (load-time parsing, shorthand decomposition, selector matching) + **linebender/color** (CSS Color 4, Oklab/Oklch/HSL morphing)

## 0. Spec-Compliant CSS & Color Morphing (NEW)

- [x] **Dual inline style format**: `"style": { ... }` object or `"style": "display: flex; gap: 16px; color: #fff;"` declaration string (kebab/camelCase, `={{...}}` hoisted).
- [x] **Global stylesheets**: `project.styles: [".card { ... }", "h1 { ... }"]` with `*`/`tag`/`.class`/`#id`, descendant/child combinators, comma groups; specificity + source order; inline wins.
- [x] **Shorthand decomposition**: `border`/`border-top/...`/`outline`/`box-shadow`/`background` via lightningcss → canonical longhands.
- [x] **CSS Color 4**: `rgb(r g b / a)`, `hsl()`, `oklab()`, `oklch()`, `color(display-p3 ...)`, `color-mix(in oklch, ...)`, 148 named colors; out-of-gamut channels clamped per-channel to sRGB.
- [x] **Perceptual morphing**: gamma-accurate Oklab default, Oklch/HSL with `shorter|longer|increasing|decreasing` hue (`colorSpace`/`hue` per `animations[]`), premultiplied alpha (no dark fringe).
- [x] **AST unit normalization**: tokenizer-based `em|rem|vh|vw|vmin|vmax` → `px` in free-form strings (`url()`/quotes preserved); zero regex; load-time only, zero per-frame alloc.
- [x] Example: `examples/css-cascade-color-showcase.json` (4 scenes: cascade, Color 4 spaces, shorter-vs-longer hue, shorthands + relative units).

---

## 1. Supported CSS Styles (`156 / 156 Done`)

All 156 properties below are fully implemented, parsed, and rendered in the native Rust engine.

### 1.1 Flexbox & Flow Layout (12 properties)
- [x] **`display`**: `flex`, `grid`, `block`, `none`
- [x] **`flexDirection`**: `row`, `column`, `row-reverse` (`rowReverse`), `column-reverse` (`columnReverse`)
- [x] **`flexWrap`**: `nowrap`, `wrap`, `wrap-reverse` (`wrapReverse`)
- [x] **`justifyContent`**: `flex-start` (`start`), `center`, `flex-end` (`end`), `space-between`, `space-around`, `space-evenly`
- [x] **`alignItems`**: `flex-start` (`start`), `center`, `flex-end` (`end`), `baseline`, `stretch`
- [x] **`alignSelf`**: `auto`, `flex-start` (`start`), `center`, `flex-end` (`end`), `baseline`, `stretch`
- [x] **`alignContent`**: `flex-start` (`start`), `center`, `flex-end` (`end`), `space-between`, `space-around`, `stretch`
- [x] **`flexGrow`**: Floating point weight (`f32`, e.g. `1.0`, `2.0`)
- [x] **`flexShrink`**: Floating point shrinkage factor (`f32`, e.g. `0.0`, `1.0`)
- [x] **`flexBasis`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`flex`**: Shorthand string or number (`"1"`, `"1 1 auto"`, `"0 0 300px"`)
- [x] **`order`**: Visual display and layout child order sequence (`i32`, continuous interpolation rounded to integer)

### 1.2 CSS Grid Engine (15 properties)
- [x] **`gridTemplateColumns`**: Track templates with `fr`, `px`, `%`, `repeat()`, `minmax()` (e.g. `"1fr 1fr 1fr"`, `"250px 1fr"`)
- [x] **`gridTemplateRows`**: Track templates with `fr`, `px`, `%`, `repeat()`, `minmax()` (e.g. `"repeat(2, 1fr)"`)
- [x] **`gridTemplateAreas`**: Named grid areas ASCII matrix (`"\"header header\" \"sidebar content\""`) or row array (`["header header", "sidebar content"]`)
- [x] **`gridArea`**: Child placement to named template area (`"header"`) or 4-line coordinate span (`"1 / 1 / 3 / 3"`)
- [x] **`gridColumn`**: Item placement and span shorthand (`"span 2"`, `"1 / 3"`)
- [x] **`gridRow`**: Item placement and span shorthand (`"span 2"`, `"1 / 2"`)
- [x] **`gridColumnStart`**: Explicit column start line or span (`"1"`, `2`, `"span 2"`, animatable)
- [x] **`gridColumnEnd`**: Explicit column end line or span (`"3"`, `4`, `"span 1"`, animatable)
- [x] **`gridRowStart`**: Explicit row start line or span (`"1"`, `2`, `"span 2"`, animatable)
- [x] **`gridRowEnd`**: Explicit row end line or span (`"2"`, `3`, `"span 1"`, animatable)
- [x] **`gridAutoColumns`**: Automatic track sizing for implicit grid columns (`"auto"`, `"1fr"`, `"200px"`, animatable)
- [x] **`gridAutoRows`**: Automatic track sizing for implicit grid rows (`"auto"`, `"1fr"`, `"150px"`, animatable)
- [x] **`gridAutoFlow`**: Auto-placement algorithm (`row`, `column`, `rowDense`, `columnDense`)
- [x] **`justifyItems`**: Inline row-axis alignment for all items in the grid (`start`, `center`, `end`, `stretch`, `baseline`)
- [x] **`justifySelf`**: Inline row-axis alignment override for an individual child (`start`, `center`, `end`, `stretch`, `baseline`)

### 1.3 Box Dimensions, Sizing & Aspect Ratio (8 properties)
- [x] **`width`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`height`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`minWidth`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`minHeight`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`maxWidth`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`maxHeight`**: Length or percentage (`px`, `%`, `auto`)
- [x] **`aspectRatio`**: Float ratio multiplier or ratio string (e.g. `"16/9"`, `"16:9"`, `1.777`)
- [x] **`boxSizing`**: `content-box`, `border-box` mapped to Taffy `BoxSizing`

### 1.4 Spacing: Padding, Margin & Gap (16 properties)
- [x] **`padding`**: Shorthand uniform length (`px`, `%`, multi-value `"10px 20px"`)
- [x] **`paddingTop`**: Directional padding (`px`, `%`)
- [x] **`paddingRight`**: Directional padding (`px`, `%`)
- [x] **`paddingBottom`**: Directional padding (`px`, `%`)
- [x] **`paddingLeft`**: Directional padding (`px`, `%`)
- [x] **`margin`**: Shorthand uniform margin (`px`, `%`, `auto`, `"0 auto"`)
- [x] **`marginTop`**: Directional margin (`px`, `%`, `auto`)
- [x] **`marginRight`**: Directional margin (`px`, `%`, `auto`)
- [x] **`marginBottom`**: Directional margin (`px`, `%`, `auto`)
- [x] **`marginLeft`**: Directional margin (`px`, `%`, `auto`)
- [x] **`gap`**: Shorthand uniform gap (`px`, `%`)
- [x] **`rowGap`**: Row separation (`px`, `%`)
- [x] **`columnGap`**: Column separation (`px`, `%`)
- [x] **`gridGap`**: Grid-specific alias for uniform gap (`px`, `%`, animatable)
- [x] **`gridRowGap`**: Grid-specific alias for row separation (`px`, `%`, animatable)
- [x] **`gridColumnGap`**: Grid-specific alias for column separation (`px`, `%`, animatable)

### 1.5 Positioning & Stacking (9 properties)
- [x] **`position`**: `relative`, `absolute`
- [x] **`top`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`right`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`bottom`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`left`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`x`**: Coordinate offset alias for `left`
- [x] **`y`**: Coordinate offset alias for `top`
- [x] **`zIndex`**: Integer layer stacking order (`i32`)
- [x] **`visibility`**: `visible`, `hidden` (preserves Taffy layout dimensions while hiding rendering pass)

### 1.6 Typography & Text Formatting (10 properties)
- [x] **`color`**: Hex, RGB, RGBA, CSS color strings
- [x] **`fontSize`**: Pixel size (`px`, bare number, or `%`)
- [x] **`fontFamily`**: System font families or bundled OTF/TTF fonts
- [x] **`fontWeight`**: Numeric (`100`–`900`) and named (`normal`, `bold`, `bolder`, `lighter`)
- [x] **`fontStyle`**: `normal`, `italic`, `oblique`
- [x] **`lineHeight`**: Line height multiplier or pixel height
- [x] **`letterSpacing`**: Kerning / tracking in pixels
- [x] **`textAlign`**: `left`, `center`, `right`, `justify`
- [x] **`direction`**: Text flow direction (`ltr`, `rtl` via HarfBuzz BiDi)
- [x] **`textDecoration`**: `none`, `underline`, `line-through`, `overline`

### 1.7 Visual Decoration & Box Styling (12 properties)
- [x] **`backgroundColor`**: Solid fill color
- [x] **`background`**: Solid colors, linear/radial/conic gradients, procedural patterns, or image URLs
- [x] **`borderRadius`**: Uniform rounded corner radius (`px`, `%`)
- [x] **`borderTopLeftRadius`**: Specific top-left corner radius
- [x] **`borderTopRightRadius`**: Specific top-right corner radius
- [x] **`borderBottomLeftRadius`**: Specific bottom-left corner radius
- [x] **`borderBottomRightRadius`**: Specific bottom-right corner radius
- [x] **`borderWidth`**: Stroke border thickness in pixels (`LengthPercentage`)
- [x] **`borderColor`**: Stroke border color (Hex, `rgb(...)`, `rgba(...)`)
- [x] **`boxShadow`**: CSS box-shadow with multiple comma-separated halos and `inset` vignette shadows
- [x] **`opacity`**: Layer transparency (`0.0` to `1.0`)
- [x] **`overflow`**: Box clipping (`visible`, `hidden`, `clip`, `scroll`, `auto`)
- [x] **`overflowX`**: Independent horizontal clipping (`visible`, `hidden`, `clip`, `scroll`, `auto`)
- [x] **`overflowY`**: Independent vertical clipping (`visible`, `hidden`, `clip`, `scroll`, `auto`)

### 1.8 Phase 1: Cinematic Visual FX (6 properties — DONE)
- [x] **`backdropFilter`**: Real frosted glassmorphism blurring underlying scene layers (`blur(px)`, `saturate()`, etc.) via Skia `SaveLayerRec::backdrop` with rounded corner clipping
- [x] **`backgroundClip: "text"`**: Iridescent gradient & metallic shaded typography via Skia text foreground shaders
- [x] **`filter`**: Element post-processing filters (`blur`, `brightness`, `contrast`, `grayscale`, `invert`, `saturate`, `sepia`, `hue-rotate`, `drop-shadow`)
- [x] **Multiple `boxShadow` & `inset`**: Layered ambient core + halo glows, and mathematical even-odd `inset` shadows
- [x] **`mixBlendMode`**: Cinematic compositing modes (`screen`, `multiply`, `overlay`, `darken`, `lighten`, `color-dodge`, `color-burn`, `hard-light`, `soft-light`, `difference`, `exclusion`, `hue`, `saturation`, `color`, `luminosity`, `plus-lighter`)
- [x] **`isolation`**: `auto`, `isolate` (creates isolated offscreen stacking context containing `mixBlendMode` effects to parent bounds)

### 1.9 Phase 2: Kinetic Typography & Subtitles (18 properties — DONE)
- [x] **`textStroke` / `-webkit-text-stroke`**: Black/colored outline on typography for viral video captions (`"4px black"`, `"2.5px #6366f1"`) rendered via dual-pass outer stroke and fill
- [x] **`textStrokeWidth` & `textStrokeColor`**: Explicit numeric stroke thickness and color properties
- [x] **`textShadow` (Multi-Layer)**: Comma-separated glows and ambient drop-shadows (e.g. `"0 4px 12px rgba(0,0,0,0.9), 0 0 25px #38bdf8"`) via Skia `TextStyle::add_shadow`
- [x] **`fontVariantNumeric: "tabular-nums"`**: Jitter-free ticker animated numbers and monospaced digits in proportional typefaces (`tnum 1`)
- [x] **`fontFeatureSettings`**: Arbitrary OpenType feature tags (e.g. `"'tnum' 1, 'zero' 1"`)
- [x] **`textTransform`**: Automated character casing (`uppercase`, `lowercase`, `capitalize`, `none`)
- [x] **`lineClamp` & `maxLines`**: Explicit line count clamping for dynamic speech subtitles
- [x] **`textOverflow: "ellipsis"`**: Automatic Unicode ellipsis (`…`) truncation when content overflows container lines
- [x] **`textWrap: "balance"` & `"pretty"`**: Balanced headline line breaking eliminating orphan words
- [x] **`whiteSpace`**: Unwrapped text control (`normal`, `nowrap`, `pre`, `pre-wrap`, `pre-line`)
- [x] **`wordSpacing`**: Typography tracking and word gap adjustments
- [x] **`textDecorationStyle`**: Underscore styles (`solid`, `double`, `dotted`, `dashed`, `wavy`)
- [x] **`textDecorationColor`**: Stroke color for line decorations
- [x] **`textDecorationThickness`**: Stroke thickness multiplier for underlines
- [x] **`baselineShift`**: Vertical baseline offset for superscript/subscript typography
- [x] **`wordBreak`**: `normal`, `break-all`, `keep-all`, `break-word` (fine-grained line breaking across tokens)
- [x] **`overflowWrap`**: `normal`, `break-word`, `anywhere` (injects break opportunities for long unbroken strings/URLs)

### 1.10 Phase 3: Transform Pivots & 3D Spatial Depth (7 properties — DONE)
- [x] **`transformOrigin`**: Custom rotation/scale pivot points (`"top left"`, `"center bottom"`, `"50% 100%"`, `"120px 40px"`, `"center"`)
- [x] **`perspective` & `perspectiveOrigin`**: 3D camera distance (`perspective: 1000px`, `perspectiveOrigin: "50% 50%"`) evaluated as a Glam 4x4 perspective matrix with $M_{32} = -1/d$
- [x] **3D Transforms**: Full 4x4 Glam matrix pipeline supporting `rotateX(deg)`, `rotateY(deg)`, `rotateZ(deg)`, `rotate3d(x, y, z, deg)`, `translateZ(px)`, `scaleZ(val)`, `perspective(px)`, `matrix(...)`, and `matrix3d(...)`
- [x] **`backfaceVisibility`**: Automatic 3D backface culling (`visible`, `hidden`) by evaluating the normal Z-vector
- [x] **`transformStyle`**: Preserved 3D hierarchical stacking (`flat`, `preserve-3d`)
- [x] **`objectFit`**: Image and video scale fitting (`contain`, `cover`, `fill`, `none`)
- [x] **`objectPosition`**: Focal point position for cropped images and video (`center`, `top left`, `50% 20%`)

### 1.11 Phase 4: Background Textures & Repeating Patterns (5 properties — DONE)
- [x] **`backgroundSize`**: `cover`, `contain`, `auto`, explicit dimensions (`100px 100px`, `50% auto`, etc.)
- [x] **`backgroundPosition`**: `center`, `top right`, `50% 50%`, explicit pixel offsets (`20px 30px`, `center 70px`)
- [x] **`backgroundRepeat`**: `repeat`, `no-repeat`, `repeat-x`, `repeat-y`, `round`, `space`
- [x] **`backgroundBlendMode`**: `overlay`, `multiply`, `screen`, `darken`, `lighten`, etc.
- [x] **`backgroundImage` procedural textures**: Built-in algorithmic textures (`pattern:grid`, `pattern:dots`, `pattern:blueprint`, `pattern:stripes`, `pattern:checkerboard`) in addition to image cache assets (`url(...)`)

### 1.12 Phase 5: Technical Borders, Blueprint Strokes & Outlines (21 properties — DONE)
- [x] **`borderStyle`**: `solid`, `dashed`, `dotted`, `double`, `none`, `hidden` via Skia `PathEffect::dash`
- [x] **Directional Border Widths**: `borderTopWidth`, `borderRightWidth`, `borderBottomWidth`, `borderLeftWidth`
- [x] **Directional Border Colors**: `borderTopColor`, `borderRightColor`, `borderBottomColor`, `borderLeftColor`
- [x] **Directional Border Styles**: `borderTopStyle`, `borderRightStyle`, `borderBottomStyle`, `borderLeftStyle`
- [x] **Border Shorthands**: `border`, `borderTop`, `borderRight`, `borderBottom`, `borderLeft` (`"width style color"`)
- [x] **`outline`, `outlineWidth`, `outlineColor`, `outlineStyle`**: Framing strokes outside border-box
- [x] **`outlineOffset`**: Floating halo outset or inset offset around container border-box

### 1.13 HTML Tables Presentation Properties (5 properties — DONE)
- [x] **`verticalAlign`**: `baseline`, `top`, `middle`, `bottom`, `sub`, `super`, `text-top`, `text-bottom`
- [x] **`borderCollapse`**: `collapse`, `separate`
- [x] **`borderSpacing`**: Inset cell spacing length
- [x] **`tableLayout`**: `auto`, `fixed`
- [x] **`captionSide`**: `top`, `bottom`

### 1.14 Phase 6: Vector Clipping & Advanced Masking (7 properties — DONE)
- [x] **`clipPath`**: `circle(...)`, `ellipse(...)`, `polygon(...)`, `inset(...)`, and SVG `path(...)`
- [x] **`conicGradient` / `sweepGradient`**: Angular circular gradients (`conic-gradient(...)`)
- [x] **`maskImage` / `mask`**: Alpha & luminance stencils (`linear-gradient`, `radial-gradient`, `conic-gradient`, `url(...)`, `pattern:...`)
- [x] **`maskSize`**: Sizing of mask layer (`cover`, `contain`, `100% 100%`)
- [x] **`maskPosition`**: Alignment offset of mask layer (`center`, `top left`)
- [x] **`maskRepeat`**: Tiling repeat for mask layer
- [x] **`maskType`**: `alpha`, `luminance` (Rec. 709 grayscale luma matte conversion for video composition)

### 1.15 Phase 8: CSS Grid Completeness, Flow & Axis Clipping (17 properties — DONE)
- [x] **`order`**: Flex and grid visual display sequence with continuous lerp interpolation rounded to `i32`
- [x] **`overflowX` & `overflowY`**: Independent horizontal and vertical clipping rectangles in painter pass
- [x] **`gridTemplateAreas`**: Named 2D cell grid matrix mapping rectangular areas to layout lines
- [x] **`gridArea`**: Named area assignment desugaring or 4-line coordinate span shorthand
- [x] **`gridColumnStart` & `gridColumnEnd`**: Explicit line boundaries and spans on column axis (animatable)
- [x] **`gridRowStart` & `gridRowEnd`**: Explicit line boundaries and spans on row axis (animatable)
- [x] **`gridAutoColumns` & `gridAutoRows`**: Automatic track sizing for auto-placed overflow items (animatable)
- [x] **`gridAutoFlow`**: Automatic track placement algorithm (`row`, `column`, `rowDense`, `columnDense`)
- [x] **`gridGap`, `gridRowGap`, `gridColumnGap`**: Direct CSS Grid aliases for gap spacing with continuous interpolation
- [x] **`justifyItems`**: Inline item alignment for entire grid container (`start`, `center`, `end`, `stretch`, `baseline`)
- [x] **`justifySelf`**: Item-level inline alignment override in grid container (`start`, `center`, `end`, `stretch`, `baseline`)

---

## 2. Phase 7: Video Framing, Luma Mattes & Layout Stability (`COMPLETED`)

| Feature | Property | Values | Target Engine | Purpose |
| :--- | :--- | :--- | :--- | :--- |
| **Box Sizing** | `boxSizing` | `content-box`, `border-box` | Taffy `BoxSizing` | Prevents 100% width + padding overflow off the video canvas |
| **Motion Visibility** | `visibility` | `visible`, `hidden` | Painter early return | Preserves computed Taffy layout slots during entrance/exit timing |
| **Media Framing** | `objectPosition` | `center`, `50% 20%`, `top left` | Image/Video renderer | Controls focal point alignment for cropped video and image elements |
| **Luma Mattes** | `maskType` | `alpha`, `luminance` | Skia ColorFilter | Enables Rec. 709 grayscale video track mattes without alpha channel |
| **Blend Isolation** | `isolation` | `auto`, `isolate` | Skia `save_layer` | Contains `mixBlendMode` compositing passes within parent card |
| **Token Break** | `wordBreak` | `normal`, `break-all`, `break-word` | Text pre-pass / HarfBuzz | Prevents long identifiers/URLs from overflowing lower-thirds |
| **Wrap Opportunity** | `overflowWrap` | `normal`, `break-word`, `anywhere` | Text pre-pass / HarfBuzz | Allows wrapping inside unbreakable strings when bounds are exceeded |

---

## 3. Phase 8: CSS Grid Completeness, Flow & Axis Clipping (`COMPLETED`)

| Feature | Property | Values | Target Engine | Purpose & Animation |
| :--- | :--- | :--- | :--- | :--- |
| **Reordering** | `order` | Signed integer (`-2`, `0`, `1`, `10`) | Child pre-sorting / Taffy & Skia Painter | Reorders visual rendering and layout flow without altering DOM hierarchy. Animatable via continuous lerp rounded to integer. |
| **Axis Clipping** | `overflowX`, `overflowY` | `visible`, `hidden`, `clip`, `scroll`, `auto` | Taffy `Overflow` & Skia Canvas Clip | Allows horizontal-only banners/tickers or vertical-only feed clipping without unintended double-axis constraints. |
| **Named Grid Areas** | `gridTemplateAreas`, `gridArea` | String matrix / Row arrays / Area name | Layout Bridge & Taffy | Enables complex responsive video layouts (e.g. `header sidebar content footer`) desugared into clean grid lines. |
| **Grid Line Bounds** | `gridColumnStart`, `gridColumnEnd`, `gridRowStart`, `gridRowEnd` | Integer, span (`"span 2"`), `"auto"` | Taffy `Line<GridPlacement>` | Precise cell boundaries and spanning. Animatable line bounds. |
| **Implicit Tracks** | `gridAutoColumns`, `gridAutoRows`, `gridAutoFlow` | Track sizing list, `row`/`column`/`rowDense` | Taffy `GridAutoTracks` & `GridAutoFlow` | Clean handling and auto-packing of dynamically generated video items. Animatable track dimensions. |
| **Grid Gap Aliases** | `gridGap`, `gridRowGap`, `gridColumnGap` | Length (`px`), Percentage (`%`) | Taffy `Style.gap` | Familiar CSS Grid gap syntax. Animatable continuous lerp. |
| **Inline Grid Alignment** | `justifyItems`, `justifySelf` | `start`, `center`, `end`, `stretch`, `baseline` | Taffy `AlignItems` | Controls row-axis cell alignment for UI cards and badges within grid cells. |
