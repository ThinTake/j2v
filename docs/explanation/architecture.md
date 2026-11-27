# Architecture & Engine Design: Why Native Rust + Google Skia Over Headless Browsers

> [!NOTE]
> **Diátaxis Quadrant: Explanation**  
> This document explores the architectural philosophy, system-level design decisions, and core engineering trade-offs behind the J2V rendering engine. For step-by-step practical implementation, see the [How-To Guides](../how-to/) and [Tutorials](../tutorials/).

---

## 1. The Core Problem: The Fragility of Headless Browser Video Stacks

Programmatic video generation has historically relied on web technologies. Tools such as Puppeteer, Playwright, and Remotion run a headless Chromium browser instance, inject HTML/CSS/JavaScript, and record canvas or viewport outputs frame-by-frame. 

While leveraging the browser provides immediate access to modern CSS and web graphics, it introduces severe bottlenecks when deployed in autonomous, high-throughput AI agent pipelines:

```mermaid
flowchart LR
    subgraph BrowserStack["Legacy Headless Browser Stack (Remotion / Puppeteer)"]
        direction TB
        NodeJS["Node.js Runtime"] --> Chromium["Headless Chromium (~300MB Binary)"]
        Chromium --> DOM["DOM Tree & CSS Reflow Engine"]
        DOM --> JSThread["Single-Threaded V8 JS Event Loop"]
        JSThread --> CanvasCapture["Canvas / DevTools Protocol Frame Grab"]
        CanvasCapture --> IPC["IPC Pipe / WebSocket Serialization"]
        IPC --> FFmpeg1["FFmpeg Process"]
    end

    subgraph J2VStack["J2V Native Architecture"]
        direction TB
        JSON["Declarative JSON AST"] --> RustEngine["Native Rust Workspace Engine"]
        RustEngine --> TaffyLayout["Taffy Flexbox / HarfBuzz Text Layout"]
        RustEngine --> SkiaWorkers["Multi-Threaded Skia Raster Workers"]
        SkiaWorkers --> PlanarYUV["In-Worker SIMD Planar YUV 4:2:0"]
        PlanarYUV --> MemPipe["In-Memory Kernel Pipe (1MB+)"]
        MemPipe --> FFmpeg2["FFmpeg Video Muxer"]
    end
```

### Key Bottlenecks of Headless Browsers

1. **Non-Deterministic Frame Timing & Timer Drift**:
   Browsers rely on asynchronous event loops, `requestAnimationFrame`, and microtask queues. Under heavy CPU load or GPU contention, timers drift. Frames drop or render with sub-pixel jitter, and web font layout passes (FOUT/FOIT) can resolve asynchronously midway through a render sequence.
2. **Excessive Resource Footprint**:
   A single Chromium instance consumes between 350 MB and 1.2 GB of RAM. When scaling across multi-core cloud instances to render concurrent video batches, browser processes quickly exhaust memory, trigger out-of-memory (OOM) kernel kills, or fail due to sandbox and shared-memory (`/dev/shm`) exhaustion.
3. **Layout Thrashing & Browser Reflow Overhead**:
   CSS engines in browsers are optimized for continuous interactive user interfaces, not discrete offline video frames. Calculating layout trees, cascading styles across thousands of DOM elements, and re-computing paint layers introduces massive CPU overhead for properties that never change between frames.
4. **IPC Serialization Latency**:
   Extracting rendered pixels out of a browser canvas requires serializing bitmap buffers across Chrome DevTools Protocol (CDP) WebSockets or shared-memory IPC bridges into a Node.js process before piping into FFmpeg, creating significant memory bandwidth saturation.
5. **Complex Deployment Footprint**:
   Headless browser stacks require Node.js, NPM dependency trees with hundreds of nested packages, Chromium system libraries (libnss, libgbm, fontconfig), and C++ build chains.

---

## 2. The J2V Philosophy: Native Rust + Google Skia

J2V was designed from the ground up as a native, zero-browser video engine. It replaces the entire browser stack with a compact, deterministic C++/Rust graphics pipeline.

### Core Architectural Pillars

- **Pure Functional Frame Evaluation ($frame = f(t)$)**:
  A video frame is modeled strictly as a deterministic pure function of the global timeline timestamp $t$. Given identical input JSON and timestamp $t$, the output pixel buffer is bit-exact across multiple runs. There is no internal mutable state machine or temporal drift.
- **Direct Skia Canvas Rasterization**:
  J2V binds directly to Google Skia (`skia-safe`), the battle-tested, high-performance 2D graphics engine powering Google Chrome, Android, and Flutter. Skia operates directly on memory buffers (`skia_safe::surfaces::raster_n32_premul`) without a window server, X11, Wayland, or GPU compositor requirement.
- **Intrinsic Layout via Taffy & HarfBuzz**:
  Instead of a full HTML DOM, J2V employs [Taffy](https://github.com/DioxusLabs/taffy) for flexbox and CSS grid resolution, paired with intrinsic HarfBuzz text shaping. Text dimensions and element bounds are calculated once and memoized, completely bypassing browser reflow thrashing.
- **Zero-Allocation Per-Frame Render Path**:
  Critical render loops operate strictly on borrowed references to the AST nodes (`&node.attrs`, `node.style.as_ref()`). No strings, vectors, or hash maps are allocated on a per-frame basis during rasterization.
- **Zero-Install Single Binary**:
  J2V compiles into a single, self-contained native executable (`j2v` or `j2v.exe`) with zero external runtime dependencies other than a system FFmpeg binary on `PATH`.

### Performance & Operational Comparison

| Metric / Dimension | Headless Chromium / Remotion | J2V Native Engine |
| :--- | :--- | :--- |
| **Runtime Dependencies** | Node.js, npm, Chromium binary (~300MB), shared libs | Single standalone binary (~40MB) |
| **Startup / Cold-Boot Latency** | 1,500 ms – 3,500 ms (V8 + browser launch) | < 25 ms |
| **Base Memory Footprint** | 450 MB – 1.2 GB per worker | ~35 MB – 70 MB |
| **Frame Determinism** | Variable (timer drift, async web font FOIT) | Strict mathematical determinism ($f(t)$) |
| **Layout Recalculation** | Continuous DOM reflow & layer compositing | Memoized Taffy DAG layout pass |
| **Pixel Extraction** | CDP WebSocket / IPC shared memory to Node.js | Direct Skia memory pointer hand-off |
| **Script Execution Overhead** | V8 VM runs during every frame rasterization | Rhai pre-baked at load; 0 VM calls at render |
| **Throughput (1080p60 on 8-core CPU)** | 12 – 24 fps | 95 – 180+ fps |

---

## 3. Workspace Architecture & Crate Graph

J2V is structured as a modular Cargo workspace comprising nine focused crates, ensuring clean boundary separation, high compilation cacheability, and strict decoupling:

```mermaid
flowchart TD
    Types["j2v-types<br/>(AST, Serde, Style Cascade, RFC 6902 Validator)"]
    Timeline["j2v-timeline<br/>(Nom Parser, DAG Solver, Speech Pace Heuristic)"]
    Animation["j2v-animation<br/>(Easings, Springs, Transforms, Oklab Lerp)"]
    Layout["j2v-layout<br/>(Taffy Flexbox/Grid, HarfBuzz Intrinsic Metrics)"]
    Template["j2v-template<br/>(Rhai Sandbox, AST Slots, Frame Pre-Baking)"]
    Audio["j2v-audio<br/>(48kHz Stereo Bus, Symphonia, Rubato Sinc, TTS)"]
    Render["j2v-render<br/>(Skia Pipeline, Thread-Safe Caches, FontRegistry)"]
    Encoder["j2v-encoder<br/>(Hardware Canary Probe, Streaming FFmpeg Pipes)"]
    Cli["j2v-cli<br/>(CLI Subcommands, Native stdio MCP Server)"]

    MathExt["j2v-math<br/>(RaTeX DisplayList cdylib Plugin)"]
    ThreeDExt["j2v-3d<br/>(WGPU/Kiss3d cdylib Plugin)"]

    Types --> Timeline
    Types --> Animation
    Types --> Layout
    Types --> Template
    Timeline --> Template
    Timeline --> Render
    Animation --> Render
    Layout --> Render
    Template --> Render
    Types --> Audio
    Timeline --> Audio
    Audio --> Render
    Render --> Encoder
    Render -.->|libloading C-ABI| MathExt
    Render -.->|libloading C-ABI| ThreeDExt
    Render --> Cli
    Encoder --> Cli
    Audio --> Cli
```

### Detailed Crate Responsibilities

### 1. `j2v-types`
- **Data Models**: Defines core AST structures (`Project`, `Scene`, `Node`, `Style`, `KeyframeAnimation`).
- **Serde Serialization**: CamelCase mapping (`#[serde(rename_all = "camelCase")]`) with strict omission of default/empty fields.
- **Computed Styles Pass ([`computed.rs`](file:///crates/j2v-types/src/computed.rs))**: Resolves CSS inheritance, root font scale, User-Agent stylesheet defaults, and unit normalizations (`em`, `rem`, `vw`, `vh`) into absolute physical pixels before layout or rendering begins.
- **Diagnostics & RFC 6902 Validator**: Implements structural and semantic validation, emitting exact RFC 6902 JSON Pointer paths with Levenshtein-distance fuzzy suggestions for unknown tags and properties.

### 2. `j2v-timeline`
- **Nom Grammar Parser ([`parser.rs`](file:///crates/j2v-timeline/src/parser.rs))**: Zero-allocation parser for time expressions (absolute seconds, milliseconds, frame numbers, SMPTE timecodes, relative anchors `node@start + 0.5s`, percentages `node@50%`).
- **Topological DAG Solver ([`resolver.rs`](file:///crates/j2v-timeline/src/resolver.rs))**: Resolves relative time dependencies, dynamically adjusts bounds (`until:id|minDur`), detects cycles, and normalizes scene-relative and global timeline seconds.
- **Speech Estimation ([`narrator.rs`](file:///crates/j2v-timeline/src/narrator.rs))**: Estimates speech duration from word-count reading pace (~150 WPM / 2.5 words/second adjusted by `attrs.pace`) before audio synthesis.
- **Frame Query Engine ([`query.rs`](file:///crates/j2v-timeline/src/query.rs))**: Evaluates active scenes, transitions, and visible nodes at any timestamp $t$ in sub-millisecond time.

### 3. `j2v-layout`
- **Taffy Bridge**: Translates J2V `Style` properties (flex-direction, justify-content, align-items, grid-template-columns, gap, padding, margin) into Taffy layout trees.
- **HarfBuzz Intrinsic Text Measurement**: Measures natural text bounding boxes and multi-line paragraph wraps prior to layout solving without requiring an active raster surface.

### 4. `j2v-animation`
- **Interpolation Curves ([`easing.rs`](file:///crates/j2v-animation/src/easing.rs))**: Cubic-bezier solver (`cubic-bezier(x1, y1, x2, y2)`), standard easing curves (`ease`, `ease-in`, `ease-out`, `ease-in-out`), and physical spring physics (`spring(stiffness: 120, damping: 14)` / `spring(120, 14, 1)` with `mass`/`velocity`, plus `springSoft`/`springSnappy`/`springBouncy`/`springMolasses`). Springs fill the animation's `duration` and land exactly on target.
- **Oklab Color Lerp ([`color.rs`](file:///crates/j2v-animation/src/color.rs))**: Interpolates colors in the Oklab color space, preventing desaturation, muddy brown midpoints, and hue shifts common in linear RGB lerps.
- **Transforms & Transitions ([`transition.rs`](file:///crates/j2v-animation/src/transition.rs))**: Evaluates CSS transform matrices and procedural transition blend masks (`fade`, `dissolve`, `slideLeft`, `wipe`, `diagonalWipe`, `glitch`, `pixelate`, `liquidStreaks`, `pageTurn`).

### 5. `j2v-render`
- **Skia Surface Contexts ([`context.rs`](file:///crates/j2v-render/src/context.rs))**: Manages CPU raster surfaces (`surfaces::raster_n32_premul`) and hardware GPU acceleration.
- **Parallel Workers ([`parallel.rs`](file:///crates/j2v-render/src/parallel.rs))**: Distributes frame rendering across worker threads, each owning an independent Skia surface.
- **Multi-Level Caching**:
  - `SceneLayoutCache`: Pre-warms and memoizes Taffy layouts for static scenes.
  - `ParagraphCache`: FxHash 64-bit mixer with generational partial eviction for shaped SkParagraph glyphs.
  - `BackgroundCache`: Shaded gradient cache (LRU of 8) blitting pre-rendered 1080p backdrops in ~2ms instead of re-shading 2.07M pixels per frame (~19.5ms).
  - `QrMatrixCache`: ISO/IEC 18004 QR code matrix cache.
- **Thread Safety Invariant (`fonts::font_lock`)**: Serializes Skia typeface discovery during SkParagraph shaping to prevent platform font backend heap corruption.

### 6. `j2v-audio`
- **Strict 48 kHz `f32` Stereo Mix Bus ([`mix.rs`](file:///crates/j2v-audio/src/mix.rs))**: Decodes, resamples, and mixes all audio streams into a single 48,000 Hz float32 stereo bus.
- **Rubato FFT Sinc Resampler ([`decode.rs`](file:///crates/j2v-audio/src/decode.rs))**: Single high-quality sinc resample per source asset, eliminating pitch shifts and cumulative conversion distortion.
- **Config-Driven TTS ([`tts/`](file:///crates/j2v-audio/src/tts/))**: declarative service catalog with strict `service:model` selection plus global/project defaults, local disk caching, and three raw-HTTP protocol drivers (OpenAI-compatible `/audio/speech`, Sarvam AI `/text-to-speech`, ElevenLabs `/text-to-speech/{voice_id}`).

### 7. `j2v-template`
- **Phase 1 AST Expansion ([`expander.rs`](file:///crates/j2v-template/src/expander.rs))**: Expands reusable component templates, slots (`'slot'`), and load-time expressions (`{{ expr }}`).
- **Phase 2 Frame Pre-Baking ([`frame_baker.rs`](file:///crates/j2v-template/src/frame_baker.rs))**: Evaluates per-frame reactive expressions (`={{ expr }}`) and `onFrame` Rhai scripts once across active frame windows into an immutable `BakedNodeFrames` lookup table.

### 8. `j2v-encoder`
- **In-Memory Streaming Pipes ([`video.rs`](file:///crates/j2v-encoder/src/video.rs))**: Streams planar YUV frames directly into FFmpeg `stdin` over 1MB+ OS memory pipes without intermediate disk writes.
- **Hardware Encoder Canary Probing**: Probes hardware acceleration (`nvenc`, `qsv`, `amf`, `videotoolbox`, `vaapi`) with an automated 2-frame canary test, falling back to `libx264` if unavailable.
- **Alpha Video Export**: Streams YUVA 4:2:0 planar frames into `libvpx-vp9` with `alpha_mode=1` for transparent `.webm` video production.

### 9. `j2v-cli`
- **Command Dispatch**: CLI subcommands: `validate`, `patch`, `frame`, `strip`, `render`, `duration`, `inspect`, `bundle`, `split`, `voices`.
- **Built-in Model Context Protocol (MCP) Server**: Native stdio MCP server enabling AI coding agents to inspect, validate, tweak, and render videos through standard tool calls.

---

## 4. Dynamic Extension Loading (`j2v-math` & `j2v-3d`)

To preserve ultra-fast engine compilation times and keep the base binary lightweight, heavyweight specialized rendering libraries are decoupled into standalone dynamic libraries (`cdylib`):

```
Target Dynamic Libraries:
- Windows: j2v_math.dll, j2v_3d.dll
- Linux:   libj2v_math.so, libj2v_3d.so
- macOS:   libj2v_math.dylib, libj2v_3d.dylib
```

```mermaid
flowchart LR
    subgraph CoreEngine["Core J2V Engine"]
        RenderNode["painter.rs / math_node.rs"]
        Loader["libloading Dynamic Loader"]
    end

    subgraph Plugins["Dynamic Plugins (Optional)"]
        MathPlugin["j2v_math (RaTeX Layout & Embedded KaTeX Fonts)"]
        ThreeDPlugin["j2v_3d (Kiss3d / WGPU Hardware 3D)"]
    end

    RenderNode --> Loader
    Loader -.->|Found on disk| MathPlugin
    Loader -.->|Found on disk| ThreeDPlugin
    Loader -.->|Missing / Load Error| Fallback["Stylized SVG Preview Card (Zero Crash)"]
```

### Decoupling Rules & Invariants

1. **Zero Static Link Dependencies**:
   Neither `j2v-render` nor `j2v-cli` link against RaTeX, WGPU, or Kiss3d. The core engine compiles completely without these dependencies present.
2. **Standard C-ABI Interface**:
   Plugin boundaries communicate across `#[repr(C)]` structs passing primitive pointers, float dimensions, and UTF-8 strings.
3. **Graceful Degradation Fallbacks**:
   If a plugin is missing or fails to initialize, the renderer does not panic or abort the video encode. Instead, it renders a clean, styled placeholder card indicating the missing extension, allowing CI and lightweight environments to process templates seamlessly.
4. **Resolution Priority**:
   Extensions are discovered in order:
   1. Explicit environment variable: `J2V_RATEX_PLUGIN` (legacy `J2V_MATH_PLUGIN`) / `J2V_3D_PLUGIN`
   2. Current executable directory (`<exe_dir>/`)
   3. Plugin subdirectories (`<exe_dir>/extensions/` or `<exe_dir>/plugins/`)
   4. Cargo build output directories (`./target/release/`, `./target/debug/`)

---

## 5. Architectural Summary

By replacing the traditional headless browser stack with a native Rust and Google Skia architecture, J2V achieves:
- **10x – 15x higher render throughput** (frames per second).
- **Sub-100MB memory footprint** under full multi-core load.
- **Mathematically deterministic frame output** with zero timer drift.
- **Native audio mix bus integration** locked to an exact 48,000 Hz clock.
- **Autonomous AI agent friendliness** via an instant-boot, single-binary CLI and native Model Context Protocol (MCP) server.
