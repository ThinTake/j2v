# Multiphase Implementation Roadmap, Verification & Benchmarks

## 1. Overview

This document defines the actionable, step-by-step engineering roadmap for building **`j2v-rs`**. The implementation is partitioned into **7 distinct phases**, designed so each phase delivers a testable, verifiable milestone with clear pass/fail criteria.

```
┌────────────────────────────────────────────────────────┐
│ Phase 1: Workspace Skeleton & Serde DSL Schema         │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│ Phase 2: Timeline Engine & Narration Synchronization   │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│ Phase 3: Taffy Layout & Intrinsic Text Measurement     │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│ Phase 4: Skia GPU/Raster Graphics & Core Nodes         │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│ Phase 5: Animation Engine & Scene Transitions          │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│ Phase 6: FFmpeg Video Encoder & Standalone CLI         │
└──────────────────────────┬─────────────────────────────┘
                           │
                           ▼
┌────────────────────────────────────────────────────────┐
│ Phase 7: Verification, Benchmarks & Visual Regression  │
└────────────────────────────────────────────────────────┘
```

---

## 2. Phase-by-Phase Execution Plan

### Phase 1: Workspace Skeleton & Serde DSL Schema
- **Target Crate:** `crates/j2v-types`
- **Deliverables:**
  - Initialize Cargo workspace with 7 subcrates.
  - Implement Rust AST matching J2V JSON (`Project`, `Meta`, `Scene`, `Node`, `Style`).
  - Implement custom deserializers for length/percentage (`LengthPercentageAuto`) and colors.
  - Implement variable pre-processing pass (`substitute_variables`).
- **Verification Criteria:**
  - Deserializes all existing JSON demo files in the repository (`apps/playground/src/examples/*.json`) without errors.

---

### Phase 2: Timeline Engine & Narration Synchronization
- **Target Crate:** `crates/j2v-timeline`
- **Deliverables:**
  - Implement `nom` parser for time expressions (`"2.5s"`, `"title@start + 0.3s"`, `"until:outro@start|2s"`).
  - Implement Directed Acyclic Graph (DAG) cycle detector with cycle path reporting.
  - Implement memoized topological time resolver (`resolve_node_start`, `resolve_node_end`).
  - Implement speech pace and word-count duration estimator for `narrator` cue nodes.
  - Implement global timeline query engine (`get_frame_state(time)`).
- **Verification Criteria:**
  - Port existing test suite from `packages/core/src/resolver/__tests__/time.test.ts` to Rust unit tests.
  - 100% test pass rate for cyclic reference detection, relative anchor math, and automatic duration expansion.

---

### Phase 3: Taffy Layout & Text Measurement Bridge
- **Target Crate:** `crates/j2v-layout`
- **Deliverables:**
  - Implement `Style` to `taffy::Style` converter (Flexbox, Grid, Box Model, insets).
  - Connect `SkParagraph` to Taffy's `measure_func` for intrinsic text width/height measurement.
  - Build tree construction and recursive layout flattening into absolute `kurbo::Rect` coordinates.
  - Implement layout vs. paint caching optimization.
- **Verification Criteria:**
  - Automated tests verifying centered containers, column/row wraps, and multiline text boxes match expected geometric bounding boxes within ±0.5px.

---

### Phase 4: Skia GPU/Raster Graphics & Core Visual Nodes
- **Target Crate:** `crates/j2v-render`
- **Deliverables:**
  - Initialize Skia context (Vulkan on Linux/Windows, Metal on macOS, CPU raster fallback).
  - Set up `FontRegistry` with embedded Inter fonts and custom font loader.
  - Implement node renderers:
    - `container` / `div`: Rounded rectangles, background fills, borders, drop shadows, clipping.
    - `text` / `h1`–`h6` / `p`: HarfBuzz shaping via `SkParagraph`, multiline wrapping, inline `<i>`/`<b>` spans.
    - `img`: PNG/JPEG/WebP decoding with `object-fit` (`cover`, `contain`, `fill`).
    - `svg`: Vector paths and inline SVG markup via Skia SVG DOM.
    - `shape`: Rectangles, circles, lines, polylines.
    - `lottie`: Vector animation playback via `Skottie`.
  - Implement pixel buffer extraction (`extract_surface_pixels`).
- **Verification Criteria:**
  - Render test scenes to single PNGs; visual verification of anti-aliasing, typography kerning, and image scaling.

---

### Phase 5: Animation Engine & Scene Transitions
- **Target Crates:** `crates/j2v-animation`, `crates/j2v-render`, `crates/j2v-timeline`
- **Deliverables:**
  - Implement Newton-Raphson cubic-bezier solver and spring physics.
  - Implement entrance presets (`fadeIn`, `fadeInUp`, `slideInLeft`, `zoomIn`, `bounceIn`) and exit presets.
  - Implement transform decomposition (translate, rotate, scale, skew) and matrix lerp.
  - Implement Oklab perceptual color space interpolation.
  - Implement single-transition cut model (`scene.transition` governs the cut into that scene; project-level `outro`; overlap clamped to half the shorter scene; `cut` = hard cut).
  - Implement scene-cut compositing over reused scratch surfaces: `cut`, `fade`, `dissolve`, `fadeToBlack`, `slideLeft/Right/Up/Down`, `wipeLeft/Right/Up/Down`, `diagonalWipe`, `zoomIn/Out`, `blinds`, `pixelate`, `paintBrush`, `liquidStreaks/Drops`, `glitch`, `glitchReveal`, `pageTurn`.
  - Pure cut math in `j2v-animation/src/transition.rs` (seeded, deterministic); Skia compositing in `j2v-render/src/transition_blend.rs`.
- **Verification Criteria:**
  - Automated unit tests validating easing values at $\tau \in [0.0, 0.5, 1.0]$.
  - Visual frame sequence verifying smooth motion trajectories without jump artifacts.
  - Per-preset regression tests: cut midpoint blends (differs from both endpoints) and renders byte-identical pixels on repeat; 1080p blend budget < 500ms worst case (measured 5–90ms).
  - Demo video `rust/examples/transition-demo.mp4` (from `transition-demo.json`) covers every preset and its options.

---

### Phase 6: In-Memory FFmpeg Video Encoder & CLI Suite
- **Target Crates:** `crates/j2v-encoder`, `crates/j2v-cli`
- **Deliverables:**
  - Integrate `ffmpeg-next` for in-memory RGBA -> YUV420P -> H.264 MP4 encoding.
  - Implement CLI subcommands:
    - `j2v render <project.json> -o out.mp4`
    - `j2v frame <project.json> --time <selector> -o frame.png`
    - `j2v strip <project.json> --count 8 -o strip.png`
    - `j2v duration <project.json> --json`
    - `j2v inspect <project.json> --json`
  - Implement terminal progress bar (`indicatif`) and `--json` machine telemetry for AI agents.
  - Set up GitHub Actions CI matrix build compiling standalone binaries for Linux, macOS, and Windows.
- **Verification Criteria:**
  - Rendered MP4 files open and play cleanly in VLC, QuickTime, Chrome, and iOS Safari without codec errors.

---

### Phase 7: Verification, Benchmarks & Visual Regression
- **Deliverables:**
  - Perceptual diff testing comparing `j2v-rs` frame outputs with current Chrome-based J2V frame outputs.
  - Performance and memory benchmarks comparing `j2v-rs` against the existing Chrome pipeline.

---

## 3. Verification & Benchmark Protocol

### 3.1 Visual Regression Protocol (Pixel Diffing)
1. Render test projects on both engines:
   - Engine A: Current J2V (`bun run j2v frame project.json --time 2.5s -o chrome.png`)
   - Engine B: Native Rust (`./j2v frame project.json --time 2.5s -o rust.png`)
2. Run perceptual diff analysis:
   $$\text{Diff Percentage} = \frac{\sum \text{pixels with } \Delta E > 2.0}{\text{Total Pixels}}$$
3. **Pass Criteria:**
   - Layout alignment: **> 99% spatial agreement** on bounding boxes.
   - Text rasterization: Glyphs and line breaks align identically.

### 3.2 Performance Benchmarks Target

| Benchmark Metric | Current Chrome Engine | `j2v-rs` Target (GPU) | `j2v-rs` Target (CPU) |
| :--- | :--- | :--- | :--- |
| **CLI Startup Latency** | ~800ms – 1,200ms | **< 20ms** | **< 15ms** |
| **Peak RAM Footprint** | ~350MB – 600MB | **~40MB – 80MB** | **~30MB – 50MB** |
| **`frame` Capture Latency**| ~1,500ms | **< 40ms** | **< 80ms** |
| **`strip` Contact Sheet (8 imgs)**| ~3,500ms | **< 150ms** | **< 350ms** |
| **1080p60 Throughput** | 20 – 50 fps | **150 – 250+ fps** | **60 – 100 fps** |
| **Binary Package Size** | ~180MB (with Chrome) | **~35MB (all inclusive)**| **~35MB (all inclusive)**|

---

## 4. Summary of Plan Artifacts in `rust-plan/`

The complete blueprint is recorded across the following files:

1. **[`00-OVERVIEW.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/00-OVERVIEW.md)**: System design, crate workspace, comparisons with Takumi and fframes.
2. **[`01-TIMELINE-AND-NARRATION-SYNC.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/01-TIMELINE-AND-NARRATION-SYNC.md)**: Grammar, DAG cycle detection, topological solver, speech pace estimation, and frame query engine.
3. **[`02-DSL-SCHEMA-AND-AST.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/02-DSL-SCHEMA-AND-AST.md)**: Serde AST, CSS style property models, length/color deserializers, variable interpolation.
4. **[`03-LAYOUT-ENGINE-TAFFY.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/03-LAYOUT-ENGINE-TAFFY.md)**: Taffy integration, style mapping, intrinsic text measurement bridge, and layout/paint caching.
5. **[`04-SKIA-RENDERING-PIPELINE.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/04-SKIA-RENDERING-PIPELINE.md)**: GPU context (Vulkan/Metal), SkParagraph typography, SVG DOM, Skottie Lottie motion, pixel extraction.
6. **[`05-ANIMATION-AND-INTERPOLATION.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/05-ANIMATION-AND-INTERPOLATION.md)**: Cubic-bezier solver, spring physics, preset entrance/exits, transform decomposition, Oklab color lerp.
7. **[`06-CORE-VISUAL-NODES.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/06-CORE-VISUAL-NODES.md)**: Complete implementation details for containers, typography, images, SVG, shapes, Lottie, and narrator anchors.
8. **[`07-VIDEO-ENCODING-AND-CLI.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/07-VIDEO-ENCODING-AND-CLI.md)**: In-memory FFmpeg video encoding pipeline, standalone CLI suite, agent diagnostics, and compiler-free distribution.
9. **[`08-MULTIPHASE-ROADMAP-AND-EVALUATION.md`](file:///root/orca/workspaces/j2v-HiC/rust-viability/rust-plan/08-MULTIPHASE-ROADMAP-AND-EVALUATION.md)**: Phased execution plan, verification protocols, and performance benchmark targets.
