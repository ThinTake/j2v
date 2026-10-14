# J2V Native Rust — CSS Styles Support Matrix & Roadmap

> **Status Overview**  
> Total CSS Properties Cataloged: **104**  
> Currently Supported: **104** (100% Complete — All Marked `[x]` Done)  
> Upcoming / Planned: **0**  
> Core Engines: **Taffy 0.6** (Flexbox/Grid layout) + **Google Skia (skia-safe 0.80.1)** (2D GPU/CPU & M44 3D projective rasterization)

---

## 1. Supported CSS Styles (`104 / 104 Done`)

All 104 properties below are fully implemented, parsed, and rendered in the native Rust engine.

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
- [x] **`gap`**: Shorthand uniform gap (`px`, `%`)
- [x] **`rowGap`**: Row separation (`px`, `%`)
- [x] **`columnGap`**: Column separation (`px`, `%`)

### 1.5 Positioning & Stacking (6 properties)
- [x] **`position`**: `relative`, `absolute`
- [x] **`top`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`right`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`bottom`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`left`**: Inset coordinate (`px`, `%`, `auto`)
- [x] **`zIndex`**: Integer layer stacking order (`i32`)

### 1.6 Typography & Text Formatting (10 properties)
- [x] **`color`**: Hex, RGB, RGBA, CSS color strings
- [x] **`fontSize`**: Pixel size (`px`, bare number, or `%`)
- [x] **`fontFamily`**: System font families or bundled OTF/TTF fonts
- [x] **`fontWeight`**: Numeric (`100`–`900`) and named (`normal`, `bold`)
- [x] **`fontStyle`**: `normal`, `italic`, `oblique`
- [x] **`lineHeight`**: Line height multiplier
- [x] **`letterSpacing`**: Kerning / tracking in pixels
- [x] **`textAlign`**: `left`, `center`, `right`, `justify`
- [x] **`direction`**: Text flow direction (`ltr`, `rtl` via HarfBuzz BiDi)
- [x] **`textDecoration`**: `none`, `underline`, `line-through`

### 1.7 Visual Decoration & Box Styling (10 properties)
- [x] **`backgroundColor`**: Solid fill color
- [x] **`background`**: Solid colors or linear gradients (`linear-gradient(angle, stops...)`)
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

### 1.9 Phase 2: Kinetic Typography & Viral Subtitles (16 properties — DONE)
- [x] **`textStroke` / `-webkit-text-stroke`**: Black/colored outline on typography for viral video captions (`"4px black"`, `"2.5px #6366f1"`) rendered via dual-pass outer stroke and fill.
- [x] **`textStrokeWidth` & `textStrokeColor`**: Explicit numeric stroke thickness and color properties.
- [x] **`textShadow` (Multi-Layer)**: Comma-separated glows and ambient drop-shadows (e.g. `"0 4px 12px rgba(0,0,0,0.9), 0 0 25px #38bdf8"`) via Skia `TextStyle::add_shadow`.
- [x] **`fontVariantNumeric: "tabular-nums"`**: Jitter-free ticker animated numbers and monospaced digits in proportional typefaces (`tnum 1`).
- [x] **`fontFeatureSettings`**: Arbitrary OpenType feature tags (e.g. `"'tnum' 1, 'zero' 1"`).
- [x] **`textTransform`**: Automated character casing (`uppercase`, `lowercase`, `capitalize`, `none`).
- [x] **`lineClamp` & `maxLines`**: Explicit line count clamping for dynamic speech subtitles.
- [x] **`textOverflow: "ellipsis"`**: Automatic Unicode ellipsis (`…`) truncation when content overflows container lines.
- [x] **`textWrap: "balance"` & `"pretty"`**: Balanced headline line breaking eliminating orphan words.
- [x] **`whiteSpace`**: Unwrapped text control (`normal`, `nowrap`, `pre`, `pre-wrap`).
- [x] **`wordSpacing`**: Typography tracking and word gap adjustments.
- [x] **`textDecorationStyle`**: Underscore styles (`solid`, `double`, `dotted`, `dashed`, `wavy`).
- [x] **`textDecorationColor`**: Stroke color for line decorations.
- [x] **`textDecorationThickness`**: Stroke thickness multiplier for underlines.
- [x] **`baselineShift`**: Vertical baseline offset for superscript/subscript typography.

### 1.10 Phase 3: Transform Pivots & 3D Spatial Depth (5 properties — DONE)
- [x] **`transformOrigin`**: Custom rotation/scale pivot points (`"top left"`, `"center bottom"`, `"50% 100%"`, `"120px 40px"`, `"center"`, etc.) mathematically translated before and after local transformation.
- [x] **`perspective` & `perspectiveOrigin`**: 3D camera distance (`perspective: 1000px`, `perspectiveOrigin: "50% 50%"`) evaluated as a Glam 4x4 perspective matrix with $M_{32} = -1/d$ and origin shifts.
- [x] **3D Transforms**: Full 4x4 Glam matrix pipeline supporting `rotateX(deg)`, `rotateY(deg)`, `rotateZ(deg)`, `rotate3d(x, y, z, deg)`, `translateZ(px)`, `scaleZ(val)`, `perspective(px)`, `matrix(...)`, and `matrix3d(...)` concatenated directly onto Skia's canvas via `canvas.concat_44(&skia_safe::M44)`.
- [x] **`backfaceVisibility`**: Automatic 3D backface culling (`visible`, `hidden`) by evaluating the 2D projected determinant / normal Z-vector; elements flipped past 90 degrees are culled when set to `hidden`.
- [x] **`transformStyle`**: Preserved 3D hierarchical stacking (`flat`, `preserve-3d`).
- [x] **`objectFit`**: Image and video scale fitting (`contain`, `cover`, `fill`, `none`).

### 1.11 Phase 4: Background Textures & Repeating Patterns (4 properties — DONE)
- [x] **`backgroundSize`**: `cover`, `contain`, `auto`, explicit dimensions (`100px 100px`, `50% auto`, etc.)
- [x] **`backgroundPosition`**: `center`, `top right`, `50% 50%`, explicit pixel offsets (`20px 30px`, `center 70px`)
- [x] **`backgroundRepeat`**: `repeat`, `no-repeat`, `repeat-x`, `repeat-y`, `round`, `space`
- [x] **`backgroundBlendMode`**: `overlay`, `multiply`, `screen`, `darken`, `lighten`, etc. (composited with solid background color or gradients)
- [x] **`backgroundImage` procedural textures**: Built-in algorithmic textures (`pattern:grid`, `pattern:dots`, `pattern:blueprint`, `pattern:stripes`, `pattern:checkerboard`) in addition to image cache assets (`url(...)`)

### 1.12 Phase 5: Technical Borders, Blueprint Strokes & Outlines (7 properties — DONE)
- [x] **`borderStyle`**: `solid`, `dashed`, `dotted`, `double`, `none`, `hidden` via Skia `PathEffect::dash` (with rounded dot caps) and concentric dual strokes
- [x] **Directional Border Widths**: `borderTopWidth`, `borderRightWidth`, `borderBottomWidth`, `borderLeftWidth`
- [x] **Directional Border Colors**: `borderTopColor`, `borderRightColor`, `borderBottomColor`, `borderLeftColor`
- [x] **Directional Border Styles**: `borderTopStyle`, `borderRightStyle`, `borderBottomStyle`, `borderLeftStyle`
- [x] **Border Shorthands**: `border`, `borderTop`, `borderRight`, `borderBottom`, `borderLeft` (`"width style color"`)
- [x] **`outline`, `outlineWidth`, `outlineColor`, `outlineStyle`**: Framing strokes outside border-box
- [x] **`outlineOffset`**: Floating halo outset or inset offset around container border-box
- [x] **Asymmetric Corner Radii**: `borderTopLeftRadius`, `borderTopRightRadius`, `borderBottomRightRadius`, `borderBottomLeftRadius`

### 1.13 Inline HTML/CSS Text Spans & Tags
- [x] **`<b>` / `<strong>`**: Inline bold weight override
- [x] **`<i>` / `<em>`**: Inline italic slant override
- [x] **`<u>`**: Inline underline decoration
- [x] **`<s>` / `<del>` / `<strike>`**: Inline strikethrough decoration
- [x] **`<mark>`**: Inline highlight badge with golden background
- [x] **`<span color="...">` / `<span style="color: ...">`**: Inline token color overrides
- [x] **`<code>` / `<samp>` / `<tt>`**: Inline code — Noto Sans Mono at 0.9× size with subtle slate rounded-pill background
- [x] **`<kbd>`**: Keyboard key — Noto Sans Mono, bold, 0.85× size with stronger slate rounded-pill background
- [x] **`<pre>`**: Preformatted — Noto Sans Mono at full size, line breaks preserved, no pill
- [x] **`<br>`**: Explicit line breaks inside text paragraphs

### 1.14 Phase 6: Vector Clipping & Advanced Masking (3 properties — DONE)
- [x] **`clipPath`**: `circle(r at pos)`, `ellipse(rx ry at pos)`, `polygon(points...)`, `inset(offsets round radius)`, and SVG `path(...)` applied directly via Skia `canvas.clip_path`.
- [x] **`conicGradient` / `sweepGradient`**: Angular circular gradients (`conic-gradient(from angle at pos, stops...)` & `sweep-gradient(...)`) in `background`, `backgroundImage`, and text fills via modern Skia `gradient::shaders::sweep_gradient`.
- [x] **`maskImage` / `mask`**: Alpha mask feathering and stencils (`linear-gradient`, `radial-gradient`, `conic-gradient`, image asset `url(...)`, procedural `pattern:...`) composited across elements and camera viewports via Skia `save_layer` and `BlendMode::DstIn`.

---

## 2. Planned CSS Styles Roadmap (`100% Complete`)

All 104 cataloged CSS properties and visual effects are fully implemented, parsed, and rendered in the native Rust engine. All test suites pass.
