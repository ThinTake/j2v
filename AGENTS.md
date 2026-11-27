# AGENTS.md — Engine Developer & AI Coding Agent Guide for J2V

> [!IMPORTANT]
> **Audience & Scope**: This guide is strictly for **AI coding agents and human developers working on the J2V engine codebase itself** (compiling, maintaining, debugging, optimizing, and extending the Rust crates).
>
> It is **NOT** a user-facing video authoring guide. End-user project authoring docs and node specifications reside in [`README.md`](file:///C:REPO_ROOT/orca/j2v-rust/README.md) and [`docs/`](file:///C:REPO_ROOT/orca/j2v-rust/docs/).

---

## 1. Engine Mission & System Overview

**J2V** is a native, ultra-high-performance JSON-to-Video rendering engine implemented in Rust and Google Skia (`skia-safe`). It eliminates headless browser / Chromium / Puppeteer dependencies (offering Remotion-like declarative capabilities with native C++/Rust throughput).

### Primary Mission: Autonomous Video Creation for AI Agents
The central design goal of J2V is to empower **LLM and autonomous AI agents** to generate broadcast-quality videos programmatically. In traditional video rendering engines, visual animations require hardcoded absolute timestamps, which break whenever a voiceover or script change shifts durations. 

J2V solves this by treating narration as a first-class timeline anchor: visual elements dynamically bind their lifecycle, animations, and transitions to speech events via a declarative topological DAG (Directed Acyclic Graph).

As an **engine developer or coding agent**, your responsibility is to preserve and enhance this high-throughput, deterministic, zero-allocation pipeline.

---

## 2. Windows Setup & Critical Path Length Fix

> [!CAUTION]
> **Windows `MAX_PATH` (260 characters) Limitation**:
> Deep dependency trees (notably Skia bindings, HarfBuzz, WGPU, ICU, and C++ toolchains) will fail with path-length or file-access errors during compilation on Windows if paths exceed 260 characters.
>
> You **MUST** configure short paths for Cargo target and home directories in your PowerShell session before invoking `cargo`.

### Required Environment Setup (PowerShell)
Execute these commands before compiling, running tests, or checking the workspace:

```powershell
# Redirect build artifacts to a short root directory
$env:CARGO_TARGET_DIR = "C:\rust\target"

# Redirect Cargo registry, git checkouts, and toolchains
$env:CARGO_HOME = "C:\rust\cargo_home"
```

To enable long paths permanently at the OS level (requires Administrator privileges):
```powershell
Set-ItemProperty -Path "HKLM:\SYSTEM\CurrentControlSet\Control\FileSystem" -Name "LongPathsEnabled" -Value 1
```

### System Prerequisites
- **Rust Toolchain**: Stable 1.80+ (`rustup default stable`; required by RaTeX 0.1.16)
- **C/C++ Build Tools**: Visual Studio 2022 (*Desktop development with C++* workload) with Windows 10/11 SDK, Clang/LLVM, and Ninja:
  ```powershell
  winget install LLVM.LLVM Ninja-build.Ninja Python.Python.3.12 Gyan.FFmpeg
  ```
- **FFmpeg**: Must be available on `PATH` for video rendering (`ffmpeg -version`).

---

## 3. Workspace Architecture & Crate Dependency Graph

J2V is organized as a modular Rust Cargo workspace:

```
crates/
├── j2v-types/       # Core AST data models, Serde JSON parser, CSS resolvers, RFC 6902 validator
├── j2v-css/         # Load-time CSS engine: stylesheet compile, selector matching, shorthand decomposition
├── j2v-timeline/    # Nom-based timeline parser, topological DAG solver, cycle detection, pace estimation
├── j2v-animation/   # Cubic-bezier & spring easings, entrance/exit presets, transforms, perceptual color morphing
├── j2v-layout/      # Taffy bridge, intrinsic HarfBuzz text measurement, Flexbox/Grid resolution
├── j2v-render/      # Google Skia renderer, SkParagraph, shaders, particles, QR codes, tables, terminals
├── j2v-template/    # Reusable components, Rhai scripting sandbox, slot routing, onFrame pre-baking
├── j2v-icons/       # Vendored icon packs (lucide, tabler, simple, material) — zero-dep data crate, J2VI pack
├── j2v-audio/       # Symphonia decoders, Rubato FFT resampler (48kHz), multi-provider TTS & audio cache
├── j2v-encoder/     # In-memory YUV420p/YUVA420p streaming pipe to FFmpeg, contact-sheet filmstrip generator
├── j2v-cli/         # Standalone CLI binary (`j2v`) and built-in Model Context Protocol (MCP) server
├── j2v-math/        # Optional cdylib extension: RaTeX/LaTeX layout with embedded KaTeX fonts
└── j2v-3d/          # Optional cdylib extension: WGPU & Kiss3d hardware-accelerated 3D models/primitives
```

### Crate Dependency Layers
```mermaid
flowchart TD
    Types["j2v-types (AST, Serde, Style Cascade, RFC 6902 Validator)"]
    Css["j2v-css (Stylesheets, Selectors, Shorthands — load time only)"]
    Timeline["j2v-timeline (DAG Solver, Pace Estimation, Frame Queries)"]
    Animation["j2v-animation (Easings, Interpolate, Presets, Transitions)"]
    Layout["j2v-layout (Taffy Bridge, Text Measurement)"]
    Template["j2v-template (Rhai Expansion & onFrame Pre-baking)"]
    Icons["j2v-icons (Vendored Icon Packs, J2VI Pack, Offline)"]
    Audio["j2v-audio (48kHz Mix Bus, Symphonia, Rubato, TTS)"]
    Render["j2v-render (Google Skia, Parallel Workers, FontRegistry)"]
    Encoder["j2v-encoder (Planar YUV Hand-off, FFmpeg Pipe)"]
    Cli["j2v-cli (CLI Commands & Built-in MCP Server)"]
    MathExt["j2v-math (Dynamic cdylib - RaTeX)"]
    ThreeDExt["j2v-3d (Dynamic cdylib - WGPU/Kiss3d)"]

    Types --> Timeline
    Types --> Animation
    Types --> Css
    Css --> Timeline
    Css --> Cli
    Types --> Layout
    Types --> Template
    Timeline --> Template
    Timeline --> Render
    Animation --> Render
    Layout --> Render
    Template --> Render
    Icons --> Types
    Icons --> Render
    Icons --> Cli
    Types --> Audio
    Timeline --> Audio
    Audio --> Render
    Render --> Encoder
    Render -.->|libloading runtime plugin| MathExt
    Render -.->|libloading runtime plugin| ThreeDExt
    Render --> Cli
    Encoder --> Cli
    Audio --> Cli
```

### Dynamic Extension Loading (`j2v-math` & `j2v-3d`)
`j2v-math` and `j2v-3d` compile as standalone dynamic libraries (`cdylib`):
- Windows: `j2v_math.dll`, `j2v_3d.dll`
- Linux: `libj2v_math.so`, `libj2v_3d.so`
- macOS: `libj2v_math.dylib`, `libj2v_3d.dylib`

The core `j2v-cli` and `j2v-render` crates have **zero static link dependencies** on RaTeX, Kiss3d, or WGPU. They load these extensions at runtime via `libloading` with a C-compatible ABI:
- If a plugin `.dll`/`.so` is missing or fails to load, `j2v-render` falls back gracefully to a stylized preview card without crashing or aborting the video render.
- Extension search paths:
  1. `J2V_RATEX_PLUGIN` (legacy `J2V_MATH_PLUGIN`) / `J2V_3D_PLUGIN` environment variables
  2. Executable directory (`<exe_dir>/`)
  3. `<exe_dir>/extensions/` or `<exe_dir>/plugins/`
  4. Target build output directories (`./target/release/`, `./target/debug/`)

---

## 4. Internal Subsystems & Architectural Deep Dive

### 4.1 AST, Cascade & Validator (`j2v-types`)
- **Data Models**: Defines [`Project`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/project.rs), [`Scene`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/scene.rs), [`Node`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/node.rs), and [`Style`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/style.rs).
- **Variable Substitution**: Expands `${variableName}` references across string values at load time.
- **Computed Styles Pass ([`computed.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/computed.rs))**:
  - Implements the CSS cascade, inheritance rules, and User-Agent stylesheet defaults.
  - Resolves `em`, `rem`, and viewport units (`vw`, `vh`) against project dimensions and root font size.
  - Normalizes length values, line heights, and animation keyframes.
- **Diagnostics & Validator ([`crates/j2v-types/src/validator/`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/validator/))**:
  - Structural, semantic, and CSS validation emitting exact RFC 6902 JSON Pointer paths (`/scenes/0/nodes/1/attrs/src`).
  - Levenshtein-distance fuzzy typo matching for tag names, CSS properties, animation presets, and easing names.

### 4.2 Timeline DAG & Narration Solver (`j2v-timeline`)
- **Nom Time Grammar ([`parser.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-timeline/src/parser.rs))**:
  - Parses absolute times (`1.5s`, `500ms`, `45f`, `01:23.45`).
  - Parses relative expressions (`node_id@start + 0.3s`, `voice@50%`, `step1@end`).
  - Parses dynamic duration bounds (`until:next_node@start|1.5s` with minimum duration clamp).
- **Topological DAG Solver ([`resolver.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-timeline/src/resolver.rs))**:
  - Detects dependency cycles across nodes and scenes with detailed cycle path diagnostics.
  - Resolves node start times and intervals into scene-relative and global timeline seconds.
- **Speech Estimation & Narration Synchronization ([`narrator.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-timeline/src/narrator.rs))**:
  - Pre-flight estimation: Uses word-count reading pace (~150 WPM / 2.5 words/sec adjusted by `attrs.pace`).
  - Runtime synthesis: Sample-accurate duration from synthesized WAV audio reconciles into the DAG, shifting downstream dependent nodes without manual recalculation.
- **Frame State Query Engine ([`query.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-timeline/src/query.rs))**:
  - `ResolvedProject::get_frame_state` computes active scenes, scene progress, transition state, and active nodes for any timestamp in sub-millisecond time.

### 4.3 Animation & Interpolation Engine (`j2v-animation`)
- **Easings ([`easing.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-animation/src/easing.rs))**: Cubic-bezier curves (`cubic-bezier(x1, y1, x2, y2)`), standard presets (`ease`, `ease-in`, `ease-out`, `ease-in-out`), and spring physics (`spring(mass, stiffness, damping)`).
- **Oklab Color Lerp ([`color.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-animation/src/color.rs))**: Perceptually uniform color interpolation preventing muddy intermediate hues.
- **Transforms ([`transform.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-animation/src/transform.rs))**: CSS transform string decomposition (translate, scale, rotate, skew) and matrix reconstruction with transform origins.
- **Transitions ([`transition.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-animation/src/transition.rs))**: Procedural scene cuts and transition blend masks (`fade`, `dissolve`, `fadeToBlack`, `slideLeft/Right/Up/Down`, `wipe`, `diagonalWipe`, `blinds`, `pixelate`, `paintBrush`, `liquidStreaks`, `liquidDrops`, `glitch`, `pageTurn`).
- **Typewriter Effect ([`typing.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-animation/src/typing.rs))**: Monotonic character reveal with deterministic Mulberry32 PRNG variance, punctuation pause weighting, and blinking caret generator.
- **CSS Keyframe Animations ([`css_animation.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-animation/src/css_animation.rs))**: Standard CSS Animations Level 1 runtime evaluation. Evaluates 9 animation properties (`animation`, `animationName`, `animationDuration`, `animationTimingFunction`, `animationDelay`, `animationIterationCount`, `animationDirection`, `animationFillMode`, `animationPlayState`), multi-animation comma lists, negative delays, and multi-stop percentage keyframes.

### 4.4 Taffy Layout Bridge (`j2v-layout`)
- Translates `Style` box models (width, height, flexbox, grid, margin, padding, border) into Taffy layout trees.
- Implements intrinsic HarfBuzz text measurement so paragraphs and code blocks measure their natural bounding boxes before layout computation without a browser DOM.

### 4.5 Skia Rendering Architecture (`j2v-render`)
- **Surfaces & Context ([`context.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-render/src/context.rs))**: Manages multi-threaded Skia CPU raster surfaces (`surfaces::raster_n32_premul`) and hardware GPU contexts (Vulkan / Metal).
- **Parallel Render Workers ([`parallel.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-render/src/parallel.rs))**:
  - `render_frames_parallel` distributes frames across worker threads (default: half of logical CPU cores).
  - Every worker owns its independent Skia surface context to prevent thread lock contention.
  - Dedicated writer thread re-orders completed frames into timeline order and feeds the encoder.
- **Thread-Safe Caches**:
  - `SceneLayoutCache`: Pre-computes and memoizes Taffy layouts for static scenes (`prewarm_project`).
  - `ParagraphCache`: FxHash 64-bit mixer with generational partial eviction (`Arc<AtomicU64>`) for shaped SkParagraph glyphs.
  - `BackgroundCache`: Shaded gradient cache (LRU of 8) blitting pre-rendered 1080p backdrops in ~2ms instead of re-shading 2.07M pixels per frame (~19.5ms).
  - `QrMatrixCache`: Memoizes ISO/IEC 18004 QR matrices by payload and error correction level.
  - `Keyframes`: Immutable keyframe rules in `PainterCaches` combining author stylesheets and the built-in animation library (`j2v-css::get_builtin_animation_sheet`).
- **Zero-Allocation CSS Animation Fast Path**:
  - `paint_node_with_keyframes` calls `evaluate_css_animations_fast` for transform and opacity animations, computing matrices and opacity multipliers without cloning `Style` or allocating on the heap.
- **Critical Thread-Safety Invariant: `fonts::font_lock`**:
  - Fontconfig / system font resolution on Linux/Windows is **not thread-safe**. Concurrent un-synchronized paragraph creation causes heap corruption.
  - All SkParagraph text shaping passes hold `fonts::font_lock` during initial creation. Once created, shaped paragraphs are safely cached and read concurrently without holding the lock.
- **YUV 4:2:0 Conversion ([`yuv.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-render/src/yuv.rs))**:
  - Worker threads convert RGBA pixels directly to planar YUV 4:2:0 (or YUVA 4:2:0 for `--alpha`) before pushing to the pipe. This offloads color conversion from FFmpeg's single input thread onto the multi-threaded worker pool.

### 4.6 Template Expansion & Pre-Baking (`j2v-template`)
- **Two-Phase Execution Model**:
  1. **Phase 1: Project Load Time (`expander.rs`)**: Reusable templates (`<ui-card>`, `<leaderboard>`) expand into primitive AST nodes. Load-time expressions (`{{ expr }}`), slot routing (`<slot>`), and ID namespacing are resolved once.
  2. **Phase 2: Post-Timeline Frame Pre-Baking (`frame_baker.rs`)**: Frame-time reactive expressions (`={{ expr }}`) and `onFrame` Rhai hooks compile into ASTs and evaluate once for each active frame, producing a [`BakedNodeFrames`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-types/src/node.rs) lookup table.
- **Zero-Scripting Render Loop**:
  - Skia render workers **never execute the Rhai VM**.
  - During frame rendering, workers perform an $O(1)$ lookup in `baked_frames` to apply pre-computed property patches.

### 4.7 Audio Mix Bus & Pluggable TTS (`j2v-audio`)
- **Master Audio Clock Invariant**:
  - The master audio mix bus operates strictly at **48,000 Hz `f32` stereo**.
  - All input sources (WAV, MP3, AAC, FLAC, OGG, video tracks) are resampled once to 48kHz via Rubato FFT sinc resamplers.
  - Output encodes to AAC (`-b:a 320k`) for MP4 or Opus for transparent WebM (`--alpha`).
- **Config-Driven TTS Architecture ([`crates/j2v-audio/src/tts/`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-audio/src/tts/))**:
  - Declarative service catalog (`tts.services`) with strict `model="service:model"` narrator selection and global/project defaults.
  - Disk-backed WAV cache (`TtsCache`) prevents redundant synthesis calls.
  - Protocol drivers: OpenAI-compatible `/audio/speech` (OpenAI, OpenRouter, local Supertonic/Kokoro), Sarvam AI (`bulbul` models for Indic languages), ElevenLabs (raw HTTP, no vendor SDK).

### 4.8 Streaming Pipe & Encoding (`j2v-encoder`)
- **Zero-Intermediate-Disk-IO**: Frames stream from RAM directly into FFmpeg's `stdin` via high-throughput memory pipes (`enlarge_pipe_buffer` expands OS pipe buffers to 1MB+).
- **Hardware Acceleration Probing**:
  - Probes hardware encoders (`nvenc` -> `qsv` -> `amf` on Windows, `videotoolbox` on macOS, `nvenc` -> `vaapi` -> `qsv` on Linux) with a 2-frame canary test encode.
  - Falls back gracefully to CPU `libx264` if hardware encoding fails or is unavailable.
- **Transparent WebM (`--alpha`)**:
  - Converts frames to YUVA 4:2:0 and streams to FFmpeg using `libvpx-vp9` with `alpha_mode=1`.

### 4.9 Unified CLI & Native MCP Server (`j2v-cli`)
- Implements clap subcommands: `validate`, `patch`, `frame`, `strip`, `render`, `duration`, `inspect`, `bundle`, `split`, `voices`.
- Provides native stdio Model Context Protocol (MCP) server via `j2v mcp` or `j2v --mcp` ([`crates/j2v-cli/src/mcp/`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-cli/src/mcp/)).

---

## 5. Development & Iteration Workflow for Engine Coders

When modifying engine internals, adding new CSS properties, or altering render nodes, follow this workflow:

```mermaid
flowchart LR
    A["Edit Rust Crates"] --> B["cargo test -p <crate>"]
    B --> C["cargo check --workspace"]
    C --> D["Extract Frame / Strip (j2v frame / strip)"]
    D --> E["Verify Profiler Output (J2V_PROFILE=1)"]
    E --> F["Commit & Pull Request"]
```

> [!IMPORTANT]
> **Use the `.j2v/` Directory for All Temporary & Verification Outputs**:
> When generating test renders, preview frames, contact sheets, filmstrips, or intermediate files during development, testing, and debugging, **ALWAYS** output them inside the git-ignored `.j2v/` directory (e.g. `.j2v/preview.png`, `.j2v/filmstrip.png`, `.j2v/test.mp4`).
>
> Never write temporary test outputs, rendered videos, or debug frames directly to the repository root or source folders. Ensure `.j2v/` exists (`New-Item -ItemType Directory -Force -Path .j2v` or `mkdir -p .j2v`) before running verification commands.

### 1. Build Verification
Always run with the Windows target/home environment variables set:
```powershell
$env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"

# Fast compilation check across the entire workspace
cargo check --workspace

# Build the CLI in debug mode
cargo build -p j2v-cli

# Build dynamic extensions
cargo build -p j2v-math
cargo build -p j2v-3d
```

### 2. Visual Regression Verification (Without Full Video Encode)
Never rely solely on unit tests for visual changes. Verify output using frame snapshots and contact sheets, routing all test outputs to `.j2v/`:
```powershell
$j2v = "C:\rust\target\debug\j2v.exe"

# Ensure the .j2v scratch/testing directory exists
New-Item -ItemType Directory -Force -Path .j2v | Out-Null

# 1. Validate test fixtures
& $j2v validate examples/narrator-demo.json --json

# 2. Extract single keyframe at exact relative timestamp into .j2v/
& $j2v frame examples/narrator-demo.json -t "scene-english-narration@50%" -o .j2v/preview.png

# 3. Generate 8-frame filmstrip with crisp borders and timecodes into .j2v/
& $j2v strip examples/narrator-demo.json -n 8 -c 4 -o .j2v/filmstrip.png
```

### 3. Profiling & Performance Measurement
Enable per-stage performance diagnostics to ensure changes did not introduce render regressions (routing output video to `.j2v/`):
```powershell
$env:J2V_PROFILE = "1"
& $j2v render examples/text-showcase-test.json -o .j2v/test.mp4
# Prints breakdown: threads, encoder, decode, raster, 3d, readback, pipe
```

---

## 6. Testing Instructions & Test Suites

Always test before committing changes. All commands require the short paths on Windows:

```powershell
$env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"
```

### Running Crate-Specific Test Suites

| Target Crate | Command | Focus Area |
| :--- | :--- | :--- |
| **`j2v-types`** | `cargo test -p j2v-types` | Serde parsing, CSS cascade, UA stylesheet, units, RFC 6902 validator |
| **`j2v-timeline`** | `cargo test -p j2v-timeline` | Nom time parser, DAG cycle detection, relative sync, pace estimation |
| **`j2v-animation`** | `cargo test -p j2v-animation` | Cubic-bezier/spring easings, transforms, Oklab lerp, typing effect |
| **`j2v-layout`** | `cargo test -p j2v-layout` | Taffy Flexbox/Grid conversion, HarfBuzz intrinsic text metrics |
| **`j2v-template`** | `cargo test -p j2v-template` | Template expansion, slots, Rhai sandbox, frame pre-baking |
| **`j2v-audio`** | `cargo test -p j2v-audio` | Symphonia decoders, Rubato FFT resampler, 48kHz mixing, TTS cache |
| **`j2v-render`** | `cargo test -p j2v-render` | Skia painters, shaders, particles, QR codes, parallel worker threads |
| **`j2v-cli`** | `cargo test -p j2v-cli` | CLI argument parsing, time selector resolution, MCP protocol |

### Running Targeted Single Tests
To run a specific test by name across any crate:
```powershell
cargo test -p j2v-timeline -- test_relative_narration_sync
cargo test -p j2v-types -- test_validator
cargo test -p j2v-animation -- test_typing
cargo test -p j2v-template -- test_bake
```

### Running Integration Tests
```powershell
cargo test -p j2v-types --test validator_tests
cargo test -p j2v-template --test template_tests
cargo test -p j2v-render --test parallel_render
```

---

## 7. Engine Coding Conventions & Performance Invariants

When writing code in this repository, strictly adhere to these 9 architectural invariants:

1. **Zero-Allocation Render Loops**:
   - `paint_node` in [`painter.rs`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-render/src/painter.rs) operates on borrowed node references (`&node.attrs`, `node.style.as_ref()`).
   - Do **NOT** clone `Node`, `Style`, or attribute hash maps inside per-frame render routines.
   - For nodes without active property animations (>90% of AST nodes), use the zero-clone fast path.
   - For CSS animations, `evaluate_css_transform_opacity_with_base` handles the transform/opacity channels without cloning `Style`. Parsed animation specs are cached per render thread by animation-style content + fps (`CSS_SPEC_CACHE`), so identical styles are parsed once, not per frame. Keyframes that animate styling channels (color, shadow, filter, etc.) clone the `Style` for the styling evaluator; CSS-only nodes no longer clone attrs. Transform/opacity are never written by that styling path, preventing double application.
2. **Zero Scripting Inside Skia Render Workers**:
   - Never evaluate Rhai expressions or scripts inside parallel Skia draw passes.
   - All scripting dynamics must be resolved at project load time (template expansion) or pre-baked into `BakedNodeFrames` before rasterization.
3. **Thread Safety & Font Locking**:
   - Skia font collections and underlying fontconfig/DirectWrite lookups are **not** thread-safe across parallel workers.
   - Always acquire `fonts::font_lock` when creating or shaping a new `SkParagraph`.
   - Never remove or bypass `fonts::font_lock` to avoid heap corruption (`malloc(): unaligned tcache chunk`).
4. **Strict 48 kHz `f32` Stereo Audio Mix Bus**:
   - The master audio mix bus operates strictly at 48,000 Hz.
   - All input audio streams must be resampled once via Rubato FFT sinc interpolation before entering the mix bus.
5. **Structured Error Handling with `thiserror`**:
   - Library crates (`j2v-types`, `j2v-timeline`, `j2v-layout`, etc.) must use structured error enums derived via `thiserror`.
   - Do **NOT** use `unwrap()`, `expect()`, or `panic!()` in library rendering code paths.
6. **Serde Serialization Invariants**:
   - CamelCase mapping is mandatory: `#[serde(rename_all = "camelCase")]`.
   - Omit default and empty fields: use `#[serde(default, skip_serializing_if = "Option::is_none")]` and `skip_serializing_if = "Vec::is_empty"` or `HashMap::is_empty` to ensure clean JSON output.
7. **Preserve Relative Timeline Contracts**:
   - Never change the parsing grammar or DAG evaluation order of relative time expressions (`triggerBy`, `until:`) without updating test suites in [`crates/j2v-timeline/tests/`](file:///C:REPO_ROOT/orca/j2v-rust/crates/j2v-timeline/tests/).
8. **Ephemeral Test Artifacts Belong in `.j2v/`**:
   - All temporary files, verification frames, test video renders, filmstrips, audio dumps, and scratch JSON specs must reside strictly within `.j2v/` (which is git-ignored).
   - Never commit or leave rendered media files (`.mp4`, `.png`, `.webm`, `.wav`) in the project root, `examples/`, or crate source directories.
9. **Icon Packs Are Vendored and Pinned**:
   - Icon artwork (`crates/j2v-icons/data/icons.pack`) is committed and pinned via `scripts/icons/versions.json`. Never fetch icons at build time or render time.
   - Regenerate with `python scripts/icons/sync.py`; gate drift with `sync.py --check`. The render path stays offline and deterministic.

---

## 8. Common Gotchas & Troubleshooting

1. **`MAX_PATH` / C++ Build Errors on Windows**:
   - Error: `fatal error C1083: Cannot open include file` or `skia-bindings` build failures.
   - Solution: Verify `$env:CARGO_TARGET_DIR = "C:\rust\target"` and `$env:CARGO_HOME = "C:\rust\cargo_home"` are active in the current shell.
2. **Missing `ffmpeg` on PATH**:
   - `j2v validate`, `duration`, `frame`, and `strip` run natively without FFmpeg.
   - `j2v render` requires `ffmpeg` for video muxing. Install via `winget install Gyan.FFmpeg`.
3. **Dynamic Plugin Symbol Resolution**:
   - If `j2v_math.dll` or `j2v_3d.dll` fails to load, verify that the plugin was built with matching Cargo profile flags and ABI compatibility. Check `J2V_RATEX_PLUGIN` (or legacy `J2V_MATH_PLUGIN`) or place `.dll` directly in the target directory next to `j2v.exe`.
4. **Transparent WebM Requirements**:
   - Transparent video output (`--alpha`) **must** output to `.webm` (`libvpx-vp9` with `yuva420p`). MP4 containers cannot carry an alpha channel.
   - Project background must be set to `"transparent"`.
5. **TTS Synthesis Failures**:
   - Sarvam AI requires `SARVAM_API_KEY` in environment or `tts.services.sarvam.apiKey`.
   - Supertonic 3 requires the local daemon running at `http://127.0.0.1:7788/v1` (J2V posts to `/audio/speech`).
   - Narrator nodes need `model="service:model"` or a configured `tts.defaultModel`; list options with `j2v voices --list-languages`.
   - Offline duration calculations fallback automatically to word-count reading pace estimation (`estimate_narrator_duration`).
