# Feasibility Study & Implementation Plan: Native Rust + Skia Engine for J2V

## Goal Description

Evaluate whether J2V (JSON-to-Video) can and should be implemented in **Rust using Google Skia**, inspired by projects like [`fframes`](https://github.com/dmtrKovalenko/fframes), while eliminating the need for users or AI coding agents to write Rust code or install a Rust compiler. The target is a **pre-compiled standalone binary** that accepts a standard `project.json` and renders high-quality MP4 video at GPU speed, while preserving the HTML/CSS naming conventions that LLMs excel at.

---

## Executive Verdict: Is it a Good Idea?

> [!IMPORTANT]
> **Summary Verdict:**
> - **A 100% replacement of Chrome with pure Skia from scratch is a TRAP (The "Browser Engine Pitfall").** If you try to fully replicate HTML, CSS cascade, DOM flow, and browser ecosystem plugins (`three.js`, `katex`, `shiki`, `mermaid`), you will spend years re-implementing Chromium poorly, while breaking LLM visual quality.
> - **A precompiled Rust + Skia engine for the core 80% motion-graphics subset is an OUTSTANDING IDEA.** By adopting **Taffy** (Flexbox/Grid in Rust) + **Skia Paragraph** (text shaping) + **FFmpeg libav** (hardware video encoding), you can produce a single 35MB standalone CLI that renders standard text, motion, image, and SVG scenes **10x–20x faster than headless Chrome** with **<20ms startup time** and zero compiler dependencies.
> - **The winning architecture is a Tiered Hybrid:** The JSON DSL stays uniform with CSS/HTML properties. Pure motion graphics render on the instant Rust/Skia binary; advanced web-native nodes (Three.js 3D, full KaTeX, Shiki magic-move) seamlessly use Chrome or pre-render pipelines.

---

## Deep Comparison: J2V (Chrome) vs. fframes (Rust/Skia) vs. Proposed J2V-Native

| Feature | Current J2V (`@j2v/core` + Chrome) | `fframes` (Rust + Skia + SVG) | Proposed `j2v-native` (Rust + Skia Binary) |
| :--- | :--- | :--- | :--- |
| **Input Format** | Declarative JSON (`project.json`) | **Rust Source Code** (`svgr!` macros) | **Declarative JSON** (`project.json`) |
| **Authoring Toolchain** | Zero compiler needed (Node/Bun/CLI) | **Requires Cargo, Rust toolchain, libclang** | **Single precompiled binary** (zero toolchain) |
| **LLM Familiarity** | **Highest (10/10)** — Standard CSS/HTML | **Low (4/10)** — Verbose Rust structs + raw SVG math | **High (9/10)** — Familiar CSS camelCase styles |
| **Layout Model** | Full CSS Box Model (Flexbox, Grid, Flow) | **No layout engine** (Manual SVG coordinates `x`, `y`) | **Taffy Engine** (Flexbox & CSS Grid in pure Rust) |
| **Text Handling** | Native browser text flow & word-wrap | SVG `<text>` (no auto-wrap, manual line breaking) | **Skia Paragraph** (HarfBuzz shaping, auto-wrap) |
| **Rich Plugins** | Three.js, Shiki, KaTeX, Mermaid, Terminal | Shaders (SkSL), custom SVG | Syntect (code), resvg (SVG), Typst (math) |
| **Render Engine** | Headless Chrome (Canvas + WebCodecs) | Skia GPU (Metal / Vulkan) or tiny-skia | Skia GPU (Vulkan / Metal) + CPU fallback |
| **Startup Overhead** | ~600ms – 1.2s (Browser spawn) | ~10s compile time, ~50ms run | **< 20ms instant start** |
| **Throughput (1080p60)**| 20 – 60 fps (multi-tab parallel) | 150 – 300+ fps | 120 – 250+ fps |
| **Binary Size** | ~180MB (Chrome / Puppeteer) | Dependent on Cargo build | **~35MB – 50MB self-contained** |

---

## The LLM Ergonomics Dilemma: Why CSS/HTML Matters

The user correctly identified the biggest risk:
> *"I am worried about the terms/styles/attributes, LLMs are already familiar with HTML/CSS/JavaScript so they work efficiently with current engine and produce best results, but with Rust/Skia we have to implement everything."*

### Why `fframes` Struggles with Autonomous LLM Generation
In `fframes`, scenes are written in SVG:
```rust
fframes::svgr!(
    <svg width="1920" height="1080">
        <rect x="400" y="400" width="200" height="200" fill="red" />
        <text x="420" y="450" font-size="32">Title</text>
    </svg>
)
```
1. **No Flow or Reflow:** SVG elements do not push adjacent elements. If the LLM generates a 3-line heading instead of a 1-line heading, it overlaps the body text unless the LLM calculates exact pixel heights.
2. **LLMs are poor at pixel coordinate arithmetic:** Models frequently miscalculate coordinate bounds, resulting in clipped text, bad padding, and off-center elements.
3. **Rust compilation latency:** An agent must wait 15–30 seconds for `cargo build` on every edit cycle, quickly consuming tool execution quotas.

### How `j2v-native` Solves This: The "CSS Over the Wire" Pattern
Instead of exposing raw Skia APIs or raw SVG to the agent, `j2v-native` preserves J2V's JSON schema:
```json
{
  "tag": "div",
  "style": {
    "display": "flex",
    "flexDirection": "column",
    "justifyContent": "center",
    "alignItems": "center",
    "gap": "24px",
    "padding": "40px",
    "borderRadius": "16px",
    "backgroundColor": "#1e1e2e"
  },
  "children": [
    {
      "tag": "h1",
      "content": "Autonomous Video Generation",
      "style": { "fontSize": "64px", "color": "#ffffff" }
    }
  ]
}
```
The Rust binary internally translates this into:
- **Taffy** tree for computing layout boxes (`display: flex`, `gap`, `padding`).
- **Skia Paragraph** for shaping, measuring intrinsic text sizes, and breaking lines.
- **Skia Canvas** for rendering rounded rectangles, drop shadows, and text glyphs.

This gives the agent the **exact same cognitive model** it already knows.

---

## Architectural Blueprint for `j2v-native`

```
┌────────────────────────────────────────────────────────┐
│                   project.json                         │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│             CLI Entrypoint (Pure Rust Binary)          │
│  - serde_json parsing & validation                     │
│  - Timeline resolver & variable interpolation         │
└──────────────────────────┬─────────────────────────────┘
                           │
       ┌───────────────────┴───────────────────┐
       ▼                                       ▼
┌─────────────────────────┐         ┌────────────────────┐
│   Audio Pipeline        │         │   Video Pipeline   │
│   - Symphonia decoder   │         │                    │
│   - Rubato resampler    │         │                    │
│   - Rodio/FFmpeg mix    │         │                    │
└────────────┬────────────┘         └──────────┬─────────┘
             │                                 │
             │     Per-Frame Loop (Tick t)     │
             │  ┌───────────────────────────┐  │
             │  │ 1. Time & Animation Engine│  │
             │  │    (Easing, springs,      │  │
             │  │     keyframes, presets)   │  │
             │  ├───────────────────────────┤  │
             │  │ 2. Taffy Layout Pass      │  │
             │  │    (Flexbox / Grid / Gap) │  │
             │  ├───────────────────────────┤  │
             │  │ 3. Skia Paragraph Shaping │  │
             │  │    (HarfBuzz / Fonts)     │  │
             │  ├───────────────────────────┤  │
             │  │ 4. Skia GPU Paint         │  │
             │  │    (Vulkan / Metal)       │  │
             │  └─────────────┬─────────────┘  │
             │                │                │
             ▼                ▼                ▼
┌────────────────────────────────────────────────────────┐
│            FFmpeg Libav Encoder (In-Memory)            │
│  - H.264 / H.265 / AV1 hardware encoders (NVENC/VT)    │
│  - AAC audio muxer                                     │
│  - Direct output to output.mp4                         │
└────────────────────────────────────────────────────────┘
```

---

## Technical Feasibility Breakdown

### 1. Layout Engine: Taffy
- **Crate:** `taffy` (v0.6+)
- **Role:** Pure Rust implementation of CSS Flexbox, CSS Grid, and Block layout.
- **Feasibility:** **100% Feasible.** Taffy is battle-tested in Dioxus and Bevy.
- **Mapping:**
  - `display: "flex"` → `taffy::style::Display::Flex`
  - `flexDirection: "column"` → `taffy::style::FlexDirection::Column`
  - `alignItems: "center"` → `taffy::style::AlignItems::Center`
  - `gap: "20px"` → `taffy::geometry::Size::from_points(20.0, 20.0)`
  - `padding`, `margin`, `width`, `height`, `aspectRatio` are native Taffy attributes.

### 2. Text Layout & Typography: Skia Paragraph
- **Crate:** `skia-safe` with feature `textlayout`
- **Role:** Multi-line text wrapping, line heights, font matching, font fallback, glyph shaping via HarfBuzz and ICU.
- **Feasibility:** **100% Feasible.**
- **Integration with Taffy:**
  1. For text nodes, create a Skia `Paragraph` with font styles.
  2. Set a Taffy custom measure function: `paragraph.layout(available_width)` → returns `Size { width, height }`.
  3. Taffy allocates parent flex box dimensions.
  4. Skia paints the shaped glyphs at the exact bounding box computed by Taffy.

### 3. Rendering Pipeline: `rust-skia`
- **Crate:** `skia-safe`
- **Backends:**
  - **Linux / Windows:** Vulkan (`skia-safe::gpu::vk`) with CPU fallback (`skia-safe::surfaces::raster_n32_premul`).
  - **macOS:** Metal (`skia-safe::gpu::mtl`).
- **Features supported natively by Skia:**
  - Rounded rectangles (`RRect`) with distinct corner radii.
  - Drop shadows and box shadows (`ImageFilter::drop_shadow`).
  - Gradients (Linear, Radial, Sweep / Conic).
  - SVG Paths (`Path::from_svg_path_data`).
  - Transforms: Translate, Scale, Rotate, Skew, Matrix (`Matrix44`).
  - Alpha blending, clipping (`clip_rrect`, `clip_path`).
  - Image rendering with bilinear/bicubic sampling.

### 4. Video & Audio Encoding: `ffmpeg-next`
- **Crate:** `ffmpeg-next` (safe bindings to FFmpeg's `libavcodec`, `libavformat`, `libswscale`, `libswresample`).
- **Why this beats Puppeteer:**
  - Instead of IPC piping between Chrome, Bun, and disk, frames stay in GPU memory or pinned CPU memory buffers.
  - Skia renders to an off-screen surface; pixel buffers are pushed directly into `AVFrame`.
  - Audio tracks (MP3/WAV) are decoded via `symphonia` or `libavcodec`, mixed frame-by-frame, and muxed synchronously into the MP4 container.
  - **Zero temporary files, zero chunk-stitching.**

### 5. What Happens to Rich Web Nodes?

| J2V Node | In Chrome Engine | In Native Rust Engine | Recommendation |
| :--- | :--- | :--- | :--- |
| `div`, `h1`, `p`, `span` | Browser DOM | Taffy + Skia Paragraph | **Native Rust** |
| `img` | HTML `<img>` | `image` crate + Skia image | **Native Rust** |
| `svg` | Inline SVG DOM | `resvg` / `usvg` / Skia SVG | **Native Rust** |
| `waveform` | HTML Canvas 2D | Native audio FFT + Skia lines | **Native Rust** |
| `qrcode` | `qrcode` npm | `qrcode` Rust crate + Skia | **Native Rust** |
| `counter` / `ticker` | CSS / JS math | Native numeric interpolation | **Native Rust** |
| `shiki` (Code Highlight) | Shiki / TextMate | `syntect` or `tree-sitter-highlight` | **Native Rust (syntect)** |
| `latex` (Math) | KaTeX | `typst` or SVG export | **Pre-rendered SVG or Typst** |
| `three` (3D WebGL) | Three.js | WGPU / custom shader | **Keep in Chrome or Pre-render** |
| `mermaid` (Diagrams) | Mermaid.js | Chromium headless or headless SVG | **Keep in Chrome or Pre-render** |

---

## User Review Required

> [!IMPORTANT]
> **Key Architectural Decisions for User Approval:**
> 1. **Pure Replacement vs. Dual-Tier Engine:**
>    - **Option A (Dual-Tier / Recommended):** Build `j2v-render` (Rust) for 10x-faster rendering of 80% of projects (text, layout, images, SVGs, audio, motion). If a project contains `three` (3D) or `mermaid`, it uses Chrome or pre-renders them to SVG/PNG.
>    - **Option B (Pure Rust Only):** Drop Three.js, Mermaid, and KaTeX from the native spec entirely. Strict subset only.
> 2. **Standalone Binary Distribution:**
>    - The Rust binary can be built via GitHub Actions CI for macOS (ARM/Intel), Linux (x86_64/ARM64), and Windows (x64) and distributed via GitHub Releases and packaged inside the npm `@j2v/cli` package (downloading the binary on postinstall, just like `esbuild` or `oxc`). Users and agents will **never need Rust or Cargo installed**.

---

## Open Questions

> [!WARNING]
> 1. **Do your target production environments have GPUs (Vulkan/Metal), or are they headless CPU Linux containers?**
>    - Skia with GPU acceleration (Vulkan) is 10x faster than CPU. If running on budget Linux VPS or Docker containers without Vulkan drivers, Skia falls back to CPU rasterization (`raster_n32_premul`). While still faster than Chrome, the speedup drops from ~10x to ~3x.
> 2. **How critical are 3D scenes (`three.js`) and dynamic diagrams (`mermaid.js`) to your workflow?**
>    - If 90% of your videos are marketing videos, social clips, explainers, kinetic typography, and motion graphics, Rust + Skia is an unbeatable choice.
>    - If 3D models and interactive web canvases are essential, keeping Chrome as a fallback tier is mandatory.

---

## Proposed Implementation Roadmap (If You Choose to Proceed)

### Phase 1: Core Timeline & Layout Foundation (Rust crate `j2v-engine`)
- Define `serde` structs for J2V JSON DSL (`meta`, `scenes`, `nodes`, `style`, `animationIn`).
- Implement timeline resolver: topo-sort scene transitions, time offsets (`title@start + 0.5s`), and keyframe interpolators.
- Integrate `taffy` to resolve hierarchical node styles into absolute `Rect` coordinates.

### Phase 2: Skia Rendering & Text Pipeline
- Initialize `skia-safe` with Vulkan / Metal surface and raster fallback.
- Integrate `skia-safe::textlayout` with font loader (loading system fonts + embedded Inter/Roboto).
- Implement basic node renderers: `container`, `text`, `img`, `svg` (via `resvg`), `waveform`.
- Implement animation preset engine (fade, slide, zoom, scale, ease-in-out bezier curves).

### Phase 3: Media Decoding & FFmpeg Encoding
- Embed FFmpeg hardware encoding pipeline via `ffmpeg-next`.
- Implement audio mixing engine (resampling, volume ducking, timeline alignment).
- Direct frame-to-encoder pipeline producing `.mp4` without intermediate disk I/O.

### Phase 4: CLI Packaging & Agent MCP Tools
- Compile single static executable: `j2v-render`.
- Expose identical CLI commands:
  - `j2v-render project.json -o output.mp4`
  - `j2v-render frame project.json --time 1.5s -o frame.png`
  - `j2v-render strip project.json --count 8 -o strip.png`
  - `j2v-render inspect project.json --json`
- Ship pre-built binaries in npm package for transparent agent execution.

---

## Verification Plan

### Automated Benchmarks
- Compare render time, memory usage, and CPU/GPU utilization between:
  1. Current J2V (`bun run j2v render project.json -o out-chrome.mp4`)
  2. Native Rust (`./j2v-render project.json -o out-rust.mp4`)
- Test cases:
  - 10-second kinetic typography (1080p60)
  - 30-second social video with images, audio waveform, and SVG icons
  - 60-second multi-scene presentation with audio voiceover

### Visual Fidelity & Pixel Diffing
- Extract frames at identical timestamps (`0.5s`, `2.0s`, `5.0s`) from both engines.
- Run perceptual diff (`pixelmatch`) to ensure layout, typography, and animation curves align with 98%+ fidelity.
