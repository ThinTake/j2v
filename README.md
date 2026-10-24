# J2V Native (Rust + Google Skia)

High-performance native JSON-to-Video renderer implemented in pure Rust, eliminating the browser/Chromium dependency while supporting declarative JSON projects with familiar CSS properties and narration synchronization.

---

## 1. Architecture Overview

The native engine is structured into modular workspace crates:


| Crate               | Responsibility                                                                                                                                                                                                                                              |
| :------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`j2v-types`**     | Serde AST data model (`Project`, `Scene`, `Node`, `Style`), CSS camelCase deserializers, length/color parsers, variable substitution (`${var}`).                                                                                                            |
| **`j2v-timeline`**  | Nom-based grammar parser, topological DAG solver, cycle detection, narration word-count pace estimator, frame query engine (`get_frame_state`).                                                                                                             |
| **`j2v-animation`** | Cubic-bezier and spring easing curves, entrance/exit presets (`fadeIn`, `fadeInUp`, `slideIn`, `zoomIn`, `bounceIn`), CSS transform decomposition, Oklab color interpolation, scene-cut math (eased progress, deterministic procedural masks/slices/drops). |
| **`j2v-layout`**    | Style-to-Taffy converter, Flexbox/Grid computation, bounding box flattening into world coordinates.                                                                                                                                                         |
| **`j2v-render`**    | Google Skia surface context (`RenderContext`), SkParagraph HarfBuzz/ICU typography, inline styled text (`<b>`, `<i>`), typewriter effect, image decoder with `object-fit`, shapes, drop shadows, borders.                                                   |
| **`j2v-math`**      | Independent dynamic library extension (`cdylib`) providing Typst mathematical notation and formula rendering with bundled vector fonts.                                                                                                                     |
| **`j2v-3d`**        | Independent dynamic library extension (`cdylib`) providing hardware-accelerated 3D rendering, geometric primitives, glTF/GLB models, and timeline math animations via WGPU &amp; Kiss3d.                                                                    |
| **`j2v-encoder`**   | In-memory RGBA to PNG image encoder, contact-sheet filmstrip generator (`create_filmstrip`).                                                                                                                                                                |
| **`j2v-audio`**     | Symphonia decode-once cache, rubato single-resample to 48 kHz, equal-power-pan offline mixer (`audio` nodes, `video` audio, project `audio[]` tracks).                                                                                                      |
| **`j2v-cli`**       | Standalone unified CLI (`j2v`) with commands for timeline inspection, single-frame PNG rendering, filmstrip generation, and streaming MP4 video rendering.                                                                                                  |


---

## 2. CLI Tools &amp; Usage

The engine compiles to a single high-performance standalone executable: `j2v`.

```bash
j2v [COMMAND] [OPTIONS]
```

### Commands Overview


| Command        | Purpose                                              | Parity &amp; Capabilities                                                                          |
| :-------------- | :---------------------------------------------------- | :-------------------------------------------------------------------------------------------------- |
| **`validate`** | Full structural, semantic, and timeline diagnostic   | RFC 6902 JSON pointer paths, actionable fix suggestions, fuzzy typo matcher                        |
| **`patch`**    | RFC 6902 JSON Patch applicator                       | In-place or new file, `--dry-run`, stdin piping, automatic post-patch validation                   |
| **`frame`**    | Single frame snapshot extraction                     | Scene-relative time syntax (`hero@1.5s`), Lanczos3 scaling (`--width`), `png`/`jpeg`/`webp`        |
| **`strip`**    | Contact sheet / filmstrip generator                  | Distinct frame cards with crisp 1px borders &amp; timecode footer bars to prevent background bleed |
| **`render`**   | Stream-render complete MP4 or transparent WebM video | Direct in-memory pipe to FFmpeg, multithreaded rendering, sample-accurate audio mix                |
| **`duration`** | Instant video duration calculator                    | Resolves DAG, transitions, and audio duration in &lt; 1ms                                          |
| **`inspect`**  | Timeline DAG structure inspector                     | Dumps resolved scene timelines, node intervals, and transitions                                    |


---

### 1. `j2v validate` — Project JSON Validator

Validates a project JSON file against structural schemas, tag-specific rules, timeline references, and CSS property specifications. Returns clear terminal diagnostics with ANSI color hierarchy or structured JSON for automated agent loops.

```bash
# Terminal diagnostics (human-readable)
j2v validate project.json

# Machine-readable JSON output (ideal for LLM agents)
j2v validate project.json --json
```

**Key Capabilities:**

- **RFC 6902 JSON Pointers**: Every error and warning includes an exact RFC 6901/6902 pointer path (e.g. `/scenes/0/nodes/1/attrs/src` or `/scenes/1/nodes/2/style/x`).
- **Actionable Fix Suggestions**: Automatically diagnoses common mistakes and proposes concrete fixes:
  - Misplaced attributes (e.g. `src` at node root instead of inside `attrs`)
  - CSS positioning errors (e.g. `x`/`y` in styles instead of `left`/`top` with absolute positioning or `transform: translate(...)`)
  - Unsupported CSS units (flags `ch`, `ex`, `pt`, `pc`, `cm`, `mm`, `in` and suggests `px`, `%`, or a supported relative unit)
  - CSS transforms shorthand (flags transform objects like `{"x": 100}` and suggests unified string syntax `"translateX(100px)"`)
- **Fuzzy Typo Matching**: Levenshtein-distance matching suggests closest valid names for:
  - CSS properties (converts kebab-case like `font-size` to camelCase `fontSize`, or catches typos like `colr` -&gt; `color`)
  - Animation presets (e.g. `fadein` -&gt; `fadeIn`, `slideup` -&gt; `slideInUp`)
  - Easing functions (e.g. `easeInOut` -&gt; `ease-in-out`)
  - Node tags (e.g. `heding` -&gt; `h1`)
- **Semantic Validation**:
  - Mutual exclusivity of `content` and `children` on container nodes
  - Tag-specific constraints (`video` requires `attrs.src`, `qrcode` requires `content`, `table` requires `tr` rows)
  - Duplicate scene IDs and node IDs
  - Unresolvable relative timeline references (`triggerBy`, `until:<id>`)

---

### 2. `j2v patch` — RFC 6902 JSON Patch

Applies RFC 6902 JSON patch operations (`add`, `remove`, `replace`, `move`, `copy`, `test`) to an existing project file. Allows AI agents to make surgical modifications without rewriting massive multi-megabyte JSON files.

```bash
# Apply inline patch operations to project.json in-place
j2v patch project.json -p '[{"op": "replace", "path": "/meta/title", "value": "Updated Title"}]'

# Test patch application and validation without modifying file
j2v patch project.json -p '[{"op": "replace", "path": "/meta/fps", "value": 60}]' --dry-run

# Read patch operations from a file
j2v patch project.json patch.json -o modified_project.json

# Pipe patch operations via standard input
echo '[{"op": "add", "path": "/scenes/0/nodes/-", "value": {"tag": "h1", "content": "Hello"}}]' | j2v patch project.json -p -
```

**Options:**

- `-p, --patch <string>`: Inline RFC 6902 JSON patch array or `-` for stdin.
- `-o, --output <path>`: Write patched JSON to target file instead of modifying in-place.
- `--dry-run`: Performs patch application and post-patch validation in memory without touching disk.
- `--json`: Outputs JSON status (`{"success": true, "dryRun": true, "operationsApplied": N, "errors": [], "warnings": []}`).

---

### 3. `j2v frame` — Frame Extraction

Extracts a single frame from the video timeline and saves it as an image file or outputs metadata.

```bash
# Extract frame by global video time
j2v frame project.json -t 2.5s -o frame.png

# Extract frame relative to a specific scene
j2v frame project.json -t "scene_hero@1.0s" -o hero.png
j2v frame project.json -s scene_hero -t 1.0s -o hero.png
j2v frame project.json -t "scene_hero@50%" -o hero_mid.png
j2v frame project.json -t "scene_hero@end-0.5s" -o hero_tail.png

# Scale frame down for thumbnails (uses high-quality Lanczos3 filter)
j2v frame project.json -t 3.0s -w 640 -o thumb.webp --format webp

# Output JSON metadata with resolved frame information
j2v frame project.json -t "01:23.5" --json
```

**Time Selector Syntax:**

- Absolute seconds: `1.5s`, `2s`, `0.75`
- Milliseconds: `500ms`, `1500ms`
- Frame numbers: `f45`, `45f` (evaluated using project FPS)
- Timecodes: `00:05`, `01:23.45`, `01:02:03`
- Percentages: `25%`, `50%`, `100%`
- Anchors: `start`, `end`
- Scene-relative selectors: `<sceneId|index>@<time>` (e.g. `intro@1.5s`, `0@500ms`, `features@start+0.2s`, `outro@end-1s`, `features@50%`)

---

### 4. `j2v strip` — Filmstrip &amp; Contact Sheet Generator

Generates a visual contact sheet of sampled frames arranged in a clean grid. Solves the **identical background ambiguity problem** (where adjacent frames with matching backgrounds visually blend together) by rendering frames inside styled card containers with crisp borders and timecode metadata.

```bash
# Generate 8 evenly spaced frames in 4 columns
j2v strip project.json -n 8 -c 4 -o filmstrip.png

# Sample frames every 2 seconds
j2v strip project.json --every 2s -c 3 -o strip.png

# Explicit list of timestamps (supports scene selectors!)
j2v strip project.json --times "0.5s, intro@2s, features@50%, end-1s" -c 2 -o custom_strip.png

# Restrict sampling range to a single scene or interval
j2v strip project.json -s scene_features -n 6 -o features_strip.png
j2v strip project.json --from 2.0s --to 8.0s -n 6 -o range_strip.png

# Custom card styling and label mode
j2v strip project.json -n 6 --thumb-width 480 --label badge -o strip_badges.png
```

**Key Visual Features:**

- **Distinct Card Containers**: Renders on a modern dark matte canvas (`#0b0f19`) with customizable padding and spacing (`--gap`, `--pad`).
- **1px Crisp Outline Border**: Every frame boundary features a 1px border (`rgba(255, 255, 255, 0.22)`), ensuring consecutive frames with identical background colors never bleed into each other.
- **Metadata Labels (`--label footer | badge | none`)**:
  - `footer` (default): Elegant dark bottom bar displaying `#idx [scene] · sec.s` on the left and `timecode (fX)` on the right using bundled `Noto Sans Mono` font.
  - `badge`: Semi-transparent pill badge in the top-left corner.
  - `none`: Border-only mode without text.
- **Thumbnail Scaling**: Fast, high-quality image resizing via `--thumb-width` (default 360px).

---

### 5. `j2v render` — MP4 Video Renderer

Renders the complete project into a high-quality MP4 video with full audio synchronization.

```bash
# Standard MP4 render
j2v render project.json -o output.mp4

# Custom framerate and audio settings
j2v render project.json -o output.mp4 --fps 60 --audio-bitrate 320k

# Mute audio during render
j2v render project.json -o output.mp4 --no-audio

# Speed/quality trade-off: x264 preset and quality factor
j2v render project.json -o output.mp4 --preset veryfast --crf 20

# Limit the render workers (default: half of the logical CPUs)
j2v render project.json -o output.mp4 --threads 4

# Hardware video encoding (auto-probe with fallback, or explicit QSV/NVENC/AMF/VideoToolbox/VAAPI)
j2v render project.json -o output.mp4 --encoder auto
j2v render project.json -o output.mp4 --encoder nvenc --encoder-preset p5 --crf 18

# Optional hardware decoding for <video> sources (auto, d3d11va, vaapi, videotoolbox, cuda)
j2v render project.json -o output.mp4 --hwaccel auto

# Transparent WebM (VP9 + alpha channel)
j2v render project.json -o output.webm --alpha
```

Rendering is frame-parallel: every frame is rasterised on its own core
and handed to the encoder in timeline order. Set `J2V_PROFILE=1` to print
a per-stage timing breakdown (`threads`, `encoder`, `decode`, `raster`, `3d`, `readback`, `pipe`).
See [`BENCHMARK_OPTIMIZATION_TIER2.md`](BENCHMARK_OPTIMIZATION_TIER2.md).

#### Hardware Encoding & Decoding (`--encoder`, `--hwaccel`)

- **`--encoder`** (`software` default, `auto`, `qsv`, `nvenc`, `amf`, `videotoolbox`, `vaapi`; or `J2V_ENCODER` env var):
  - `software` uses CPU `libx264` and remains the default for deterministic quality and throughput.
  - `auto` probes hardware encoders with a real 2-frame test encode in platform-preferred order (`nvenc -> qsv -> amf` on Windows, `videotoolbox` on macOS, `nvenc -> vaapi -> qsv` on Linux) and falls back to `libx264` if none succeed.
  - Explicit hardware encoders (`qsv`, `nvenc`, `amf`, `videotoolbox`, `vaapi`) fail fast with a diagnostic message if the hardware encoder is unavailable.
  - `--crf` (0–51) and `--preset` are automatically mapped to each vendor's rate-control and preset parameters (`-global_quality` for QSV, `-cq` + `p1..p7` for NVENC, `-qp_i/-qp_p` + `speed/balanced/quality` for AMF, `-q:v` for VideoToolbox, `-qp` for VAAPI). Use `--encoder-preset` to override the vendor preset directly.
  - `--alpha` always uses software `libvpx-vp9` (`yuva420p`) because hardware VP9 encoders do not carry an alpha plane.
- **`--hwaccel`** (`none` default, `auto`, `d3d11va`, `vaapi`, `videotoolbox`, `cuda`; or `J2V_HWACCEL` env var):
  - Enables FFmpeg hardware decoding for `<video>` nodes and automatically falls back to software decoding if hardware initialization or frame extraction fails.
- **Precedence**: Explicit CLI/MCP arguments (`--encoder`, `--hwaccel`) always override environment variables (`J2V_ENCODER`, `J2V_HWACCEL`), which in turn override the defaults (`software` and `none`). Set `J2V_VAAPI_DEVICE` on Linux to override `/dev/dri/renderD128`.
- **FFmpeg Packaging & Build Requirements**:
  Hardware encoding and decoding rely on the external `ffmpeg` binary on `PATH`. Verify available capabilities with `ffmpeg -hide_banner -encoders` and `ffmpeg -hide_banner -hwaccels`:

  | Platform | Hardware Encode Features | Hardware Decode Features |
  | :--- | :--- | :--- |
  | **Windows** | `--enable-nvenc`, `--enable-qsv` (`libmfx`/`libvpl`), `--enable-amf` | `d3d11va` / `dxva2` (built-in), `--enable-cuda` |
  | **macOS** | `--enable-videotoolbox` | `--enable-videotoolbox` |
  | **Linux** | `--enable-nvenc`, `--enable-vaapi`, `--enable-qsv` | `--enable-vaapi`, `--enable-cuda` |

#### Transparent output (`--alpha`)

`--alpha` switches the pipeline to VP9 in a WebM container and carries a
full alpha channel, so the video composites over any background:

- The output **must** end in `.webm` (H.264/MP4 cannot carry alpha), and
the encoder is `libvpx-vp9` with `yuva420p`. `--crf` maps to VP9
constant quality; `--bitrate` overrides it. `--preset` is x264-only and
is ignored.
- Frames are converted to **YUVA 4:2:0** on the render workers: the colour
planes are byte-identical to the opaque path, plus a full-resolution
alpha plane. The default opaque render keeps its `yuv420p` path and
throughput.
- The project background must be transparent. Set `meta.background` to
`"transparent"` (a scene may also use `"background": "transparent"` or
`"none"`); otherwise the alpha channel is uniformly opaque and a warning
is printed.
- WebM cannot carry AAC, so the default audio codec switches from `aac`
to `libopus` for alpha renders. Pass `--audio-codec` to override.

The alpha plane is stored in WebM's `alpha_mode` side channel rather than
in the VP9 colour planes, so `ffprobe` reports `pix_fmt=yuv420p` with
`TAG:alpha_mode=1`. FFmpeg's native VP9 decoder ignores that plane; decode
with `-c:v libvpx-vp9` (or play it in a browser) when checking
transparency.

WebM alpha is a player feature, not something the file can force on every
app. Chrome, Edge, Firefox, and editors that support WebM alpha composite
it correctly. VLC, Windows Media Player, and most desktop players have no
transparent video surface: they ignore the alpha plane and show the colour
planes over black, which makes soft shadows and glows look like hard
bands. Use a browser or an NLE to preview an overlay; the file itself is
correct.

`j2v frame` and `j2v filmstrip` already preserve alpha in PNG/WebP output,
and now honour `"background": "transparent"` instead of painting black.

---

## 3. Core Features Implemented

- **Narration Synchronization:**
  - Relative start/end references (e.g. `speech@start + 0.2s`, `speech@end + 0.5s`, `voice@50%`).
  - Dynamic `until:target|minDur` expressions (e.g. `until:outro@start + 0.5s|2s`).
  - Speech duration estimation from word count at configurable reading pace (WPM).
  - Topological cycle detection preventing infinite dependency loops.
- **Taffy Flexbox Layout Bridge:**
  - Automatic intrinsic text measurement using HarfBuzz glyph shaping without browser reflow.
  - Full support for Flex direction (row, column), alignment, justification, gap, padding, and margin.
- **Skia Visual Painter:**
  - Box styling: background color, linear/radial gradients, border radius, borders, and soft drop shadows.
  - Typography: multiline text wrapping, custom fonts, weights, alignments, inline markup spans (`<b>`, `<i>`, `<br>`), and typewriter effect.
  - Image rendering: local and remote assets with `object-fit` (`contain`, `cover`, `fill`).
  - Shapes: circles, ovals, rectangles, lines, and SVG paths (`<path d="...">`).
- **QR Codes (`<qrcode>`):**
  - ISO/IEC 18004 encoding via the `qrcode-generator` crate (matrix only, pulled in with `default-features = false, features = ["qr"]` so it adds **zero** transitive dependencies).
  - Every visual detail is drawn by j2v with Skia primitives — no SVG string, no per-frame parse: 6 body-module shapes (`square`, `rounded`, `dots`, `extra-rounded`, `classy`, `classy-rounded`), 4 finder-ring shapes and 4 finder-dot shapes (`cornersSquareType` / `cornersDotType`), independent `dotsColor` / `cornersColor` / `backgroundColor` (omit or use `transparent` for none), and a `margin` quiet zone of 0–16 modules.
  - `logo` overlays a centred image (relative path, URL, or `data:` URI) with a contrast backdrop; `logoSize` 0.05–0.5 and `logoMargin` 0–0.2 control it. Because a logo destroys recoverable modules, setting `logo` silently raises `errorCorrection` to `H` when the level is `L`, `M` or unset.
  - `errorCorrection` accepts `L` / `M` / `Q` / `H` (default `M`). Encoded symbols are memoized in a `QrMatrixCache` keyed by payload + level, so repeated frames cost nothing.
  - Symbol output is byte-for-byte parity with the TypeScript `<qrcode>` node. See `examples/qrcode-node-demo.json` (6 scenes, 47 codes, every option labeled on screen) — regenerate with `python3 examples/generate_qrcode_demo.py`.
- **High-Performance In-Memory Pipeline:**
  - Zero-intermediate-disk-IO MP4 rendering by piping frames directly into FFmpeg stdin.
  - Frame-parallel rasterisation: frames are independent functions of their timestamp, so they render on several cores and are re-ordered for the encoder.
  - Planar YUV 4:2:0 hand-off: the colour conversion happens on the render workers, so FFmpeg's single input thread only encodes. `--alpha` uses YUVA 4:2:0 (the same colour planes plus an alpha plane) for VP9/WebM.
  - Pre-shaded background cache, memoised scene layouts, shaped paragraphs and cached drop-shadow blurs.
  - Sub-millisecond timeline DAG evaluation.
- **Scene Transitions (one cut, one effect):**
  - `scene.transition = {"preset", "duration", "easing"?, params?}` governs the cut from the previous scene into this one (first scene arrives from the project background); optional project-level `outro` fades the video end into the background. Cut time is shared (overlap), clamped to half of the shorter adjacent scene; `cut` is a hard cut with no overlap.
  - Basics: `cut`, `fade`, `dissolve`, `fadeToBlack`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `zoomIn`, `zoomOut`.
  - Wipe family: `diagonalWipe` (`angle` deg, `feather` 0..1 soft edge).
  - `blinds` (`count` slats, `direction: horizontal|vertical`, staggered).
  - `pixelate` (block-mosaic dissolve), `paintBrush` (procedural brush-stroke reveal, `count` strokes), `liquidStreaks` (`intensity`), `liquidDrops` (`count`).
  - `glitch` (RGB-split slice displacement, ends with a punch), `glitchReveal` (resolves clean), `pageTurn` (2D corner curl with shadow + backface).
  - During a cut both scenes render to reused scratch surfaces and composite once; steady-state frames keep the direct-draw fast path. All procedural noise is seeded (`seed` param, default hashes the scene id) so renders are reproducible. See `examples/transition-showcase.json` (all presets) and `examples/transition-demo.json` + `examples/assets/transition-demo.mp4` (45s demo covering every preset and option, labeled on screen).
- **Lossless-until-encode Audio:**
  - `audio` nodes + `video` audio streams + project-level `audio[]` tracks, each with `start`, `duration`, `volume`, `loop`, `offset`, `pan`, `muted` (`playbackRate` on nodes).
  - Symphonia decode-once (WAV/MP3/AAC/OGG/FLAC/ALAC), single rubato FFT resample to 48 kHz, `f32` mix bus with equal-power panning, one final AAC encode (`-b:a 320k` default, `-c:v copy` so video is untouched by the audio mux).
- **Mathematical Notation (`<math>` / `<typst>`):**
  - Powered by [Typst](https://github.com/typst/typst) and rendered into native Skia vector paths with embedded New Computer Modern Math fonts.
  - Packaged as an independent dynamic extension (`libj2v_math.so` / `j2v_math.dll` / `libj2v_math.dylib`) loaded at runtime via `libloading` on demand. The core `j2v` binary has **zero** static or dynamic link-time dependencies on Typst.
  - Supports scaling modes (`attrs.fit`: `"contain"`, `"cover"`, `"fill"`, `"none"`), CSS styling (`color`, `fontSize`, `backgroundColor`, `borderRadius`, `padding`, `border`), and intrinsic Taffy layout measurements.
  - Resilient fallback: renders a stylized card if the dynamic extension is not installed or if an equation contains syntax errors.
  - See [`docs/typst-node.md`](docs/typst-node.md) and [`examples/typst-math-demo.json`](examples/typst-math-demo.json).
- **3D Animation &amp; Models (`<3d>`):**
  - Hardware-accelerated offscreen 3D rendering pipeline powered by WGPU and Kiss3d.
  - Packaged as an independent dynamic extension (`libj2v_3d.so` / `j2v_3d.dll` / `libj2v_3d.dylib`) loaded at runtime on demand. The core `j2v` binary has **zero** static or dynamic link-time dependencies on Kiss3d or WGPU.
  - **True Alpha Transparency**: Headless offscreen render targets preserve alpha channels, seamlessly blending 3D objects over Skia 2D gradient backdrops, frosted glassmorphism cards, and text layers.
  - **Procedural Timeline Math Animations**: Evaluates dynamic mathematical expressions in rotation and position (`sin(time * N)`, `cos(time * N)`, `time * 60`) per frame.
  - **Declarative Primitives &amp; glTF/GLB Models**: Supports cubes, spheres, cylinders, cones, custom triangle meshes, and external `.glb`/`.gltf` model files with skeletal animation timeline synchronization.
  - Resilient fallback: renders an isometric 3D wireframe preview card if the extension is missing or unaccelerated.
  - See [`docs/3d-node.md`](docs/3d-node.md) and [`examples/3d-demo.json`](examples/3d-demo.json).
- **Deterministic 2D Particles (`<particles>`):**
  - Pure Mulberry32 PRNG mathematical simulation strictly mirroring the JavaScript engine for 100% frame-scrubbing repeatability.
  - 5 built-in presets (`confetti`, `sparkles`, `snow`, `embers`, `bubbles`), burst &amp; continuous emission, directional physics (angle, spread, gravity, wind, sway), and custom shapes (`rect`, `circle`).
  - See [`docs/particles-node.md`](docs/particles-node.md) and [`examples/particles-demo.json`](examples/particles-demo.json).
- **Interactive Terminal Emulator (`<terminal>`):**
  - Simulated human typing workflows, asciicast `.cast` replay streams, macOS window chrome with traffic light controls, bundled `Noto Sans Mono` variable typography, and full 16/256/24-bit Truecolor ANSI formatting.
  - See [`docs/terminal-node.md`](docs/terminal-node.md) and [`examples/terminal-demo.json`](examples/terminal-demo.json).
- **HTML Vocabulary &amp; Block Semantics:**
  - **Tables (`<table>`)**: Full HTML table model support (`thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, `caption`, `colgroup`, `col`) with auto/fixed column sizing, cell spanning (`colspan`, `rowspan`), borders, and padding. Note: `<col span="...">` is inert in the native engine; column spanning should be specified via `colspan` on cell elements (`<th>` / `<td>`).
  - **Horizontal Dividers (`<hr>`)**: Paints a full-width divider bar according to border and background styling.
  - **Lists (`<ul>`, `<ol>`, `<li>`)**: Render as vertical block containers. Automatic bullets and numbering are omitted in the offline renderer; apply custom indentation or explicit prefix text if markers are desired.
  - **Emphasis Blocks (`<strong>`, `<em>`)**: Render as block text containers without automatic font weight/style overrides (specify `style.fontWeight: 700` or `style.fontStyle: "italic"` on the block, or use inline markup spans `<strong>...</strong>` / `<em>...</em>` inside text content).
  - **Implement-on-Demand Tags**: Tags outside the supported 54-tag vocabulary (such as `pre`, `blockquote`, `figure`, `figcaption`, `section`, `br`, `void`) intentionally emit validation warnings as part of the deliberate implement-on-demand backlog.

### Documentation Guides Directory (`docs/`)

Comprehensive guides, API specifications, and code samples are available for all engine nodes:


| Node Family                     | Tags                                                                               | Documentation Guide                                                                                                                                                                                |
| :------------------------------- | :---------------------------------------------------------------------------------- | :-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Typography**                  | `h1`–`h6`, `p`, `span`, `text`, `strong`, `em`                                     | [`docs/text-node.md`](docs/text-node.md)                                                                                                                                                           |
| **Containers &amp; Layout**     | `div`, `flex`, `row`, `grid`, `hr`, `ul`, `ol`, `li`                               | [`docs/layout-containers.md`](docs/layout-containers.md)                                                                                                                                           |
| **Tables**                      | `table`, `thead`, `tbody`, `tfoot`, `caption`, `colgroup`, `col`, `tr`, `th`, `td` | [`docs/table-node.md`](docs/table-node.md)                                                                                                                                                         |
| **Code &amp; CLI**              | `rich-code`, `terminal`                                                            | [`docs/rich-code-node.md`](docs/rich-code-node.md), [`docs/terminal-node.md`](docs/terminal-node.md)                                                                                               |
| **Data &amp; Metrics**          | `chart`, `kpi`, `counter`, `progress`, `ticker`                                    | [`docs/chart-node.md`](docs/chart-node.md), [`docs/counter-node.md`](docs/counter-node.md), [`docs/progress-node.md`](docs/progress-node.md), [`docs/ticker-node.md`](docs/ticker-node.md)         |
| **Vector &amp; Graphics**       | `qrcode`, `svg`, `shape`, `lottie`, `particles`                                    | [`docs/qrcode-node.md`](docs/qrcode-node.md), [`docs/svg-shape-node.md`](docs/svg-shape-node.md), [`docs/lottie-node.md`](docs/lottie-node.md), [`docs/particles-node.md`](docs/particles-node.md) |
| **Math &amp; 3D**               | `math`, `typst`, `3d`                                                              | [`docs/typst-node.md`](docs/typst-node.md), [`docs/3d-node.md`](docs/3d-node.md)                                                                                                                   |
| **Media &amp; Audio**           | `img`, `video`, `audio`, `waveform`, `captions`, `narrator`                        | [`docs/media-nodes.md`](docs/media-nodes.md), [`docs/waveform-node.md`](docs/waveform-node.md), [`docs/captions-node.md`](docs/captions-node.md), [`docs/narrator-node.md`](docs/narrator-node.md) |
| **Interactive &amp; FX**        | `camera`, `cursor`, `callout`, `compare`                                           | [`docs/camera-node.md`](docs/camera-node.md), [`docs/cursor-node.md`](docs/cursor-node.md), [`docs/callout-node.md`](docs/callout-node.md), [`docs/compare-node.md`](docs/compare-node.md)         |
| **Scene Transitions**           | —                                                                                  | [`docs/scene-transitions.md`](docs/scene-transitions.md)                                                                                                                                           |
| **Styling &amp; CSS Reference** | `style` block (all 132 CSS properties)                                             | [`docs/css-styles-reference.md`](docs/css-styles-reference.md)                                                                                                                                     |
| **Node Templates &amp; Plugins** | reusable `<ui-card>`-style components, slots, Rhai scripting, `onFrame` pre-baking | [`docs/node-templates.md`](docs/node-templates.md)                                                                                                                                                 |


---

## 4. Building from Source

### Prerequisites


| Platform                  | C/C++ Compiler &amp; Build Tools                                            | Graphics &amp; System Dependencies                      | Media Encoder                           |
| :------------------------- | :--------------------------------------------------------------------------- | :------------------------------------------------------- | :--------------------------------------- |
| **Linux** (Debian/Ubuntu) | `build-essential`, `clang`, `pkg-config`, `python3`                         | `libfontconfig1-dev`, `libssl-dev`, `libgl1-mesa-dev`   | `ffmpeg` (`sudo apt install ffmpeg`)    |
| **Linux** (Fedora/RHEL)   | `gcc`, `gcc-c++`, `clang`, `pkg-config`, `python3`                          | `fontconfig-devel`, `openssl-devel`, `mesa-libGL-devel` | `ffmpeg` (`sudo dnf install ffmpeg`)    |
| **Linux** (Arch)          | `base-devel`, `clang`, `pkg-config`, `python3`                              | `fontconfig`, `mesa`                                    | `ffmpeg` (`sudo pacman -S ffmpeg`)      |
| **macOS**                 | Xcode Command Line Tools (`xcode-select --install`), `python3`              | Native Metal / OpenGL / CoreText                        | `ffmpeg` (`brew install ffmpeg`)        |
| **Windows**               | Visual Studio 2022 (*Desktop C++* workload), LLVM/Clang, Ninja, Python 3.12 | Windows 10/11 SDK, Long Paths enabled                   | `ffmpeg` (`winget install Gyan.FFmpeg`) |


Ensure the **Rust toolchain** (1.75+ or latest stable) is installed via [rustup.rs](https://rustup.rs/):

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

#### Windows Setup (Building with Skottie)

Because upstream `rust-skia` does not distribute prebuilt binaries with the **Skottie** (Lottie animation) module for Windows, Skia compiles from source automatically.

1. **Install Build Tools**:
Run in PowerShell or Command Prompt:
   ```powershell
     winget install LLVM.LLVM
     winget install Ninja-build.Ninja
     winget install Python.Python.3.12
     winget install Git.Git
     winget install Gyan.FFmpeg
   ```

     *Also ensure [Visual Studio 2022](https://visualstudio.microsoft.com/) is installed with the **Desktop development with C++** workload and Windows 10/11 SDK.*
2. **Enable Long Paths** (prevents `MAX_PATH` 260-character errors during compilation):
Run once in PowerShell as **Administrator**:
   ```powershell
     Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem" -Name "LongPathsEnabled" -Value 1
   ```

     *(Alternatively, if running without Admin privileges, set `$env:CARGO_TARGET_DIR = "$env:TEMP\cargo-target"` in your terminal before building).*  
    *OR* :
   ```powershell
   # Shorten Cargo's registry/cache path
   $env:CARGO_HOME = "C:\cargo_home"
   
   # Shorten the build output path
   $env:CARGO_TARGET_DIR = "C:\t"
   ```
3. **Build**:
Open a **fresh terminal** (so all newly installed tools are present in your `PATH`) and run:
   ```powershell
     cargo build -p j2v-cli
   ```

### Build Commands

```bash
# Clone and enter the rust directory
cd rust

# 1. Build the core j2v CLI (standalone, decoupled from Typst & 3D)
cargo build -p j2v-cli                  # Debug build
cargo build --release -p j2v-cli        # Release build (target/release/j2v)

# 2. Build the optional dynamic math extension (Typst + NewCMMath font)
cargo build -p j2v-math                 # Debug cdylib
cargo build --release -p j2v-math       # Release cdylib (target/release/libj2v_math.so)

# 3. Build the optional dynamic 3D animation extension (WGPU + Kiss3d)
cargo build -p j2v-3d                   # Debug cdylib
cargo build --release -p j2v-3d         # Release cdylib (target/release/libj2v_3d.so)
```

The resulting binaries are generated at:

- **Core CLI**:
  - Linux / macOS: `target/release/j2v`
  - Windows: `target/release/j2v.exe`
- **Dynamic Math Extension (`cdylib`)**:
  - Linux: `target/release/libj2v_math.so`
  - macOS: `target/release/libj2v_math.dylib`
  - Windows: `target/release/j2v_math.dll`
- **Dynamic 3D Animation Extension (`cdylib`)**:
  - Linux: `target/release/libj2v_3d.so`
  - macOS: `target/release/libj2v_3d.dylib`
  - Windows: `target/release/j2v_3d.dll`

### Dynamic Extension Discovery

When encountering extension nodes (`<math>`, `<typst>`, `<3d>`), `j2v` searches for the respective dynamic library at runtime in the following locations:

1. Environment variables (`J2V_MATH_PLUGIN`, `J2V_3D_PLUGIN`) for explicit override paths.
2. Directly next to the `j2v` executable (`<exe_dir>/libj2v_math.so`, `<exe_dir>/libj2v_3d.so`).
3. An `extensions/` or `plugins/` directory next to the executable (`<exe_dir>/extensions/`).
4. Working directory or build target folders (`./target/release/`, `./target/debug/`).

If an extension is not found, `j2v` renders a styled fallback card without crashing or aborting the video render.

---

## 5. Packaging &amp; Distribution Guide

### Distribution Package Anatomy

To ensure 100% rendering fidelity (text, code, CJK, symbols, math, and emoji) across clean systems without requiring users or OSes to preinstall dependencies, the distribution package bundles fonts and optional extensions:

```
j2v-<version>-<platform>-<arch>/
├── j2v                      # Executable (or j2v.exe on Windows)
├── extensions/              # Optional Dynamic Extensions
│   ├── libj2v_math.so       # Typst Math Extension (or .dll / .dylib)
│   └── libj2v_3d.so         # 3D Animation Extension (or .dll / .dylib)
├── assets/
│   └── fonts/               # Bundled Variable & Fallback Fonts (~85 MB)
│       ├── Google_Sans/     # UI & Text typography (Variable: GRAD,opsz,wght)
│       ├── Noto_Sans_Mono/  # Code & monospace typography (Variable: wdth,wght)

│       ├── Noto_Sans_JP/    # Japanese CJK fallback
│       ├── Noto_Sans_KR/    # Korean CJK fallback
│       ├── Noto_Sans_SC/    # Simplified Chinese CJK fallback
│       ├── Noto_Sans_TC/    # Traditional Chinese CJK fallback
│       ├── Noto_Sans_Symbols/   # Technical & math symbols
│       ├── Noto_Sans_Symbols_2/ # Miscellaneous pictographs & arrows
│       └── Noto_Color_Emoji/    # Full color emoji glyphs
├── README.md                # Usage & quickstart documentation
└── LICENSE                  # MIT & font OFL licenses
```

> **Zero-Copy Memory-Mapped Font Loading**:
> Font files are loaded via Skia's zero-copy memory mapping (`mmap`). Only the glyph tables actively used by the project are mapped into physical RAM (e.g. standard Latin videos consume &lt; 15 MB RAM for fonts; CJK and Emoji tables are paged on demand).
>
> **Asset Resolution Priority**:
> The `j2v` binary automatically discovers its fonts at runtime via:
>
> 1. Environment variables: `J2V_FONTS_DIR` or `J2V_ASSETS_DIR`
> 2. Relative to executable: `<exe_dir>/assets/fonts` or `<exe_dir>/fonts`
> 3. Standard user data directory:
>    - Linux/macOS: `~/.local/share/j2v/fonts` (or `$XDG_DATA_HOME/j2v/fonts`)
>    - Windows: `%APPDATA%\j2v\fonts` or `%LOCALAPPDATA%\j2v\fonts`

---

### Platform-Specific Packaging Instructions

#### 1. Linux (`x86_64` &amp; `aarch64`)

```bash
# 1. Build optimized release binaries
cargo build --release -p j2v-cli
cargo build --release -p j2v-math

# 2. Strip debug symbols (reduces binary size significantly)
strip target/release/j2v
strip target/release/libj2v_math.so

# 3. Assemble distribution folder
PKG_NAME="j2v-v0.1.0-linux-x86_64"
mkdir -p dist/${PKG_NAME}/assets dist/${PKG_NAME}/extensions

cp target/release/j2v dist/${PKG_NAME}/
cp target/release/libj2v_math.so dist/${PKG_NAME}/extensions/
cp -r assets/fonts dist/${PKG_NAME}/assets/
cp README.md dist/${PKG_NAME}/

# 4. Create tarball (.tar.gz)
tar -czvf dist/${PKG_NAME}.tar.gz -C dist ${PKG_NAME}
```

*For ARM64 Linux (e.g. AWS Graviton, Raspberry Pi 4/5):*

```bash
rustup target add aarch64-unknown-linux-gnu
cargo build --release -p j2v-cli -p j2v-math --target aarch64-unknown-linux-gnu
```

---

#### 2. macOS (Apple Silicon, Intel &amp; Universal Binary)

On macOS, you can build native slices for Apple Silicon (`aarch64-apple-darwin`) and Intel (`x86_64-apple-darwin`), or package a single **Universal Binary** (`fat` binary) that runs natively on all Macs.

```bash
# 1. Add targets
rustup target add aarch64-apple-darwin x86_64-apple-darwin

# 2. Build both architectures
cargo build --release -p j2v-cli -p j2v-math --target aarch64-apple-darwin
cargo build --release -p j2v-cli -p j2v-math --target x86_64-apple-darwin

# 3. Create Universal Binaries using lipo
mkdir -p dist/universal/extensions
lipo -create -output dist/universal/j2v \
  target/aarch64-apple-darwin/release/j2v \
  target/x86_64-apple-darwin/release/j2v

lipo -create -output dist/universal/extensions/libj2v_math.dylib \
  target/aarch64-apple-darwin/release/libj2v_math.dylib \
  target/x86_64-apple-darwin/release/libj2v_math.dylib

# Verify architectures
lipo -info dist/universal/j2v
# Output: Architectures in the fat file: dist/universal/j2v are: x86_64 arm64

# 4. Strip symbols
strip dist/universal/j2v
strip dist/universal/extensions/libj2v_math.dylib

# 5. Ad-hoc codesign (or use your Apple Developer ID)
codesign --force --options runtime --sign - dist/universal/j2v
codesign --force --options runtime --sign - dist/universal/extensions/libj2v_math.dylib

# 6. Assemble package
PKG_NAME="j2v-v0.1.0-macos-universal"
mkdir -p dist/${PKG_NAME}/assets dist/${PKG_NAME}/extensions
cp dist/universal/j2v dist/${PKG_NAME}/
cp dist/universal/extensions/libj2v_math.dylib dist/${PKG_NAME}/extensions/
cp -r assets/fonts dist/${PKG_NAME}/assets/
cp README.md dist/${PKG_NAME}/

# 7. Create distribution archive
tar -czvf dist/${PKG_NAME}.tar.gz -C dist ${PKG_NAME}
# or: zip -r dist/${PKG_NAME}.zip dist/${PKG_NAME}
```

---

#### 3. Windows (`x86_64-pc-windows-msvc`)

In PowerShell (Visual Studio Developer Command Prompt or standard PowerShell with MSVC tools):

```powershell
# 1. Build optimized release binary and math extension
cargo build --release -p j2v-cli -p j2v-math

# 2. Assemble distribution folder
$PKG_NAME = "j2v-v0.1.0-windows-x64"
New-Item -ItemType Directory -Path "dist\$PKG_NAME\assets" -Force
New-Item -ItemType Directory -Path "dist\$PKG_NAME\extensions" -Force

Copy-Item "target\release\j2v.exe" "dist\$PKG_NAME\"
Copy-Item "target\release\j2v_math.dll" "dist\$PKG_NAME\extensions\"
Copy-Item -Recurse "assets\fonts" "dist\$PKG_NAME\assets\"
Copy-Item "README.md" "dist\$PKG_NAME\"

# 3. (Optional) Bundle static FFmpeg executable alongside j2v.exe
# If providing a fully self-contained zero-install bundle:
# Copy-Item "path\to\ffmpeg.exe" "dist\$PKG_NAME\"

# 4. Create ZIP archive
Compress-Archive -Path "dist\$PKG_NAME\*" -DestinationPath "dist\$PKG_NAME.zip" -Force
```

---

### Release Optimization Profile (`Cargo.toml`)

To achieve optimal runtime throughput and minimal binary footprint, add a dedicated release profile to [`Cargo.toml`](Cargo.toml):

```toml
[profile.release]
opt-level = 3        # Maximum optimizations
lto = "thin"         # Link-Time Optimization across workspace crates
codegen-units = 1    # Maximize compiler optimization opportunities
panic = "abort"      # Eliminate panic unwinding tables for smaller binary size
strip = true         # Automatically strip symbols from binary output
```

With this profile:

- Compilation performs inter-procedural dead-code elimination.
- Stripped executable size drops to **~18–24 MB**.

---

### Automated Multi-Platform CI / Release Matrix (GitHub Actions)

Example `.github/workflows/release.yml` workflow for cross-compiling and producing release assets for all 3 operating systems:

```yaml
name: Release Builds

on:
  push:
    tags:
      - 'v*'

jobs:
  build:
    strategy:
      matrix:
        include:
          - os: ubuntu-latest
            target: x86_64-unknown-linux-gnu
            artifact_name: j2v-linux-x86_64
            archive_ext: tar.gz
            exe: j2v
            ext: libj2v_math.so
          - os: macos-latest
            target: aarch64-apple-darwin
            artifact_name: j2v-macos-arm64
            archive_ext: tar.gz
            exe: j2v
            ext: libj2v_math.dylib
          - os: windows-latest
            target: x86_64-pc-windows-msvc
            artifact_name: j2v-windows-x64
            archive_ext: zip
            exe: j2v.exe
            ext: j2v_math.dll

    runs-on: ${{ matrix.os }}

    steps:
      - uses: actions/checkout@v4

      - name: Install Rust
        uses: dtolnay/rust-toolchain@stable
        with:
          targets: ${{ matrix.target }}

      - name: Install Linux Dependencies
        if: runner.os == 'Linux'
        run: sudo apt-get update && sudo apt-get install -y libfontconfig1-dev ffmpeg

      - name: Build Release Binary & Math Extension
        run: cargo build --release -p j2v-cli -p j2v-math --target ${{ matrix.target }}
        working-directory: rust

      - name: Package Distribution
        shell: bash
        run: |
          cd rust
          DIR_NAME="${{ matrix.artifact_name }}-${{ github.ref_name }}"
          mkdir -p "dist/${DIR_NAME}/assets" "dist/${DIR_NAME}/extensions"
          cp "target/${{ matrix.target }}/release/${{ matrix.exe }}" "dist/${DIR_NAME}/"
          cp "target/${{ matrix.target }}/release/${{ matrix.ext }}" "dist/${DIR_NAME}/extensions/"
          cp -r assets/fonts "dist/${DIR_NAME}/assets/"
          cp README.md "dist/${DIR_NAME}/"
          
          if [ "${{ runner.os }}" = "Windows" ]; then
            7z a "dist/${DIR_NAME}.zip" "./dist/${DIR_NAME}/*"
          else
            strip "dist/${DIR_NAME}/${{ matrix.exe }}" || true
            strip "dist/${DIR_NAME}/extensions/${{ matrix.ext }}" || true
            tar -czvf "dist/${DIR_NAME}.tar.gz" -C dist "${DIR_NAME}"
          fi

      - name: Upload Artifacts
        uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.artifact_name }}
          path: dist/*.${{ matrix.archive_ext }}
```

