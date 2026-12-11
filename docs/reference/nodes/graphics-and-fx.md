# Graphics & FX Nodes Reference

This reference covers vector graphic generation, geometric primitives, Lottie animation playback, and particle simulations in J2V: `qrcode`, `svg`, `shape`, `lottie`, and `particles`. For single glyphs and logos, see the [`icon` node](icons.md) instead of hand-written `svg` markup.

---

## 1. Architecture Overview

Graphics and FX nodes composite vector artwork and dynamic simulations into Skia raster surfaces:
- **Vector Independence**: QR codes, SVG paths, and Lottie animations are rendered as scalable vectors without raster pixelation.
- **Thread-Safe Memoization**: `QrMatrixCache` and `SvgCache` compile matrices and abstract syntax trees once, eliminating redundant per-frame parsing across parallel worker threads.
- **Pure PRNG Determinism**: Particle simulations rely on a stateless Mulberry32 pseudo-random number generator, guaranteeing frame-scrubbing parity.

---

## 2. `qrcode` Node

The `qrcode` node generates scannable QR codes (ISO/IEC 18004 standard) with customizable module shapes, independent finder patterns, color styling, and center logo overlays.

### A. Minimal Example

```json
{
  "tag": "qrcode",
  "attrs": {
    "text": "https://thintake.in",
    "dotsType": "rounded",
    "cornersSquareType": "extra-rounded",
    "cornersDotType": "dots",
    "dotsColor": "#38bdf8",
    "cornersColor": "#818cf8",
    "backgroundColor": "transparent"
  },
  "style": {
    "width": "320px",
    "height": "320px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Allowed Values | Description |
| :--- | :--- | :--- | :--- | :--- |
| `text` | `string` | *(required)* | Non-empty string | The URL, text string, or payload encoded into the QR matrix. (Alias: `value`, or node `content`). |
| `errorCorrection` | `string` | `"M"` | `"L"`, `"M"`, `"Q"`, `"H"` | Reed-Solomon error correction level (§C). Promoted automatically to `"H"` when `logo` is set. |
| `margin` | `number` | `4` | `0` – `16` | Quiet zone padding in module grid units around the symbol. |
| `dotsType` | `string` | `"square"` | 6 shapes (§D) | Visual geometry of internal data body modules. |
| `cornersSquareType` | `string` | `"square"` | 4 shapes (§D) | Visual shape of the 3 outer finder ring patterns (7×7 module corners). |
| `cornersDotType` | `string` | `"square"` | 4 shapes (§D) | Visual shape of the 3 inner finder center dots (3×3 module core). |
| `dotsColor` | `string` | `"#000000"` | Hex, RGB, RGBA | Fill color for the body data modules. |
| `cornersColor` | `string` | `dotsColor` | Hex, RGB, RGBA | Fill color for outer finder rings and inner finder dots. |
| `backgroundColor` | `string` | `"#ffffff"` | Hex, RGB, `"transparent"` | Background fill color. If omitted or `"transparent"`, background is transparent. |
| `logo` | `string` | `null` | Path, URL, Data URI | Central image overlay. Files resolve relative to project root. |
| `logoSize` | `number` | `0.2` | `0.05` – `0.5` | Size ratio of the logo relative to the total QR symbol width. |
| `logoMargin` | `number` | `0.02` | `0.0` – `0.2` | Padding margin between the logo and surrounding modules. |

### C. Error Correction Levels & Auto-Boost

QR codes use Reed-Solomon error correction:
- `"L"`: ~7% recovery capacity (dense data, clean displays).
- `"M"`: ~15% recovery capacity (**default**).
- `"Q"`: ~25% recovery capacity (moderate obstruction).
- `"H"`: ~30% recovery capacity (highest redundancy).

> [!IMPORTANT]
> When `attrs.logo` is specified, the engine automatically elevates `"L"` and `"M"` levels to `"H"`. This guarantees scanning reliability when a central logo covers up to 25% of the symbol's surface area.

### D. Shape Variants

#### Body Modules (`dotsType`)
- `"square"`: Standard sharp rectangular modules.
- `"dots"`: Circular dots (radius 0.42 module units).
- `"rounded"`: Soft-cornered rectangles (`rx = 0.3`).
- `"extra-rounded"`: Organic continuous pill shapes (`rx = 0.5`).
- `"classy"`: Compact refined squares with micro-rounded corners.
- `"classy-rounded"`: Stylized circular nodules.

#### Finder Outer Rings (`cornersSquareType`)
- `"square"`: Strict ISO 7×7 square ring.
- `"dots"`: Ring formed by individual perimeter dots.
- `"rounded"`: Smoothly rounded outer ring corners.
- `"extra-rounded"`: Continuous pill-shaped ring.

#### Finder Inner Dots (`cornersDotType`)
- `"square"`: Solid 3×3 square core.
- `"dots"`: Circular focal dot.
- `"rounded"`: Soft-cornered core.
- `"extra-rounded"`: Circular pupil matching `"dots"`.

---

## 3. `svg` Node

Renders full SVG 1.1 / 2.0 vector documents with linear/radial gradients, clipping paths, nested transforms, stroke styling, and native declarative **SVG SMIL animations** (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, `<animateMotion>` with `<mpath>`) driven automatically by the node's local playback clock.

### A. Minimal Examples

#### From Local Asset
```json
{
  "tag": "svg",
  "attrs": {
    "src": "assets/illustration.svg"
  },
  "style": {
    "width": "400px",
    "height": "400px",
    "objectFit": "contain"
  }
}
```

#### From Inline SVG Markup
```json
{
  "tag": "svg",
  "content": "<svg viewBox='0 0 100 100'><circle cx='50' cy='50' r='40' fill='#38bdf8'/></svg>",
  "style": {
    "width": "200px",
    "height": "200px"
  }
}
```

#### From Data URI (RFC 2397)
```json
{
  "tag": "svg",
  "attrs": {
    "src": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxMDAgMTAwIj48Y2lyY2xlIGN4PSI1MCIgY3k9IjUwIiByPSI0MCIgZmlsbD0iIzM4YmRmOCIvPjwvc3ZnPg=="
  },
  "style": {
    "width": "160px",
    "height": "160px"
  }
}
```

#### Inline SMIL Animation (`<animateTransform>` + `<animateMotion>`/`<mpath>`)
```json
{
  "tag": "svg",
  "id": "orbit-smil",
  "attrs": {
    "speed": 1.25
  },
  "style": {
    "width": "360px",
    "height": "220px",
    "objectFit": "contain"
  },
  "content": "<svg viewBox='0 0 360 220' xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink'><defs><path id='arc' d='M 0 0 C 80 -80, 180 -80, 260 0'/></defs><path d='M 50 150 C 130 70, 230 70, 310 150' fill='none' stroke='#38bdf8' stroke-width='4' stroke-dasharray='12 8'><animate attributeName='stroke-dashoffset' from='0' to='-40' dur='1.5s' repeatCount='indefinite'/></path><g><animateTransform attributeName='transform' type='rotate' from='0 50 150' to='360 50 150' dur='4s' repeatCount='indefinite'/><circle cx='50' cy='150' r='18' fill='none' stroke='#a855f7' stroke-width='4' stroke-dasharray='12 8'/></g><g transform='translate(50, 150)'><g id='shuttle'><animateMotion dur='2.5s' repeatCount='indefinite' rotate='auto'><mpath xlink:href='#arc'/></animateMotion><polygon points='12,0 -8,-7 -4,0 -8,7' fill='#f59e0b'/></g></g></svg>"
}
```
> Anchor `<animateMotion>` inside an outer `<g transform="translate(x, y)">` wrapper when using `rotate="auto"` so both J2V and web browsers preserve the base anchor offset. Target `#orbit-smil:#shuttle` from `<presenter>` or `<callout>` for live motion tracking.

### B. Attribute & Style Reference

| Property | Placement | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` | `attrs` | `string` | `null` | Local file path, remote URL, or `data:image/svg+xml` URI. |
| `content` | node | `string` | `null` | Raw inline XML markup string (alternative to `src`). |
| `objectFit` | `style` | `string` | `"contain"` | How the SVG `viewBox` maps into the node box: `"contain"`, `"cover"`, `"fill"`, `"none"`. |
| `objectPosition` | `style` | `string` | `"center"` | CSS alignment position (e.g. `"center"`, `"left top"`). |
| `width` / `height` | `style` | `length` | `auto` | Layout dimensions. When omitted, derives from SVG intrinsic dimensions. |
| `smil` | `attrs` | `boolean` | `true` | Enable or disable declarative SVG SMIL playback. Set `false` to freeze on the static base SVG without SMIL overrides. |
| `speed` | `attrs` | `number` | `1.0` | Playback speed multiplier applied to SMIL document time (`local_time × speed + timeOffset`). |
| `timeOffset` | `attrs` | `number` | `0.0` | Constant offset in seconds added to scaled SMIL time before clamping at `0.0`. |
| `time` / `seek` | `attrs` | `number` | `null` | Explicit SMIL timestamp override (in seconds), bypassing `local_time × speed + timeOffset`. Paint-only and bakeable via `onFrame` / `={{ }}`. |

#### Standalone PNG Preview

Use `j2v svg-to-png <file.svg> --time 1.5 -o .j2v/preview.png` or MCP `preview_svg({ svg, time: 1.5 })` / `preview_svg({ svgPath, time: 1.5 })` to rasterize artwork at any SMIL timestamp without creating a J2V project. The export shares this node's `usvg` → Skia vector painter and SMIL evaluator, uses intrinsic dimensions unless overridden, preserves transparency by default, and returns an MCP Image block by default. Standalone previews accept embedded data-URI assets but intentionally ignore external file/URL image references.

### C. SVG Animation Attributes (Incremental Diagrams & SMIL Controls)

For step-by-step builds on static or animated SVGs, wrap each step in a
top-level `<g id="...">` and drive these **paint-only** `attrs` (numbers/booleans, not
markup — the document parses once and stays cached). All incremental reveal
keys plus SMIL playback keys (`smil`, `speed`, `timeOffset`, `time`, `seek`) are
bakeable via `onFrame` / `={{ }}` and never set `affects_layout`:

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `step` | `integer` | *all* | Count of visible top-level groups (`0` hides all, `3` shows the first three). |
| `progress` | `0.0 – 1.0` | *all* | Continuous reveal across top-level groups (`round(progress × total)` visible). |
| `reveal` | `string` | `"cut"` | `"fade"` gives the boundary group fractional opacity instead of a hard cut. |
| `draw` / `drawProgress` | `0.0 – 1.0` | *none* | Stroke draw-on amount (dash window over measured path length). Fill-only shapes fade instead of popping. |
| `drawIds` / `drawId` | `string` \| `string[]` | *all strokes* | Comma-separated ids (or array) limiting draw-on to matching `<g>`/`<path>` ids. Author dashes are replaced while drawing. |
| `visibleIds` | `string` \| `string[]` | *none* | Explicit allowlist of group ids (overrides `step`/`progress`). Empty-id nodes stay visible. |
| `highlightIds` / `highlight` | `string` \| `string[]` | *none* | Ids to keep at full opacity; everything else dims to `dimOpacity`. |
| `dimOpacity` | `number` | `0.25` | Dim level for non-highlighted groups. |

```json
{
  "tag": "svg",
  "attrs": { "drawIds": "route-path", "reveal": "fade" },
  "style": { "width": "1200px", "height": "440px" },
  "content": "<svg viewBox='0 0 300 110' xmlns='http://www.w3.org/2000/svg'><g id='base'>…</g><g id='s1'>…</g><g id='s2'>…</g><path id='route-path' d='M5 90 L295 90' stroke='#38bdf8' stroke-width='6' fill='none'/></svg>",
  "onFrame": "#{ attrs: #{ step: 1 + floor(progress * 2.99), draw: clamp((progress - 0.5) * 2.0, 0.0, 1.0) } }"
}
```

Rules of thumb: `step` for discrete word/state beats, `progress` (+`reveal: fade`)
for smooth sweeps, `draw` (+`drawIds`) for path tracing, `visibleIds` for
non-linear or branching reveals, `highlightIds` for focus tours. Combine freely
— e.g. steps mount while a connector draws in the second half (see
`examples/svg-animations-demo.json` scenes 01–08 and `examples/svg-smil-showcase.json`
for declarative W3C SVG 1.0 SMIL animation patterns).

### D. Word-Synced Incremental Builds

For narration-driven reveals you have two patterns:

1. **Param-driven (one node):** a single `<svg>` with `step`/`visibleIds`
   computed from `word.index` in `onFrame`
   (`#{ attrs: #{ step: word.index + 1 } }` with `attrs.audioId` on a narrator).
2. **Layered DAG (no Rhai):** split the SVG by `<g id>` into stacked `<svg>`
   nodes with identical `viewBox`, `position: absolute` in a relative stage,
   each with `triggerBy: "vo@word:<token>"` + `animationIn: popIn`
   (see `examples/svg-animations-demo.json` scene 09, and the narration-track
   scene 11 which mixes both).

Word anchors need an aligner; for offline work set
`"tts": { "align": { "mode": "estimate" } }` so `@word:` resolves from
transcript pacing (see [Audio & TTS](../audio-and-tts.md)).

### E. Escape Hatch: Per-Frame `src` Rewrites

`onFrame` may return `#{ attrs: #{ src: "<svg … fill='${mix_color(a, b, progress)}'>…" } }`
to morph arbitrary markup per frame. It works (content-hash cache + LRU bound
keep it correct), but re-parses every distinct frame — reserve it for small
algorithmically generated art (<64KB).

### F. Choosing an SVG Animation Mode

| Mechanism | Best For | Runtime Cost |
| :--- | :--- | :--- |
| **Native SMIL** (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, `<animateMotion>`/`<mpath>`) | Self-contained SVG motion: rotating gears, orbit curves, `stroke-dashoffset` loops, keyframe splines, syncbase chains (`id.end+0.2s`), `<path d>` or `viewBox` morphs, color fades. Driven by local clock or `smil`/`speed`/`timeOffset`/`time`. Works identically in `<img src="...svg">` and standalone `j2v svg-to-png --time`. | **Tier 1 (`FastAnimated`):** single parse + zero re-parse for paint/transform/motion.<br>**Tier 2 (`DomAnimated`):** DOM + snapshot LRU cache for geometry/`d`/`<stop>`/`viewBox`. |
| **Param-driven `SvgAnim`** (`step`, `progress`, `draw`, `highlightIds`, `visibleIds`) + `onFrame` | Speech-synced diagram reveals (`word.index` / `@word:`), audio-reactive `highlightIds`, or progressive stroke draw-on (`draw`). **Composes cleanly with SMIL** in the same SVG. | Zero XML rebuilds; single parse, paint-only `attrs` (Taffy layout cache stays hot). |
| **Layered `<svg>` DAG** (`triggerBy`) | Discrete visual layers needing J2V `animationIn` transitions (`popIn`, `slideInRight`) per layer. | Static Tier-0 SVGs stacked in a `position: "relative"` box. |
| **Rhai `onFrame` `src` / `content` Rewrites** | Procedural geometry synthesized by frame math/simulation that cannot be expressed declaratively in SMIL. | Re-parses `usvg::Tree` on every distinct frame (LRU-32 cache). |

---

## 4. `shape` Node

The `shape` node draws lightweight vector primitives directly in the layout without XML document overhead.

### A. Minimal Examples

#### Rounded Rectangle
```json
{
  "tag": "shape",
  "attrs": {
    "kind": "rect",
    "fill": "#1e293b",
    "stroke": "#38bdf8",
    "strokeWidth": 2.0
  },
  "style": {
    "width": "240px",
    "height": "120px",
    "borderRadius": "12px"
  }
}
```

#### Vector Path (`<path d="...">`)
```json
{
  "tag": "shape",
  "attrs": {
    "kind": "path",
    "d": "M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5",
    "fill": "transparent",
    "stroke": "#a855f7",
    "strokeWidth": 3.0
  },
  "style": {
    "width": "80px",
    "height": "80px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Allowed Values | Description |
| :--- | :--- | :--- | :--- | :--- |
| `kind` | `string` | `"rect"` | `"rect"`, `"circle"`, `"ellipse"`, `"line"`, `"path"` | Geometric primitive type to render. |
| `fill` | `string` | `null` | Hex, RGB, RGBA | Interior fill color. |
| `stroke` | `string` | `null` | Hex, RGB, RGBA | Border stroke color. |
| `strokeWidth` | `number` | `0.0` | Positive number (px) | Outline stroke thickness. |
| `d` | `string` | `null` | SVG path commands | Standard SVG path data (e.g. `"M10 10 L90 90 Z"`). Required when `kind: "path"`. |

> [!NOTE]
> When `kind: "line"` is selected, the node draws a vector line from the top-left coordinate `(0, 0)` to the bottom-right `(width, height)` of the bounding box.

---

## 5. `lottie` Node

The `lottie` node plays Adobe After Effects Bodymovin/Lottie vector animations via Google Skia's built-in **Skottie** engine with sub-millisecond frame scrubbing. The tag `skottie` is an interchangeable alias.

### A. Minimal Example

```json
{
  "tag": "lottie",
  "attrs": {
    "src": "assets/celebration.json",
    "speed": 1.2,
    "loop": true
  },
  "style": {
    "width": "400px",
    "height": "400px",
    "objectFit": "contain"
  }
}
```

### B. Attribute & Style Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `src` | `string` | *(required)* | Local file path, remote HTTP/HTTPS URL, raw inline JSON string, or `data:` URI. (Alias: node `content`). |
| `speed` | `number` | `1.0` | Playback speed multiplier (`2.0` = 2× fast forward, `0.5` = slow motion). |
| `loop` | `boolean` | `true` | When `true`, loops continuously across the node's duration. When `false`, freezes on the final frame. |
| `objectFit` | `style` | `"contain"` | Scaling mode: `"contain"`, `"cover"`, `"fill"`, `"none"`. |
| `opacity` | `style` | `1.0` | Node transparency. |
| `transform`| `style` | `null` | Standard CSS transforms (`scale`, `rotate`, `translate`). |

### C. Timeline Frame Scrubbing & Math

The Skottie animation playhead is synchronized with the node's local timeline:

$$\text{elapsed} = \text{local\_time} \times |\text{speed}|$$

- **Looping (`loop: true`)**:
  $$\text{frame} = \text{in\_point} + (\text{elapsed} \pmod{\text{duration}}) \times \text{fps}$$
- **One-Shot (`loop: false`)**:
  $$\text{frame} = \min\left(\text{in\_point} + \text{elapsed} \times \text{fps},\, \text{out\_point} - 0.001\right)$$

---

## 6. `particles` Node

The `particles` node simulates 2D physics particles for celebrations, weather effects, sparks, and ambient dust.

### A. Minimal Example

```json
{
  "tag": "particles",
  "attrs": {
    "preset": "confetti",
    "count": 180,
    "origin": [0.5, 0.4],
    "speed": 400,
    "gravity": 650,
    "life": 3.0,
    "loop": true
  },
  "style": {
    "position": "absolute",
    "top": "0px",
    "left": "0px",
    "width": "1920px",
    "height": "1080px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | `"confetti"` | Built-in configuration: `"confetti"`, `"sparkles"`, `"snow"`, `"embers"`, `"bubbles"`. |
| `emission` | `string` | *per preset* | `"burst"` (one-shot from an origin) or `"continuous"` (ambient volume field). |
| `count` | `number` | `150` | Maximum concurrent particles (1 to 2000). |
| `origin` | `[x, y]` | `[0.5, 0.35]` | Normalized emitter origin coordinates (`[0.0, 0.0]` is top-left, `[1.0, 1.0]` is bottom-right). |
| `angle` | `number` | `-90` | Directional ejection angle in degrees (`-90` is up, `0` is right, `90` is down, `180` is left). |
| `spread` | `number` | `55` | Ejection cone angular spread in degrees (`0` to `360`). `360` creates an omnidirectional blast. |
| `speed` | `number` | *per preset* | Initial ejection velocity in pixels per second. |
| `gravity` | `number` | *per preset* | Downward vertical acceleration in px/s². Negative values cause particles to float upward. |
| `wind` | `number` | `0` | Constant horizontal acceleration in px/s² (positive pushes right, negative left). |
| `sway` | `number` | *per preset* | Lateral sinusoidal flutter oscillation amplitude in pixels. |
| `shapes` | `string[]` | *per preset* | Array of geometry shapes to sample: `["rect"]`, `["circle"]`, or `["rect", "circle"]`. |
| `colors` | `string[]` | *per preset* | Palette of hex or RGB color strings cycled among particles. |
| `size` | `number` \| `[min, max]` | *per preset* | Particle size in pixels. Either a fixed float or a random range. |
| `life` | `number` | `3.0` | Lifespan in seconds for burst mode. |
| `loop` | `boolean` | `false` | When `true`, loops the burst simulation every `life` seconds. (Continuous mode always loops). |
| `twinkle` | `boolean` | `false` | Enables procedural opacity pulsing over time. |
| `fadeIn` | `number` | `0.08` | Fade-in duration as a fraction of lifespan (0.0 to 1.0). |
| `fadeOut` | `number` | `0.35` | Fade-out duration as a fraction of lifespan (0.0 to 1.0). |
| `seed` | `number` | `7` | 32-bit integer seed for the Mulberry32 PRNG. |

### C. Presets Breakdown

| Preset | Default Emission | Default Shapes | Gravity (px/s²) | Speed (px/s) | Sway (px) | Size (px) | Twinkle |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| **`confetti`** | `burst` | `["rect"]` | `600` (down) | `360` | `40` | `[5, 11]` | `false` |
| **`sparkles`** | `continuous` | `["circle"]` | `0` (float) | `26` | `12` | `[1.5, 4]` | `true` |
| **`snow`** | `continuous` | `["circle"]` | `0` (down) | `65` | `34` | `[2, 5]` | `false` |
| **`embers`** | `continuous` | `["circle"]` | `-75` (rise) | `85` | `18` | `[2, 6]` | `true` |
| **`bubbles`** | `continuous` | `["circle"]` | `-40` (rise) | `48` | `24` | `[4, 12]` | `false` |

> [!NOTE]
> `particles` is a pure canvas simulation node. Specifying `content` or `children` on `particles` is invalid and will be flagged as an error by `j2v validate`.

---

## 7. `shader` Node

The `shader` node executes fragment shaders in standard **Shadertoy GLSL** or WebGL GLSL format via Skia's `SkRuntimeEffect`.

### A. Minimal Example

```json
{
  "tag": "shader",
  "attrs": {
    "src": "shaders/retro-grid.glsl",
    "uniforms": {
      "speed": 1.5,
      "glowColor": "#00ffcc"
    }
  }
}
```

Or with inline GLSL code:

```json
{
  "tag": "shader",
  "attrs": {
    "glsl": "void mainImage(out vec4 fragColor, in vec2 fragCoord) { vec2 uv = fragCoord / iResolution.xy; fragColor = vec4(uv.x, uv.y, sin(iTime), 1.0); }"
  },
  "style": {
    "width": "400px",
    "height": "400px",
    "borderRadius": "24px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `src` | `string` | `null` | Path to a `.glsl` or `.frag` shader file (relative to project directory). |
| `glsl` | `string` | `null` | Inline GLSL fragment shader source code. (Alias: node `content`). |
| `uniforms` | `object` | `{}` | Custom uniform values passed to the shader (`float`, `vec2`, `vec3`, `vec4`, `int`, hex color). |
| `channels` | `object` | `{}` | Map of texture inputs for `iChannel0` through `iChannel3` (`{ "iChannel0": "assets/noise.png" }`). |
| `flipY` | `boolean` | `true` | Inverts the vertical coordinate (`iResolution.y - fragCoord.y`) so Shadertoy shaders render upright. |

### C. Default Sizing Invariant

When `width` and `height` are omitted in `style`, the `shader` node automatically defaults to **`width: "100%", height: "100%"`** of its parent container. If placed in an unconstrained container without parent dimensions, it falls back to **400×300**.

### D. Built-In Standard Uniforms

Every `shader` node receives these uniforms automatically:

| Uniform | Type | Description |
| :--- | :--- | :--- |
| `iResolution` | `vec3` | Viewport dimensions in pixels: `vec3(width, height, 1.0)` (or `vec2` in WebGL). |
| `u_resolution` | `vec2` | Viewport dimensions: `vec2(width, height)` (classic WebGL format). |
| `iTime` | `float` | Playback time in seconds since the node mounted. |
| `u_time` | `float` | Playback time in seconds (classic WebGL format). |
| `iTimeDelta` | `float` | Frame duration (typically `0.0333s` at 30 fps). |
| `iFrame` | `int` | Frame index since the node mounted (packed as `i32`). |
| `progress` | `float` | Normalized node playback progress (`0.0` to `1.0`). |
| `iMouse` | `vec4` | Mouse/cursor coordinates (defaults to container center). |
| `iChannel0`–`3` | `shader` | Optional child texture samplers loaded via `attrs.channels`. |

### E. Supported GLSL Subset & SkSL Transpilation

The Skia runtime effect pipeline automatically transpiles GLSL fragment shaders to SkSL:

1. **Direct SkSL**: Any shader declaring `half4 main(float2 fragCoord)` is compiled directly.
2. **Shadertoy GLSL**: Shaders declaring `void mainImage(out vec4 fragColor, in vec2 fragCoord)` are wrapped with standard uniform bindings and coordinate flipping (`flipY`). Calls to `texture(iChannel0..3, uv)` and `texture2D(iChannel0..3, uv)` are rewritten to `sampleChannel0..3(uv)` evaluated against bound Skia image shaders.
3. **Classic WebGL GLSL**: Shaders with `void main()` have `gl_FragCoord` and `gl_FragColor` shimmed to local variables and returned as `half4`.
4. **Header Sanitization**: Precision directives (`precision mediump float;`, etc.) and `#version` headers are stripped automatically.
5. **Typed Uniform Packing**: Integer uniforms (`int`, `iFrame`, `bars`) are packed as signed 32-bit integers (`i32`), floats as `f32`, and CSS hex color strings as `float4` (`vec4`).

