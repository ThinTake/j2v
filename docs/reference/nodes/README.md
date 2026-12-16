# Node Catalog & Universal Properties Reference

This document serves as the master catalog index for all **118 supported node tags** in the J2V engine (90 HTML page-building tags + 28 J2V-only tags), detailing universal timing properties, animation contracts, layout integration, and tag categories.

---

## 1. Universal Node Properties

Every node in J2V shares a common core schema derived from the Rust AST definition ([`j2v_types::Node`](../../../crates/j2v-types/src/node.rs)). All property names are strictly **camelCase**.

### A. Core Properties Table

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `tag` | `string` | *(required)* | Identifies the node type. Must be one of the 118 supported tags (§2). |
| `id` | `string` | `null` | Unique identifier for timeline dependencies, camera tracking, and relative triggers. |
| `start` | `string` \| `number` | `"0s"` | Starting offset relative to the scene beginning (e.g. `"1.5s"`, `"45f"`, `"01:23.45"`). |
| `duration` | `string` \| `number` | *auto* | Lifespan duration. Supports dynamic bounds (e.g. `"until:next_node@start\|1.5s"`). |
| `end` | `string` \| `number` | `null` | Explicit end timestamp (alternative to `duration`). |
| `triggerBy` | `string` \| `string[]` | `null` | Relative timeline dependency (e.g. `"intro@end + 0.3s"`, `["header@start", "voice@end"]`). |
| `content` | `string` | `null` | Plain text or inline markup (formulas, SVGs, model paths). Mutually exclusive with `children`. |
| `attrs` | `object` | `{}` | Tag-specific attribute key-value map. |
| `style` | `object` | `{}` | CSS styling and box model properties (e.g. `width`, `height`, `backgroundColor`, `opacity`). |
| `animationIn` | `object` | `null` | Entrance transition preset configuration (§B). |
| `animationOut` | `object` | `null` | Exit transition preset configuration (§C). |
| `animations` | `array` | `[]` | Keyframe property animation sequence (§D). |
| `children` | `Node[]` | `[]` | Nested child nodes array. |
| `slot` | `string` | `null` | Targets a named `slot` inside a reusable component template. |
| `onFrame` | `string` | `null` | Rhai frame script evaluated during post-timeline pre-baking. |
| `frameExprs` | `object` | `{}` | Hoisted reactive expressions (`content`, `style.<prop>`, `attrs.<prop>`). |
| `script` | `string` | `null` | Template helper functions attached during template expansion. |

---

### B. Entrance Animations (`animationIn`)

Defines how an element animates into view when its timeline begins:

```json
"animationIn": {
  "preset": "fadeInUp",
  "duration": "0.6s",
  "delay": "0.1s",
  "easing": "easeOutCubic",
  "distance": 30.0
}
```

| Field | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | *(required)* | Animation preset (e.g. `fadeIn`, `fadeInUp`, `slideInLeft`, `zoomIn`, `popIn`, `typing`). |
| `duration` | `string` \| `number` | `"0.6s"` | Duration of the entrance transition. |
| `delay` | `string` \| `number` | `"0s"` | Hold time before the entrance begins. |
| `easing` | `string` | `"easeOutCubic"` | Easing curve name (e.g. `ease`, `easeOutCubic`, `spring`, `cubic-bezier(...)`). |
| `distance` | `number` | `30.0` | Travel distance in pixels for slide and pop presets. |
| `speed` | `number` | `1.0` | Velocity factor for typewriter reveal effects. |
| `typing` | `boolean` | `false` | Enables character-by-character monotonic typewriter reveal. |
| `caret` | `boolean` | `false` | Displays a blinking terminal cursor caret at the text reveal point. |

---

### C. Exit Animations (`animationOut`)

Defines how an element leaves the scene before its duration concludes:

```json
"animationOut": {
  "preset": "fadeOutDown",
  "duration": "0.4s",
  "easing": "easeInQuad"
}
```

| Field | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `preset` | `string` | *(required)* | Exit preset (e.g. `fadeOut`, `fadeOutDown`, `slideOutRight`, `zoomOut`, `popOut`). |
| `duration` | `string` \| `number` | `"0.6s"` | Duration of the exit transition. |
| `easing` | `string` | `"easeInQuad"` | Easing curve name. |
| `distance` | `number` | `30.0` | Travel distance in pixels. |

---

### D. Keyframe Property Animations (`animations`)

Enables arbitrary property tweening across the node's lifespan:

```json
"animations": [
  {
    "trigger": "1.0s",
    "duration": "2.0s",
    "easing": "easeInOutCubic",
    "properties": {
      "style.opacity": { "from": 0.2, "to": 1.0 },
      "style.transform": { "from": "scale(0.8)", "to": "scale(1.0)" },
      "attrs.position": { "from": 0.0, "to": 1.0 }
    }
  }
]
```

---

## 2. Master Catalog Index (All 118 Tags)

The table below lists all 118 node tags recognized by the J2V engine, grouped by functional domain:

| Tag | Category | Description | Reference Guide |
| :--- | :--- | :--- | :--- |
| **`video`** | Media | Video playback, trimming, speed scaling, hardware decoding | [`media.md`](media.md#2-video-node) |
| **`img`** | Media | Raster (PNG, JPEG, WebP) and vector images, Data URIs | [`media.md`](media.md#3-img-node) |
| **`audio`** | Media | 48kHz audio track mixing, volume gain, equal-power pan | [`media.md`](media.md#4-audio-node) |
| **`waveform`** | Media | Audio-reactive spectrum bars, waves, radial rings, glow ribbons | [`media.md`](media.md#5-waveform-node) |
| **`captions`** | Media | Subtitle pills, .srt/.vtt file sync, karaoke word highlighting | [`media.md`](media.md#6-captions-node) |
| **`narrator`** | Media | Text-to-speech synthesis, duration estimation, DAG timeline anchors | [`media.md`](media.md#7-narrator-node) |
| **`chart`** | Data Display | Bar columns, line graphs, area fills, donut/pie rings | [`data-display.md`](data-display.md#2-chart-node) |
| **`kpi`** | Data Display | Executive metric card, primary value, trend indicators | [`data-display.md`](data-display.md#3-kpi-node) |
| **`counter`** | Data Display | Animated count-ups, currency, timers, compact suffixes, keyframes | [`data-display.md`](data-display.md#4-counter-node) |
| **`progress`** | Data Display | Linear progress bars, radial rings, segmented step gauges | [`data-display.md`](data-display.md#5-progress-node) |
| **`ticker`** | Data Display | Infinite seamless text crawl, stock tickers, news loop rails | [`data-display.md`](data-display.md#6-ticker-node) |
| **`qrcode`** | Graphics & FX | ISO/IEC 18004 QR codes, 6 module shapes, 4 finder rings, logo overlay | [`graphics-and-fx.md`](graphics-and-fx.md#2-qrcode-node) |
| **`svg`** | Graphics & FX | Full SVG 1.1/2.0 vector rendering + declarative SMIL animations (`<animate*>`, `<set>`) | [`graphics-and-fx.md`](graphics-and-fx.md#3-svg-node) |
| **`shape`** | Graphics & FX | Geometric vector primitives: rect, circle, ellipse, line, path | [`graphics-and-fx.md`](graphics-and-fx.md#4-shape-node) |
| **`lottie`** | Graphics & FX | Bodymovin vector animation player powered by Skia Skottie | [`graphics-and-fx.md`](graphics-and-fx.md#5-lottie-node) |
| **`particles`** | Graphics & FX | Mulberry32 PRNG 2D particle simulation (confetti, snow, embers) | [`graphics-and-fx.md`](graphics-and-fx.md#6-particles-node) |
| **`icon`** | Graphics & FX | Vendored icon packs (lucide, tabler, simple, material) — `<icon set="lucide" name="terminal" />` | [`icons.md`](icons.md) |
| **`shader`** | Graphics & FX | Custom GLSL fragment shader surface | [`graphics-and-fx.md`](graphics-and-fx.md) |
| **`diagram`** | Graphics & FX | Declarative layered architecture diagrams & flowcharts (`LR`/`TB`, themes, `steps`) | [`diagram.md`](diagram.md) |
| **`flow`** | Graphics & FX | Alias for `diagram` | [`diagram.md`](diagram.md) |
| **`math`** | Math & 3D | RaTeX/LaTeX equations, embedded KaTeX fonts, equation-state morphing | [`math-and-3d.md`](math-and-3d.md#2-math-node) |
| **`typst`** | Math & 3D | Legacy alias for `math`; now uses RaTeX/LaTeX syntax | [`math-and-3d.md`](math-and-3d.md#2-math-node) |
| **`3d`** | Math & 3D | Hardware WGPU/Kiss3d 3D scenes, primitives, glTF models, alpha transparency | [`math-and-3d.md`](math-and-3d.md#3-3d-node) |
| **`camera`** | Interactive | Virtual director's camera: 2D zoom/pan, 3D rig, tracking, shake | [`interactive-and-cues.md`](interactive-and-cues.md#2-camera-node) |
| **`cursor`** | Interactive | Simulated mouse pointer, Bibata vector art, waypoints, click ripples | [`interactive-and-cues.md`](interactive-and-cues.md#3-cursor-node) |
| **`callout`** | Interactive | Target point spotlight, leader line, auto-flipping label bubble | [`interactive-and-cues.md`](interactive-and-cues.md#4-callout-node) |
| **`compare`** | Interactive | Split before/after visual slider wipe with draggable handle chrome | [`interactive-and-cues.md`](interactive-and-cues.md#5-compare-node) |
| **`presenter`** | Interactive | Tip-locked pointer & hand-drawn ink gestures (`point`, `circle`, `trace`, `connect`, `rest`) | [`interactive-and-cues.md`](interactive-and-cues.md#6-presenter-node) |
| **`h1`** | Typography | Primary headline level 1 (default `fontSize: 32px`, bold) | [`typography.md`](typography.md) |
| **`h2`** | Typography | Sub-headline level 2 (default `fontSize: 24px`, bold) | [`typography.md`](typography.md) |
| **`h3`** | Typography | Section header level 3 (default `fontSize: 20px`, bold) | [`typography.md`](typography.md) |
| **`h4`** | Typography | Minor header level 4 (default `fontSize: 18px`, bold) | [`typography.md`](typography.md) |
| **`h5`** | Typography | Minor header level 5 (default `fontSize: 16px`, bold) | [`typography.md`](typography.md) |
| **`h6`** | Typography | Minor header level 6 (default `fontSize: 14px`, bold) | [`typography.md`](typography.md) |
| **`p`** | Typography | Paragraph text block with vertical margin | [`typography.md`](typography.md) |
| **`span`** | Typography | Inline styled text fragment | [`typography.md`](typography.md) |
| **`text`** | Typography | Generic text element | [`typography.md`](typography.md) |
| **`strong`** | Typography | Bold emphasis text (`fontWeight: 700`) | [`typography.md`](typography.md) |
| **`em`** | Typography | Italicized emphasis text (`fontStyle: italic`) | [`typography.md`](typography.md) |
| **`div`** | Layout | Generic layout container box | [`containers.md`](containers.md) |
| **`flex`** | Layout | Container with `display: flex` enabled by default | [`containers.md`](containers.md) |
| **`row`** | Layout | Container with `display: flex` and `flexDirection: row` | [`containers.md`](containers.md) |
| **`grid`** | Layout | Grid layout container (`display: grid`) | [`containers.md`](containers.md) |
| **`hr`** | Layout | Horizontal divider rule | [`containers.md`](containers.md) |
| **`ul`** | Layout | Unordered bulleted list container | [`containers.md`](containers.md) |
| **`ol`** | Layout | Ordered numbered list container | [`containers.md`](containers.md) |
| **`li`** | Layout | Individual list item (marker from the implicit list-item counter; `attrs.value` sets it) | [`containers.md`](containers.md#6-lists-ul-ol-li) |
| **`body`** | Sectioning | Scene-root role; semantic block container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`header`** | Sectioning | Semantic block landmark container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`footer`** | Sectioning | Semantic block landmark container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`main`** | Sectioning | Semantic block landmark container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`section`** | Sectioning | Semantic block container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`article`** | Sectioning | Semantic block container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`aside`** | Sectioning | Semantic block container | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`nav`** | Sectioning | Semantic block navigation landmark | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`hgroup`** | Sectioning | Semantic block heading group | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`search`** | Sectioning | Semantic block search landmark | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`address`** | Typography | Semantic block container, UA italic | [`typography.md`](typography.md) |
| **`blockquote`** | Block Text | Block quote, UA 40px inline margins when unset | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`figure`** | Block Text | Figure container, UA 40px inline margins when unset | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`figcaption`** | Block Text | Figure caption block | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`dl`** | Block Text | Description-list container for `dt`/`dd` | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`dt`** | Block Text | Description term block | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`dd`** | Block Text | Description details, UA 40px margin-inline-start when unset | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`pre`** | Typography | Preformatted text, UA monospace + preserved whitespace | [`typography.md`](typography.md) |
| **`menu`** | Layout | List container like `ul` (disc markers) | [`containers.md`](containers.md#6-lists-ul-ol-li) |
| **`a`** | Inline Text | Link text, UA link color + underline (`href` non-interactive in video) | [`typography.md`](typography.md) |
| **`abbr`** | Inline Text | Abbreviation, dotted underline when `attrs.title` present | [`typography.md`](typography.md) |
| **`b`** | Inline Text | Bold text (UA `fontWeight: 700`) | [`typography.md`](typography.md) |
| **`bdi`** | Inline Text | Bidi isolate controls in IFC runs | [`typography.md`](typography.md) |
| **`bdo`** | Inline Text | Bidi override (`attrs.dir` sets direction + override controls) | [`typography.md`](typography.md) |
| **`br`** | Inline Text | Hard line break in IFC runs; standalone occupies one empty line | [`typography.md`](typography.md) |
| **`cite`** | Inline Text | Citation, UA italic | [`typography.md`](typography.md) |
| **`code`** | Inline Text | Monospace code text (UA) | [`typography.md`](typography.md) |
| **`data`** | Inline Text | Machine-readable value text (`attrs.value`) | [`typography.md`](typography.md) |
| **`dfn`** | Inline Text | Defining term, UA italic | [`typography.md`](typography.md) |
| **`i`** | Inline Text | Italic text (UA) | [`typography.md`](typography.md) |
| **`kbd`** | Inline Text | Keyboard input, UA monospace | [`typography.md`](typography.md) |
| **`mark`** | Inline Text | Highlighted text, UA yellow background + black text | [`typography.md`](typography.md) |
| **`q`** | Inline Text | Quotation, quote marks added in IFC runs | [`typography.md`](typography.md) |
| **`s`** | Inline Text | Strikethrough text (UA) | [`typography.md`](typography.md) |
| **`samp`** | Inline Text | Sample output, UA monospace | [`typography.md`](typography.md) |
| **`small`** | Inline Text | Smaller text (UA `0.833em`) | [`typography.md`](typography.md) |
| **`sub`** | Inline Text | Subscript (UA `0.833em`, `-0.33em` baseline shift) | [`typography.md`](typography.md) |
| **`sup`** | Inline Text | Superscript (UA `0.833em`, `+0.33em` baseline shift) | [`typography.md`](typography.md) |
| **`time`** | Inline Text | Time text (`attrs.datetime`) | [`typography.md`](typography.md) |
| **`u`** | Inline Text | Underlined text (UA) | [`typography.md`](typography.md) |
| **`var`** | Inline Text | Variable, UA italic | [`typography.md`](typography.md) |
| **`wbr`** | Inline Text | Soft-break opportunity (U+200B) in IFC runs | [`typography.md`](typography.md) |
| **`del`** | Inline Text | Deleted text, UA strikethrough | [`typography.md`](typography.md) |
| **`ins`** | Inline Text | Inserted text, UA underline | [`typography.md`](typography.md) |
| **`label`** | Forms | Inline label text (`attrs.for` visual only) | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`button`** | Forms | Button with UA chrome when unstyled; `attrs.disabled` dims to 0.5 | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`fieldset`** | Forms | Grouped box, UA border/padding when unstyled | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`legend`** | Forms | First `fieldset` child straddling the top border cutout | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`form`** | Forms | Semantic block container for form chrome | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`meter`** | Forms | Skia gauge, band colors from `value`/`low`/`high`/`optimum` attrs | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`details`** | Interactive | Disclosure: closed shows `<summary>` only, `attrs.open` reveals children | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`summary`** | Interactive | Disclosure heading, triangle reflects parent `<details>` state | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`dialog`** | Interactive | Closed paints nothing; `attrs.open` paints the UA white modal box | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`input`** | Forms | Static mockup by `attrs.type` (text/password/checkbox/radio/range/color/buttons/hidden) | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`textarea`** | Forms | Static multi-line text mockup (`content`/`value`/`placeholder`, `rows`/`cols`) | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`select`** | Forms | Dropdown mockup showing the `selected` option plus chevron | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`option`** | Forms | Data carrier consumed by `<select>`, never painted standalone | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`optgroup`** | Forms | Option-grouping data carrier for `<select>`, never painted standalone | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`output`** | Forms | Inline result text from `content` else `attrs.value` | [`containers.md`](containers.md#10-html-semantic-tags--static-form-controls) |
| **`rich-code`** | Code | Syntax-highlighted code block with line morphing and diffs | *Code & Terminal Guide* |
| **`terminal`** | Code | Terminal emulator rendering asciicast `.cast` or command scripts | *Code & Terminal Guide* |
| **`table`** | Tables | Tabular data grid container | [`tables.md`](tables.md) |
| **`thead`** | Tables | Table header section | [`tables.md`](tables.md) |
| **`tbody`** | Tables | Table body row section | [`tables.md`](tables.md) |
| **`tfoot`** | Tables | Table footer summary section | [`tables.md`](tables.md) |
| **`caption`** | Tables | Table title caption | [`tables.md`](tables.md) |
| **`colgroup`**| Tables | Column group wrapper | [`tables.md`](tables.md) |
| **`col`** | Tables | Column configuration | [`tables.md`](tables.md) |
| **`tr`** | Tables | Table row container (must contain `th` or `td`) | [`tables.md`](tables.md) |
| **`th`** | Tables | Header cell (bold, centered by default) | [`tables.md`](tables.md) |
| **`td`** | Tables | Standard table data cell | [`tables.md`](tables.md) |

---

## 3. Node Validation & Diagnostics

The native J2V engine enforces strict structural schemas via `j2v validate`:

```bash
j2v validate project.json --json
```

- **RFC 6902 Pointer Paths**: Issues pinpoint exact node locations (e.g. `/scenes/0/nodes/2/attrs/src`).
- **Fuzzy Typo Suggestions**: Catches common misspelled tags (e.g. `'heding'` $\rightarrow$ `'h1'`, `'vedio'` $\rightarrow$ `'video'`).
- **Attribute Placement**: Catches attributes placed at the node root rather than inside `attrs` (e.g. `"src": "..."` at root triggers an actionable error).
- **Mutual Exclusivity**: Ensures elements do not declare both non-empty `content` and `children`.
