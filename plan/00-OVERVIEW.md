# J2V Native Rust Engine: Architectural Overview & System Design

## 1. Executive Summary

This plan outlines the architecture for **`j2v-rs`**, a native Rust implementation of the J2V (JSON-to-Video) engine.

J2V is designed to allow AI agents and developers to generate programmatic videos from declarative JSON (`project.json`). Its defining competitive advantages are:
1. **Narration-visual synchronization via relative time references** (`title@start + 0.3s`, `voice@end`, `until:next_node|2s`), allowing visuals to automatically reflow when speech pace or text changes.
2. **CSS/HTML-aligned declarative styling** (`display: flex`, `gap`, `borderRadius`, `padding`), allowing LLMs to produce reliable visual layouts without manual coordinate arithmetic.
3. **Compiler-free execution**, delivering a standalone, pre-compiled binary (`j2v`) that consumes JSON and outputs MP4 video directly.

Unlike [`fframes`](https://github.com/dmtrKovalenko/fframes) (which requires writing Rust code, SVG macros, and invoking `cargo build`), and unlike current J2V (which relies on headless Chrome via Puppeteer and WebCodecs), `j2v-rs` is a **pure standalone engine** pairing:
- **[`Taffy`](https://github.com/dioxusLabs/taffy)** for Flexbox and CSS Grid layout.
- **[`rust-skia`](https://github.com/rust-skia/rust-skia)** for GPU-accelerated 2D graphics, text shaping/layout (`SkParagraph`), SVG rendering, and Lottie vector animations (`Skottie`).
- **An asynchronous DAG topological time resolver** replicating J2V's relative narration and visual timing semantics.
- **In-memory FFmpeg encoding** for high-throughput MP4 export without browser processes or intermediate disk writes.

---

## 2. Key Insights from Precedent Systems

### 2.1 Takumi (`kane50613/takumi`)
Takumi proved that HTML/CSS layout and high-fidelity rendering can be decoupled from web browsers in Rust:
- **Modular crate separation:** `takumi-core` (styling and layout abstractions), `takumi-paint` (display list construction and rasterization), `takumi-raster` (pixel output).
- **Taffy as layout core:** Maps CSS properties directly to Taffy's style types (`FlexDirection`, `AlignItems`, `Gap`, `LengthPercentageAuto`).
- **Text measurement integration:** Uses font shapers (HarfBuzz via `harfrust` or `skrifa`) to provide intrinsic size measurement functions to Taffy before computing layout.
- **CSS parsing without a full browser:** Uses `cssparser` and typed property bags to parse CSS into zero-cost Rust data structures.

`j2v-rs` adopts Takumi's style-to-Taffy pipeline and text-measuring methodology, while introducing the temporal animation and DAG timeline resolution engine required for video.

### 2.2 fframes (`dmtrKovalenko/fframes`)
fframes demonstrated the raw performance ceiling of Skia + FFmpeg:
- GPU-accelerated Skia rendering on Vulkan (Linux/Windows) and Metal (macOS) achieves 150–300+ frames per second at 1080p60.
- Direct FFmpeg C-API linkage (`libavcodec`, `libavformat`) eliminates IPC and temporary file overhead.
- Diagnostics for agents: Contact sheets (`strip`), single frame previews (`frame`), timeline inspection (`inspect`).

However, `fframes` lacks a layout engine (forcing users to write manual SVG coordinates) and requires `cargo run`. `j2v-rs` incorporates fframes' rendering and diagnostic strengths while providing a declarative JSON interface and automatic Taffy layout.

---

## 3. High-Level Architecture

```
                               ┌─────────────────────────┐
                               │      project.json       │
                               └────────────┬────────────┘
                                            │
                                            ▼
                        ┌───────────────────────────────────────┐
                        │        j2v-parser & validator         │
                        │  - serde_json deserialization         │
                        │  - Theme & variable interpolation     │
                        └───────────────────┬───────────────────┘
                                            │
                                            ▼
                        ┌───────────────────────────────────────┐
                        │      j2v-timeline (DAG Engine)        │
                        │  - Parse TimeValues & until: refs     │
                        │  - Topological sort & cycle check     │
                        │  - Narration anchor & pace estimator  │
                        │  - Resolved start/end per node & anim │
                        └───────────────────┬───────────────────┘
                                            │
                                            ▼
                        ┌───────────────────────────────────────┐
                        │       Resolved Project State          │
                        │  (Immutable timeline of scenes/nodes) │
                        └───────────────────┬───────────────────┘
                                            │
       ┌────────────────────────────────────┴────────────────────────────────────┐
       ▼                                                                         ▼
┌───────────────┐                                                         ┌───────────────┐
│ Inspection /  │                                                         │ Video Render  │
│ Tooling Pass  │                                                         │ Pipeline      │
│ - duration    │                                                         │ (Frame Loop)  │
│ - inspect     │                                                         └───────┬───────┘
│ - strip       │                                                                 │
└───────────────┘                                                                 │
                                                                                  ▼
                                                            ┌───────────────────────────────────────────┐
                                                            │  Per-Frame Evaluation (Frame F @ Time t)  │
                                                            │                                           │
                                                            │  1. Active scene & node selection         │
                                                            │  2. Animation interpolation (t -> styles) │
                                                            │  3. Taffy layout tree build               │
                                                            │  4. Skia Paragraph intrinsic measurement  │
                                                            │  5. Taffy compute_layout() pass           │
                                                            │  6. Skia paint pass (DisplayList / Canvas)│
                                                            │     - Containers, borders, shadows        │
                                                            │     - Text paragraphs & glyphs            │
                                                            │     - SVG paths & vector shapes           │
                                                            │     - Images & Skottie Lottie frames      │
                                                            └─────────────────────┬─────────────────────┘
                                                                                  │
                                                                                  ▼
                                                            ┌───────────────────────────────────────────┐
                                                            │     Skia Surface (GPU Vulkan/Metal)       │
                                                            │     (RGBA8888 Pixel Buffer)               │
                                                            └─────────────────────┬─────────────────────┘
                                                                                  │
                                                                                  ▼
                                                            ┌───────────────────────────────────────────┐
                                                            │   FFmpeg Libav Video Encoder (H.264)      │
                                                            │   - In-memory AVFrame submission          │
                                                            │   - MP4 muxing to target file             │
                                                            └─────────────────────┬─────────────────────┘
                                                                                  │
                                                                                  ▼
                                                                        ┌───────────────────┐
                                                                        │    output.mp4     │
                                                                        └───────────────────┘
```

---

## 4. Workspace Crate Layout

The project will be organized as a modular Rust Cargo workspace:

```
crates/
├── j2v-types/          # Core AST, JSON schema, Serde types, Style definitions
├── j2v-timeline/       # TimeValue parser, DAG graph, Topological resolver, Narration anchors
├── j2v-layout/         # Taffy integration, style converter, text measurement bridge
├── j2v-render/         # Skia canvas painter, SkParagraph shaper, SVG, Skottie, GPU context
├── j2v-animation/      # Easing curves, presets (fadeIn, zoomIn, etc.), property interpolators, scene-cut math
├── j2v-encoder/        # FFmpeg bindings (libavcodec/libavformat), video frame encoder
└── j2v-cli/            # Standalone binary entrypoint (render, frame, strip, duration, inspect)
```

### Responsibility Matrix

| Crate | Core Responsibilities | Key Dependencies |
| :--- | :--- | :--- |
| **`j2v-types`** | Strong typing for project JSON, CSS property models, validation errors | `serde`, `serde_json`, `thiserror`, `smartstring` |
| **`j2v-timeline`** | Parsing time strings (`s`/`m`/`f`), reference expressions, DAG resolution, narration cues | `petgraph`, `regex`, `smallvec` |
| **`j2v-layout`** | Building Taffy trees, mapping styles to Taffy flex/grid, computing bounding boxes | `taffy` (v0.6+), `kurbo` |
| **`j2v-render`** | Skia surface creation (Vulkan/Metal/Raster), drawing nodes, font registration, SVG, Skottie | `skia-safe`, `image` |
| **`j2v-animation`**| Interpolation between style states, bezier easing, spring physics, preset macros, deterministic scene-cut layouts (slats, strokes, drops, slices) | `glam` or `mint` |
| **`j2v-encoder`**  | Receiving raw RGBA buffers, encoding H.264 video packets, muxing MP4 | `ffmpeg-next` (or `ffmpeg-sys-next`) |
| **`j2v-cli`**      | CLI arguments (`clap`), progress bars (`indicatif`), MCP agent interface | `clap`, `indicatif`, `tokio` |

---

## 5. Scope Boundaries (Current Target)

As requested, this plan intentionally bounds the scope to build an uncompromised, lightning-fast foundation:

### IN SCOPE (Phase 1–4):
1. **Full Narration & Visual Timing Sync:**
   - Anchor expressions (`title@start`, `narrator@end + 0.2s`, `badge@50%`).
   - Relative durations (`until:outro@start|2s`, `until:n1_p02`).
   - Multiple triggers (`triggerBy: ["phrase1@end", "phrase2@end"]`).
   - Narration pace & word-count automatic duration estimation (enabling visual sync without audio dependencies).
2. **Core Visual Nodes:**
   - `container` / `div`: Flexbox, Grid, background, borders, border-radius, shadows, padding, margin, opacity, transform.
   - `text` / `h1`..`h6` / `p` / `span`: Multiline text, font size, weight, line-height, letter-spacing, text-align, color, HarfBuzz shaping.
   - `img`: Image loading (PNG, JPEG, WebP), sizing, object-fit (`cover`, `contain`, `fill`).
   - `svg`: Vector graphics and raw SVG path rendering via Skia.
   - `shape`: Direct geometric primitives (rectangles, circles, lines).
   - `lottie` / `skottie`: JSON vector animations via Skia's native `Skottie` module.
3. **Animation Engine:**
   - Presets: `fadeIn`, `fadeOut`, `slideIn*`, `zoomIn`, `zoomOut`, `bounceIn`, etc.
   - Keyframe property animations: interpolating opacity, transforms (translate, scale, rotate), colors, widths/heights.
   - Easing functions: `linear`, `easeIn`, `easeOut`, `easeInOut`, `spring`.
4. **Scene Transitions (one cut, one effect):**
   - `scene.transition` governs the cut into that scene; project-level `outro` ends the video. Cut time is shared (overlap, clamped).
   - `cut`, `fade`, `dissolve`, `fadeToBlack`, slides, hard wipes, `diagonalWipe`, zooms, `blinds`, `pixelate`, `paintBrush`, `liquidStreaks/Drops`, `glitch`, `glitchReveal`, `pageTurn` — composited over reused scratch surfaces.
5. **Standalone Compilation & CLI Tooling:**
   - Commands: `render`, `frame`, `strip`, `duration`, `inspect`.
   - Single-file binary distribution for Linux (x86_64, aarch64), macOS (Apple Silicon, Intel), and Windows.

### EXCLUDED FOR NOW (Deferred to Subsequent Phases):
1. **Audio Mixing & Playback:** While narration **durations and timing anchors** are fully parsed and resolved, actual audio playback/mixing and audio waveform visualization are deferred.
2. **Extended Web-Specific Nodes:** `three` (WebGL 3D), `shiki` (magic-move code highlighting), `latex` (KaTeX), `mermaid` (flowcharts), `terminal` (xterm vt100). These remain part of the tiered Chrome fallback or future specialized plugins.

---

## 6. Document Roadmap in `rust-plan/`

The complete plan is broken down into modular, dedicated specifications:

1. **`01-TIMELINE-AND-NARRATION-SYNC.md`**: Grammar, DAG construction, topological resolution algorithm, cycle detection, and narrator timing synchronization.
2. **`02-DSL-SCHEMA-AND-AST.md`**: JSON data structures, Serde models, CSS style property representations, and variable resolution.
3. **`03-LAYOUT-ENGINE-TAFFY.md`**: Taffy node creation, CSS style mapping, intrinsic text measurement integration, and reflow mechanics.
4. **`04-SKIA-RENDERING-PIPELINE.md`**: Skia GPU context setup, raster fallback, `SkParagraph` shaping, SVG drawing, and Skottie animations.
5. **`05-ANIMATION-AND-INTERPOLATION.md`**: Mathematical interpolation, transform decomposition, easing functions, and animation presets.
6. **`06-CORE-VISUAL-NODES.md`**: Concrete specification and rendering implementation for all core visual node types.
7. **`07-VIDEO-ENCODING-AND-CLI.md`**: In-memory FFmpeg video encoding pipeline, CLI UX, agent diagnostics (`strip`/`frame`), and distribution.
8. **`08-MULTIPHASE-ROADMAP-AND-EVALUATION.md`**: Step-by-step implementation phases, verification benchmarks, and visual regression testing plan.
