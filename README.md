# J2V (Rust + Google Skia)

High-performance native JSON-to-Video renderer implemented in pure Rust, eliminating the browser/Chromium dependency while supporting declarative JSON projects with familiar CSS properties and narration synchronization.

> [!NOTE]
> **Built with AI & Autonomous Agents**: J2V is co-authored and engineered with the extensive help of AI and autonomous coding agents (Claude, Gemini, Antigravity) alongside human developers. It is built from the ground up as an AI-first rendering engine specifically optimized for LLM tool-calling, automated code generation, and agentic workflows.

---

## 🚀 Quickstart: Portable Distribution (Zero Installation)

J2V is distributed as a **portable, zero-dependency archive** for Windows, macOS, and Linux. No Rust compiler, Clang, Ninja, Python, or Visual Studio C++ toolchains are required to run it.

### 1. Extract the Portable Package
Download and extract the archive for your operating system:
- **Windows**: `j2v-v0.1.0-windows-x64.zip`
- **Linux**: `j2v-v0.1.0-linux-x64.tar.gz`
- **macOS**: `j2v-v0.1.0-macos-arm64.tar.gz` (or universal)

The portable package is organized with all required fonts and dynamic extensions:
```
j2v-v0.1.0-windows-x64/
├── j2v.exe                  # Standalone J2V executable
├── extensions/              # Optional dynamic extensions (loaded on demand)
│   ├── j2v_math.dll         # RaTeX math notation extension
│   └── j2v_3d.dll           # 3D animation and glTF model extension
├── assets/
│   └── fonts/               # Zero-copy memory-mapped variable fonts (Google Sans, Noto Mono, CJK, Emoji)
├── examples/                # Self-contained runnable projects
├── docs/                    # Complete offline documentation suite
├── QUICKSTART.md            # Quick reference guide
└── LICENSE                  # J2V Source-Available License & Community Covenant
```

### 2. Immediate 3-Step Verification
Open your terminal in the extracted folder and run:
```bash
# 1. Validate syntax, layout, and timeline references (< 2ms)
./j2v validate examples/showcase.json

# 2. Extract a full 1080p frame snapshot directly to PNG (~150ms)
./j2v frame examples/showcase.json -t 1.0s -o preview.png

# 3. Generate a multi-frame filmstrip contact sheet (~250ms)
./j2v strip examples/showcase.json -n 6 -c 3 -o filmstrip.png
```

> [!NOTE]
> **FFmpeg Requirements**:
> - Inspecting timelines (`inspect`, `duration`), validating syntax (`validate`), patching JSON (`patch`), generating frame previews (`frame`), converting SVG artwork (`svg-to-png`), rendering contact sheets (`strip`), consulting documentation (`docs`, `nodes`, `styles`), and running the MCP pair-programming server (`mcp`) all run **100% natively with zero external dependencies**.
> - Full streaming video rendering (`j2v render`) streams directly to FFmpeg. If you want to render `.mp4` or `.webm` videos, ensure `ffmpeg` is available on your system `PATH`:
>   - **Windows**: `winget install Gyan.FFmpeg`
>   - **macOS**: `brew install ffmpeg`
>   - **Linux**: `sudo apt install ffmpeg` or `sudo dnf install ffmpeg`

---

## 1. Architecture Overview

The native engine is structured into modular workspace crates:


| Crate               | Responsibility                                                                                                                                                                                                                                              |
| :------------------- | :----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **`j2v-types`**     | Serde AST data model (`Project`, `Scene`, `Node`, `Style`), CSS camelCase deserializers, length/color parsers, variable substitution (`${var}`).                                                                                                            |
| **`j2v-css`**       | Load-time CSS compiler (lightningcss), selector matching, `@keyframes` extraction, built-in animation utility classes library.                                                                                                                             |
| **`j2v-timeline`**  | Nom-based grammar parser, topological DAG solver, cycle detection, narration word-count pace estimator, frame query engine (`get_frame_state`).                                                                                                             |
| **`j2v-animation`** | Cubic-bezier and spring easing curves, entrance/exit presets (`fadeIn`, `fadeInUp`, `slideIn`, `zoomIn`, `bounceIn`), CSS transform decomposition, Oklab color interpolation, CSS `@keyframes` runtime evaluation, scene-cut math (eased progress, deterministic procedural masks/slices/drops). |
| **`j2v-layout`**    | Style-to-Taffy converter, Flexbox/Grid computation, bounding box flattening into world coordinates.                                                                                                                                                         |
| **`j2v-template`**  | Reusable components, Rhai scripting sandbox, slot routing, onFrame pre-baking.                                                                                                                                                                               |
| **`j2v-render`**    | Google Skia surface context (`RenderContext`), SkParagraph HarfBuzz/ICU typography, inline styled text (`<b>`, `<i>`), typewriter effect, CSS animation painter (single-pass transform/opacity fast path), image decoder with `object-fit`, shapes, drop shadows, borders, vendored `<icon>` packs via `j2v-icons`. |
| **`j2v-icons`**     | Zero-dependency vendored icon data (lucide, tabler, simple, material — J2VI v1 pack, `scripts/icons/sync.py`). Lookup/search/suggest/`svg()` API used by types (validation), render (paint), and CLI (MCP + `j2v icons`). |
| **`j2v-math`**      | Independent dynamic library extension (`cdylib`) providing native RaTeX/LaTeX equation layout, embedded KaTeX fonts, and DisplayList output for Skia rendering and equation morphing.                                                                     |
| **`j2v-3d`**        | Independent dynamic library extension (`cdylib`) providing hardware-accelerated 3D rendering, geometric primitives, glTF/GLB models, and timeline math animations via WGPU &amp; Kiss3d.                                                                    |
| **`j2v-encoder`**   | In-memory RGBA to PNG image encoder, contact-sheet filmstrip generator (`create_filmstrip`).                                                                                                                                                                |
| **`j2v-audio`**     | Symphonia decode-once cache, rubato single-resample to 48 kHz, equal-power-pan offline mixer (`audio` nodes, `video` audio, project `audio[]` tracks).                                                                                                      |
| **`j2v-cli`**       | Standalone unified CLI (`j2v`) with commands for timeline inspection, single-frame PNG rendering, filmstrip generation, and streaming MP4 video rendering.                                                                                                  |
| **`j2v-server`**    | Standalone HTTP microservice (`j2v-server`) with streamable MCP over HTTP, asynchronous job queue, child process isolation, watchdog timeout, TTL artifact cleaner, and web dashboard.                                                                       |
| **`j2v-editor-core`** | Interactive editor engine crate and C-ABI dynamic library (`j2v_editor_core.dll`) providing session state, sub-8ms Skia frame rendering, DAG spatial hit-testing, and RFC 6902 patch history.                                                                 |


---

## 2. 🎬 J2V Video Studio (Desktop Visual / GUI Editor)

> [!WARNING]
> **Status: Experimental, Untested & Preview-Only**:
> J2V Studio is currently in an early experimental stage and is **untested**. At this time, its **only functional purpose is to preview the video before rendering**. Other visual editing features (such as interactive timeline manipulation, canvas transform gizmos, asset managers, and visual property editing) are either incomplete, non-functional, or may not work properly. For production validation, inspection, and rendering, always use the battle-tested standalone CLI (`j2v`) or native MCP server.

**J2V Studio** (`apps/j2v_studio`) is an experimental desktop companion for J2V projects built with **Flutter Desktop** and powered by the native Rust engine (`j2v-editor-core`):

- **Sub-8ms Near-Real-Time Preview**: Direct GPU-backed texture rendering via Google Skia with zero IPC overhead.
- **Interactive Playback & Scrubbing**: Fluid 60 FPS playback, continuous playhead scrub slider, frame stepping (`Left`/`Right`), and loop mode.
- **Interactive Canvas Viewport**: Centered canvas with smooth zoom (Fit, 25% to 200%) and pan controls.
- **Diagnostics & HUD**: Timecode display (`MM:SS.ms`), scene badge, frame counter, and real-time render latency indicator.
- **Extensible Multi-Phase Architecture**: Roadmap covers outliner tree, dynamic DAG timeline, canvas transform gizmos, asset manager, and video render dialog (see [`editor-plan/`](./editor-plan/)).

### Launching the Studio App

```powershell
# 1. Build the native engine dynamic library
$env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"
cargo build -p j2v-editor-core

# 2. Run the desktop studio app via Flutter
cd apps/j2v_studio
flutter run -d windows
```

Or run the compiled standalone Windows executable directly:
```powershell
& "apps\j2v_studio\build\windows\x64\runner\Debug\j2v_studio.exe"
```

---

## 3. CLI Tools &amp; Usage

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
| **`svg-to-png`** | Direct static SVG rasterization for agent previews | File or stdin input, intrinsic/explicit sizing, transparent background, no project or FFmpeg     |
| **`strip`**    | Contact sheet / filmstrip generator                  | Distinct frame cards with crisp 1px borders &amp; timecode footer bars to prevent background bleed |
| **`render`**   | Stream-render complete MP4 or transparent WebM video | Direct in-memory pipe to FFmpeg, multithreaded rendering, sample-accurate audio mix                |
| **`duration`** | Instant video duration calculator                    | Resolves DAG, transitions, and audio duration in &lt; 1ms                                          |
| **`inspect`**  | Timeline DAG structure inspector                     | Dumps resolved scene timelines, node intervals, and transitions                                    |
| **`bundle`**   | Modular project bundler                              | Resolves external scene `$ref` pointers into a single consolidated JSON                           |
| **`split`**    | Monolithic project splitter                          | Splits scenes into modular JSON files referenced with `$ref`                                       |
| **`mcp`**      | Model Context Protocol server                        | Native stdio MCP server for pair-programming with AI agents (Cursor, Claude, Antigravity)          |
| **`docs`**     | Embedded interactive documentation                   | Search (`docs search`), list (`docs list`), or view (`docs show <id>`) without a browser           |
| **`nodes`**    | 54-tag node vocabulary reference                     | Category lists (`nodes list`) and tag specifications (`nodes show <tag>`)                          |
| **`styles`**   | CSS style property guide                             | Fast reference for all 165+ supported CSS properties (`styles list`, `styles show <prop>`)          |
| **`skill`**    | Agent skill stub installer                           | Installs specialized agent skills (`j2v-video-author`, `j2v-rhai-templates`)                       |
| **`voices`**   | Text-to-speech voice catalog                         | Lists available neural TTS voices from the configured service catalog                                    |
| **`config`**   | Service configuration & credentials                  | Manage TTS service entries, aligner keys, endpoints, and `defaultModel`/`defaultVoice` globally or per-project            |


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

# Render frame with spatial inspect overlay (safe zones, 3D gizmos, node bounding boxes)
j2v frame project.json -t 2.0s --inspect-overlay -o inspect.png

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

# Optional hardware decoding for video sources (auto, d3d11va, vaapi, videotoolbox, cuda)
j2v render project.json -o output.mp4 --hwaccel auto

# Transparent WebM (VP9 + alpha channel)
j2v render project.json -o output.webm --alpha
```

Rendering is frame-parallel: every frame is rasterised on its own core
and handed to the encoder in timeline order. Set `J2V_PROFILE=1` to print
a per-stage timing breakdown (`threads`, `encoder`, `decode`, `raster`, `3d`, `readback`, `pipe`).

#### Hardware Encoding & Decoding (`--encoder`, `--hwaccel`)

- **`--encoder`** (`software` default, `auto`, `qsv`, `nvenc`, `amf`, `videotoolbox`, `vaapi`; or `J2V_ENCODER` env var):
  - `software` uses CPU `libx264` and remains the default for deterministic quality and throughput.
  - `auto` probes hardware encoders with a real 2-frame test encode in platform-preferred order (`nvenc -> qsv -> amf` on Windows, `videotoolbox` on macOS, `nvenc -> vaapi -> qsv` on Linux) and falls back to `libx264` if none succeed.
  - Explicit hardware encoders (`qsv`, `nvenc`, `amf`, `videotoolbox`, `vaapi`) fail fast with a diagnostic message if the hardware encoder is unavailable.
  - `--crf` (0–51) and `--preset` are automatically mapped to each vendor's rate-control and preset parameters (`-global_quality` for QSV, `-cq` + `p1..p7` for NVENC, `-qp_i/-qp_p` + `speed/balanced/quality` for AMF, `-q:v` for VideoToolbox, `-qp` for VAAPI). Use `--encoder-preset` to override the vendor preset directly.
  - `--alpha` always uses software `libvpx-vp9` (`yuva420p`) because hardware VP9 encoders do not carry an alpha plane.
- **`--hwaccel`** (`none` default, `auto`, `d3d11va`, `vaapi`, `videotoolbox`, `cuda`; or `J2V_HWACCEL` env var):
  - Enables FFmpeg hardware decoding for `video` nodes and automatically falls back to software decoding if hardware initialization or frame extraction fails.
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

### 6. `j2v duration` &amp; `j2v inspect` — Instant DAG Timeline Diagnostics

Solves the Directed Acyclic Graph (DAG) for all scene transitions, relative narration triggers, audio offsets, and dynamic bounds in sub-millisecond time (&lt; 2ms) without rasterizing any pixels.

```bash
# Calculate exact project duration and per-scene breakdown
j2v duration project.json

# Dump complete timeline DAG structure, active intervals, and node dependencies
j2v inspect project.json

# Machine-readable timeline inspection output
j2v inspect project.json --json
```

---

### 7. `j2v mcp` — Model Context Protocol for AI Pair Programming

J2V includes a built-in stdio-based Model Context Protocol (MCP) server. When hooked up to AI assistants (Claude Desktop, Cursor, Antigravity, OpenCode), the AI can natively validate specs, extract visual verification keyframes, check duration, query CSS styles, and render filmstrips during code generation.

```bash
# Start MCP server over stdio (file-editing tools disabled by default for coding agents)
j2v mcp
# or:
j2v --mcp

# Enable workspace file-editing/patching tools (for remote/sandboxed agents):
j2v mcp --enable-file-tools
# or set environment variable:
export J2V_ENABLE_FILE_TOOLS=true
```

> [!NOTE]
> **Streamlined Tool Surface for Coding Agents**:
> By default, workspace file editing and patching tools (`patch_project`, `write_project_file`, `batch_write_project_files`, `patch_project_file`, `delete_project_file`, `read_project_file`) are hidden from MCP.
> Coding agents already have native filesystem capabilities (`write_file`, `edit_file`, `read_file`), so keeping redundant file tools disabled saves context tokens and prevents tool confusion. Pass `--enable-file-tools` to re-enable them for remote or web agents.

#### MCP Integration Configuration

**1. Local Stdio Mode (`j2v mcp`)**:

*Claude Desktop (`claude_desktop_config.json`)*:
```json
{
  "mcpServers": {
    "j2v": {
      "command": "C:\\path\\to\\j2v.exe",
      "args": ["mcp"]
    }
  }
}
```

*Cursor (`Settings -> Features -> MCP -> Add New MCP Server`)*:
- **Name**: `j2v`
- **Type**: `command`
- **Command**: `C:\path\to\j2v.exe mcp`

**2. Remote Streamable HTTP Mode (`j2v-server`)**:
For team servers, cloud containers, or remote agents connecting over LAN/Internet with authentication and task queuing:

*Cursor / Windsurf / Antigravity Remote MCP*:
- **Name**: `j2v-server`
- **Type**: `sse` / `http`
- **URL**: `http://127.0.0.1:8080/mcp`
  (authenticate with `Authorization: Bearer <JWT from your OIDC provider>`
  or `Authorization: Bearer <J2V_API_KEY>`)
- Full OIDC setup (Pocket ID, Keycloak, ...):
  [`docs/how-to/configure-oidc-pocket-id.md`](docs/how-to/configure-oidc-pocket-id.md)
- *Note*: If remote agents need workspace file editing tools, start `j2v-server` with `--enable-file-tools` or `J2V_ENABLE_FILE_TOOLS=true`.

---

### 8. `j2v-server` — HTTP Microservice, Asynchronous Queue & Web Dashboard

For production deployments, AI agent swarms, and shared environments, J2V includes `j2v-server` — a lightweight, zero-node HTTP service built on Axum and Tokio.

It solves three critical production challenges:
1. **Asynchronous Long-Running Renders**: Never blocks HTTP connections or timeouts during 10-minute 4K renders. Exposes a declarative 2-tool pattern:
   - `start_render` / `submit_render_job`: Enqueues the job and immediately returns `{ jobId, status: "queued", queuePosition: 1 }`.
   - `get_render_status` / `check_render_job`: Checks progress (`0.0`–`1.0`), elapsed time, render FPS, and provides a direct `/artifacts/:id/video.mp4` download link once completed.
   - `cancel_render`: Aborts in-flight or queued jobs on demand.
2. **Process Isolation & Watchdog Protection**: Each render runs in an isolated child process. Heavy FFmpeg or Skia encoding cannot crash or starve the web server. Configurable watchdog timers terminate hung renders automatically.
3. **Queue Throttling & Artifact Retention (TTL)**: Limits concurrent encodes (e.g. max 2 renders) with FIFO queueing, and automatically purges old output artifacts after a configurable TTL (e.g. 2 hours).

```bash
# Launch the server with auth and 2 worker slots
j2v-server --port 8080 --concurrency 2 --api-key secret123 --ttl-hours 2

# Access the built-in dark dashboard:
# http://127.0.0.1:8080/ui
```

#### Built-in Web UI & Dashboard
Navigate to `http://localhost:8080/ui` in any browser:
- **Live Statistics**: Total, active, queued, and completed jobs, uptime, and worker concurrency.
- **Queue Monitor**: Real-time progress bars, elapsed timers, status badges (Queued, Rendering, Completed, Failed, Cancelled).
- **Interactive Player**: In-browser video playback modal for completed renders.
- **Asset Manager**: Browse uploaded image, audio, font, and video assets with one-click path copying (`assets/<filename>`) and drag-and-drop file uploader.
- **Job Submitter**: Submit JSON project specs or paths directly with live validation.
- **Key Authentication**: Sign in via your OIDC provider (Pocket ID, Keycloak,
  ...) — viewers can monitor, admin-group members can submit/cancel/upload.
  API-key-only servers offer a break-glass key login instead.

#### REST API Reference

| Endpoint | Method | Description |
| :--- | :--- | :--- |
| `/health` | `GET` | Health check & queue depth probe (unauthenticated) |
| `/ui` | `GET` | Interactive monitoring web dashboard (OIDC session login) |
| `/mcp` | `POST` / `GET` | Standard Streamable HTTP Model Context Protocol (SSE) endpoint |
| `/api/stats` | `GET` | Server uptime, active workers, completed/failed job metrics |
| `/api/jobs` | `GET` | List all recent jobs with status, duration, and video URLs |
| `/api/jobs` | `POST` | Enqueue a new render task (`{ project }` or `{ projectPath }`) |
| `/api/jobs/:id` | `GET` | Poll specific job progress, status, and download links |
| `/api/jobs/:id/cancel` | `POST` / `DELETE` | Cancel an in-flight or pending job |
| `/api/assets` | `GET` | List all uploaded project assets (name, size, MIME type, URL) |
| `/api/assets` | `POST` | Upload an asset via JSON payload (`{ filename, contentBase64 }` or `{ filename, contentText }`) |
| `/api/assets/upload` | `POST` | Upload files via standard `multipart/form-data` |
| `/api/assets/{*path}` | `DELETE` | Delete an uploaded asset |
| `/assets/{*path}` | `GET` | Static asset streaming (unauthenticated, images, audio, video) |
| `/artifacts/:id/:file` | `GET` | Stream or download generated MP4/WebM video artifacts |

**Authentication**:
J2V Server is an OAuth 2.1 Resource Server — MCP/API clients send
`Authorization: Bearer <JWT>` from your OIDC provider (strict audience check
against the MCP URL), and the dashboard uses OIDC session login. `J2V_API_KEY`
remains as break-glass full access via header:
- Header: `x-api-key: YOUR_KEY`
- Header: `Authorization: Bearer YOUR_KEY`
- Query-string keys (`?key=`) are no longer accepted.
- See [`docs/how-to/configure-oidc-pocket-id.md`](docs/how-to/configure-oidc-pocket-id.md).

#### Uploading Video Assets for Remote Renders

When rendering remotely via HTTP or MCP, upload assets first so they can be referenced directly in project JSON:

```bash
# 1. Upload via curl (API key header, or Bearer JWT in OIDC mode)
curl -X POST "http://localhost:8080/api/assets/upload" \
  -H "x-api-key: secret123" \
  -F "file=@logo.png"

# 2. Reference in project.json:
# "attrs": { "src": "assets/logo.png" }

# 3. Or upload via MCP tool call:
# tool: "upload_asset"
# arguments: { "filename": "logo.png", "contentBase64": "..." }
```

#### Docker, Coolify & Dokploy Deployment

Run the complete production J2V stack—including the rendering server, **Supertonic 3** multilingual neural TTS daemon, and **MMS Forced Aligner** for word-level sync:

##### 1. One-Click Self-Hosting (Coolify & Dokploy)

J2V includes a production-ready [`docker-compose.yml`](file:///C:REPO_ROOT/orca/j2v-rust/docker-compose.yml) and [`.env.example`](file:///C:REPO_ROOT/orca/j2v-rust/.env.example) configured for **Coolify** and **Dokploy**:

1. **Create Application**: In Coolify or Dokploy, select **Docker Compose** as the deployment source and link this repository (`https://github.com/hardik-choudhary/j2v-rust`).
2. **Environment Variables**: Dokploy and Coolify automatically detect `.env.example`. Configure your desired settings:
   - `J2V_API_KEY`: *(Optional)* Break-glass shared secret for local CLI/emergency access via `x-api-key` header or `Authorization: Bearer`. See `docs/how-to/configure-oidc-pocket-id.md` for OIDC authentication.
   - `SUPERTONIC_ENDPOINT`: `http://supertonic:7788/v1` (points to internal Supertonic container; J2V posts to `/audio/speech`).
   - `J2V_ALIGN_MODE`: `auto` (automatically runs forced alignment when `@word:` timeline anchors are used; set to `off` to disable).
   - `J2V_ALIGN_ENDPOINT`: `http://aligner:7799/align` (points to internal MMS Aligner container).
   - `SARVAM_API_KEY`: *(Optional)* API key for Sarvam AI Indic voices (Hindi, Tamil, etc.).
   - `HF_TOKEN`: *(Optional)* Hugging Face access token for accelerated model cache downloads.
3. **Deploy**: Hit **Deploy**. Coolify/Dokploy routes your public domain directly to `j2v-server:8080` via Traefik.
   - `j2v-server`: Web dashboard (`/ui`), Streamable MCP SSE (`/mcp`), Asset manager (`/api/assets`), and render worker pool.
   - `supertonic` & `aligner`: Private backend microservices on `j2v-network` (never exposed to the public internet).

##### 2. Local Docker Compose

```bash
# Copy template environment variables
cp .env.example .env

# Spin up all 3 services with persistent volumes
docker compose up -d

# Check health and service logs
docker compose ps
docker compose logs -f j2v-server
```

The Docker stack automatically provides:
- **Persistent Storage**:
  - `j2v-data` volume: Persists rendered videos (`/app/data/artifacts`) and uploaded project assets (`/app/data/assets`).
  - `j2v-hf-cache` volume: Persists Hugging Face neural weights across container rebuilds.
- **Embedded Healthchecks**: Monitored endpoints (`/health` for J2V server and Aligner, `/docs` for Supertonic).
- **Internal Service Mesh**: `j2v-network` bridge routing internal traffic without exposing TTS or Aligner ports publicly unless desired.

> Running only the backend TTS / aligner services for a natively built `j2v`? See [`services/README.md`](services/README.md) — it covers profiles, published host ports, WSL access, and wiring the CLI to them.

---

### 9. `j2v bundle` &amp; `j2v split` — Modular Scene Management

Manage large multi-scene projects cleanly:

```bash
# Split a monolithic project.json into modular per-scene files referenced via "$ref"
j2v split monolithic.json -o ./scenes/

# Bundle modular scene files back into a standalone monolithic project.json
j2v bundle project.json -o bundled_project.json
```

---

### 9. Interactive Documentation &amp; Agent Tools (`docs`, `nodes`, `styles`, `skill`)

Query J2V's built-in single-source technical documentation directly from your terminal without opening a browser:

```bash
# Search documentation for keywords (ranked search)
j2v docs search "spring easing"

# View complete catalog of documentation pages
j2v docs list

# View documentation for a specific node or tag
j2v nodes list
j2v nodes show terminal

# Inspect CSS property definitions and supported values
j2v styles list
j2v styles show transform

# Install AI agent skill stubs (j2v-video-author, j2v-rhai-templates)
j2v skill install
```

---

### 10. `j2v config` — Service Configuration & Credentials

Manage API keys, endpoints, and models for TTS services (Sarvam AI, OpenAI-compatible endpoints, ElevenLabs) and Forced Aligner services using persistent JSON configuration files:

```bash
# 1. Initialize a starter configuration file
j2v config init           # global config (~/.j2v/config.json or %APPDATA%\j2v\config.json)
j2v config init --local   # local project config (.j2v/config.json)

# 2. Configure TTS and Aligner services
j2v config set tts.services.sarvam.apiKey "sk_live_1234567890abcdef"
j2v config set tts.services.supertonic-local.baseUrl "http://127.0.0.1:7788/v1"
j2v config set align.endpoint "http://127.0.0.1:8000/align"
j2v config set tts.defaultModel "supertonic-local:supertonic-3"

# 3. Inspect configuration
j2v config list           # prints active settings (sensitive keys are masked)
j2v config list --json    # machine-readable JSON for agents
j2v config get tts.services.sarvam.apiKey # outputs masked: sk_l****cdef (pass --reveal for plaintext)
j2v config path           # displays locations and existence of global and local config files

# 4. Remove a setting
j2v config unset tts.services.sarvam.apiKey

# 5. Use an explicit config file for rendering or voice inspection
j2v render project.json --config custom-config.json -o output.mp4
j2v voices --language hi --config custom-config.json
```

For complete schema details and key aliases, see [`CONFIG.md`](CONFIG.md).

---

### 11. `j2v studio` — Visual Desktop Preview & Hot-Reload

Connects the Flutter-based J2V Studio GUI to a project with instant hot-reloading on JSON file save, or provides immediate headless visual inspector alternatives when running in headless or agent environments:

```bash
j2v studio project.json
```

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
  - Standalone SVG previews: native `svg-to-png` CLI and `preview_svg` MCP tool rasterize static SVG files or inline markup directly to PNG, preserving transparency and avoiding wrapper projects or FFmpeg.
  - Shapes: circles, ovals, rectangles, lines, and SVG paths (`<path d="...">`).
  - Icons (`icon`): vendored packs (lucide, tabler outline+filled, simple-icons brands, material symbols outlined+rounded+sharp) — `<icon set="lucide" name="terminal" size="24" color="${accent}" />` with `search_icons` / `get_icon` / `preview_icons` MCP tools and `j2v icons` CLI. See `examples/icons-showcase.json`.
- **QR Codes (`qrcode`):**
  - ISO/IEC 18004 encoding via the `qrcode-generator` crate (matrix only, pulled in with `default-features = false, features = ["qr"]` so it adds **zero** transitive dependencies).
  - Every visual detail is drawn by j2v with Skia primitives — no SVG string, no per-frame parse: 6 body-module shapes (`square`, `rounded`, `dots`, `extra-rounded`, `classy`, `classy-rounded`), 4 finder-ring shapes and 4 finder-dot shapes (`cornersSquareType` / `cornersDotType`), independent `dotsColor` / `cornersColor` / `backgroundColor` (omit or use `transparent` for none), and a `margin` quiet zone of 0–16 modules.
  - `logo` overlays a centred image (relative path, URL, or `data:` URI) with a contrast backdrop; `logoSize` 0.05–0.5 and `logoMargin` 0–0.2 control it. Because a logo destroys recoverable modules, setting `logo` silently raises `errorCorrection` to `H` when the level is `L`, `M` or unset.
  - `errorCorrection` accepts `L` / `M` / `Q` / `H` (default `M`). Encoded symbols are memoized in a `QrMatrixCache` keyed by payload + level, so repeated frames cost nothing.
  - Symbol output is byte-for-byte parity with the TypeScript `qrcode` node. See `examples/qrcode-node-demo.json` (6 scenes, 47 codes, every option labeled on screen) — regenerate with `python3 examples/generate_qrcode_demo.py`.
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
  - Cover reveals: `inkDrop` (paint drop falls, then expands to fullscreen; `color` for the drop + rim), `blockReveal` (heading-height band sweeps in, expands to fullscreen, slides off; `color`). See `examples/animations/` for runnable demos.
  - During a cut both scenes render to reused scratch surfaces and composite once; steady-state frames keep the direct-draw fast path. All procedural noise is seeded (`seed` param, default hashes the scene id) so renders are reproducible. See `examples/transition-showcase.json` (all presets) and `examples/transition-demo.json` + `examples/assets/transition-demo.mp4` (45s demo covering every preset and option, labeled on screen).
- **Persistent Overlay Nodes (`overlays: []`):**
  - Project-level visual elements (watermarks, brand logos, lower-third speaker badges, persistent progress bars, HUDs) that render on top of all scenes and persist across scene transitions.
  - Floats above scene cuts and transitions (wipes, dissolves, glitches, slides) without distortion or cutting.
  - Untimed overlays automatically default to `0.0s` start and span the full `total_duration` of the project.
  - Supports dynamic scene anchors (`start: "scene_b@start + 0.5s"`, `duration: "until:scene_b@end"`), entrance/exit animations (`animationIn`, `animationOut`), and pre-warmed Taffy layout caching for zero per-frame allocation.
  - See [`docs/reference/project-schema.md`](docs/reference/project-schema.md#overlays) and [`examples/overlay-showcase.json`](examples/overlay-showcase.json).
- **Lossless-until-encode Audio:**
  - `audio` nodes + `video` audio streams + project-level `audio[]` tracks, each with `start`, `duration`, `volume`, `loop`, `offset`, `pan`, `muted` (`playbackRate` on nodes).
  - Symphonia decode-once (WAV/MP3/AAC/OGG/FLAC/ALAC), single rubato FFT resample to 48 kHz, `f32` mix bus with equal-power panning, one final AAC encode (`-b:a 320k` default, `-c:v copy` so video is untouched by the audio mux).
  - Procedural UI SFX via `attrs.sfx` (`click`, `pop`, `tick`, `typing`, `whoosh`, `chime`, `success`, `error`, `thud`, `shutter`, `swoosh`, `ding`, `riser`, `notification`, `keypress`) — deterministic offline synthesis, no files; `syncTo` aligns typing ticks to code reveals. Audition: `j2v sfx list` / `j2v sfx preview whoosh` (MCP: `list_sfx` / `preview_sfx`).
- **Mathematical Notation (`math`):**
  - Powered by [RaTeX](https://github.com/erweixin/RaTeX) with LaTeX syntax and embedded KaTeX fonts.
  - Packaged as an independent dynamic extension (`libj2v_math.so` / `j2v_math.dll` / `libj2v_math.dylib`) loaded at runtime via `libloading` on demand. The core `j2v` binary has **zero** static or dynamic link-time dependencies on RaTeX.
  - Static equations are cached as Skia pictures. `mathStates` plus animated `mathState` morph matching glyphs, fraction bars, rectangles, and compatible paths.
  - Supports `style.objectFit` (`"contain"`, `"cover"`, `"fill"`, `"none"`), CSS styling (`color`, `fontSize`, `backgroundColor`, `borderRadius`, `padding`, `border`), and intrinsic Taffy layout measurements.
  - Resilient fallback: renders a stylized card if the dynamic extension is not installed or if an equation contains syntax errors. The legacy `typst` tag remains an alias for `math`, but uses RaTeX/LaTeX syntax.
  - See [`docs/reference/nodes/math-and-3d.md`](docs/reference/nodes/math-and-3d.md) and [`examples/ratex-math-demo.json`](examples/ratex-math-demo.json).
- **3D Animation &amp; Models (`3d`):**
  - Hardware-accelerated offscreen 3D rendering pipeline powered by WGPU and Kiss3d.
  - Packaged as an independent dynamic extension (`libj2v_3d.so` / `j2v_3d.dll` / `libj2v_3d.dylib`) loaded at runtime on demand. The core `j2v` binary has **zero** static or dynamic link-time dependencies on Kiss3d or WGPU.
  - **True Alpha Transparency**: Headless offscreen render targets preserve alpha channels, seamlessly blending 3D objects over Skia 2D gradient backdrops, frosted glassmorphism cards, and text layers.
  - **Procedural Timeline Math Animations**: Evaluates dynamic mathematical expressions in rotation and position (`sin(time * N)`, `cos(time * N)`, `time * 60`) per frame.
  - **Declarative Primitives &amp; glTF/GLB Models**: Supports cubes, spheres, cylinders, cones, custom triangle meshes, and external `.glb`/`.gltf` model files with skeletal animation timeline synchronization.
  - Resilient fallback: renders an isometric 3D wireframe preview card if the extension is missing or unaccelerated.
  - See [`docs/reference/nodes/math-and-3d.md`](docs/reference/nodes/math-and-3d.md) and [`examples/3d-demo.json`](examples/3d-demo.json).
- **Custom Shaders & GL-Transitions (`shader`):**
  - Native Google Skia `SkRuntimeEffect` fragment shader pipeline executing custom WebGL / Shadertoy GLSL and open **GL-Transitions**.
  - 25 curated open-source GL-Transitions built right into the engine (`ripple`, `burn`, `dreamy`, `crosszoom`, `swirl`, `morph`, `wind`, `circlecrop`, `doomScreen`, etc.), alongside custom `.glsl` file or inline GLSL authoring.
  - Standard uniforms automatically bound (`iResolution`, `iTime`, `iTimeDelta`, `iFrame`, `progress`, `iMouse`, `iChannel0..3`).
  - See [`docs/reference/nodes/graphics-and-fx.md`](docs/reference/nodes/graphics-and-fx.md), [`docs/reference/scene-transitions.md`](docs/reference/scene-transitions.md), and [`examples/shader-showcase.json`](examples/shader-showcase.json).
- **Deterministic 2D Particles (`particles`):**
  - Pure Mulberry32 PRNG mathematical simulation strictly mirroring the JavaScript engine for 100% frame-scrubbing repeatability.
  - 5 built-in presets (`confetti`, `sparkles`, `snow`, `embers`, `bubbles`), burst &amp; continuous emission, directional physics (angle, spread, gravity, wind, sway), and custom shapes (`rect`, `circle`).
  - See [`docs/reference/nodes/graphics-and-fx.md`](docs/reference/nodes/graphics-and-fx.md) and [`examples/particles-demo.json`](examples/particles-demo.json).
- **Interactive Terminal Emulator (`terminal`):**
  - Simulated human typing workflows, asciicast `.cast` replay streams, macOS window chrome with traffic light controls, bundled `Noto Sans Mono` variable typography, and full 16/256/24-bit Truecolor ANSI formatting.
  - See [`docs/reference/nodes/code-and-terminal.md`](docs/reference/nodes/code-and-terminal.md) and [`examples/terminal-demo.json`](examples/terminal-demo.json).
- **HTML Vocabulary &amp; Block Semantics:**
  - **Tables (`table`)**: Full table model support (`thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, `caption`, `colgroup`, `col`) with auto/fixed column sizing, cell spanning (`colspan`, `rowspan`), borders, and padding. Note: `col` `span` is inert in the native engine; column spanning should be specified via `colspan` on cell elements (`th` / `td`).
  - **Horizontal Dividers (`hr`)**: Paints a full-width divider bar according to border and background styling.
  - **Lists (`ul`, `ol`, `li`)**: Render as vertical block containers. Automatic bullets and numbering are omitted in the offline renderer; apply custom indentation or explicit prefix text if markers are desired.
  - **Emphasis Blocks (`strong`, `em`)**: Render as block text containers without automatic font weight/style overrides (specify `style.fontWeight: 700` or `style.fontStyle: "italic"` on the block, or use inline markup spans `<strong>...</strong>` / `<em>...</em>` inside text content).
  - **Implement-on-Demand Tags**: Tags outside the supported 54-tag vocabulary (such as `pre`, `blockquote`, `figure`, `figcaption`, `section`, `br`, `void`) intentionally emit validation warnings as part of the deliberate implement-on-demand backlog.

### Documentation Suite (docs/)

The documentation is organized following the [Diátaxis framework](https://diataxis.fr/) across four structured quadrants. Visit the complete [Documentation Portal (docs/README.md)](docs/README.md):

| Quadrant | Purpose | Key Documentation Guides |
| :--- | :--- | :--- |
| **Tutorials** | Learning-oriented step-by-step lessons | [01. Getting Started](docs/tutorials/01-getting-started.md) · [02. Narration & Sync](docs/tutorials/02-narration-and-sync.md) · [03. Components & Templates](docs/tutorials/03-components-and-templates.md) |
| **How-To Guides** | Problem-oriented recipes solving practical goals | [Speech-Visual Sync](docs/how-to/sync-animations-to-speech.md) · [Google & Custom Fonts](docs/how-to/use-google-and-custom-fonts.md) · [Audio & Music Mixing](docs/how-to/project-level-audio-and-music.md) · [Reusable Templates](docs/how-to/create-reusable-templates.md) · [Rhai Frame Dynamics](docs/how-to/script-frame-dynamics-rhai.md) · [Scene Transitions](docs/how-to/configure-scene-transitions.md) · [3D Models & Primitives](docs/how-to/render-hardware-accelerated-3d.md) · [RaTeX Math](docs/how-to/render-ratex-math-formulas.md) · [JSON Patching](docs/how-to/surgical-json-patching.md) |
| **Reference** | Information-oriented technical machinery | [Project Schema](docs/reference/project-schema.md) · [Timeline Grammar](docs/reference/timeline-grammar.md) · [CSS Styles (165+ properties & CSS Animations)](docs/reference/css-styles.md) · [Animation Presets & Easings](docs/reference/animation-presets-easings.md) · [Scene Transitions](docs/reference/scene-transitions.md) · [Audio Mix Bus & TTS](docs/reference/audio-and-tts.md) · [Fonts & Typography](docs/reference/fonts-and-typography.md) · [CLI & MCP Server](docs/reference/cli-and-mcp.md) · [Templates](docs/reference/templates.md) · [Rhai Scripting](docs/reference/rhai-scripting.md) · [Frame Dynamics](docs/reference/frame-dynamics.md) · [Dynamic Plugins](docs/reference/dynamic-plugins.md) |
| **Node Catalog** | All 54 tags across 9 dedicated categories | [Nodes Catalog Overview](docs/reference/nodes/README.md) · [Typography](docs/reference/nodes/typography.md) · [Containers](docs/reference/nodes/containers.md) · [Tables](docs/reference/nodes/tables.md) · [Code & Terminal](docs/reference/nodes/code-and-terminal.md) · [Data Display](docs/reference/nodes/data-display.md) · [Graphics & FX](docs/reference/nodes/graphics-and-fx.md) · [Math & 3D](docs/reference/nodes/math-and-3d.md) · [Media & Audio](docs/reference/nodes/media.md) · [Interactive & Cues](docs/reference/nodes/interactive-and-cues.md) |
| **Explanation** | Understanding-oriented architecture & design | [Engine Architecture](docs/explanation/architecture.md) · [Narration DAG Solver](docs/explanation/narration-dag-solver.md) · [Template Expansion & Baking](docs/explanation/template-expansion-and-baking.md) · [48kHz Audio Pipeline](docs/explanation/audio-pipeline.md) · [Parallel Rasterization & YUV](docs/explanation/parallel-rendering-and-yuv.md) |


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


Ensure the **Rust toolchain** (1.80+ or latest stable; required by RaTeX 0.1.16) is installed via [rustup.rs](https://rustup.rs/):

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
# 1. Build the core j2v CLI (standalone, decoupled from RaTeX & 3D)
cargo build -p j2v-cli                  # Debug build
cargo build --release -p j2v-cli        # Release build (target/release/j2v)

# 2. Build the optional dynamic math extension (RaTeX + embedded KaTeX fonts)
cargo build -p j2v-math                 # Debug cdylib
cargo build --release -p j2v-math       # Release cdylib (target/release/libj2v_math.so or j2v_math.dll)

# 3. Build the optional dynamic 3D animation extension (WGPU + Kiss3d)
cargo build -p j2v-3d                   # Debug cdylib
cargo build --release -p j2v-3d         # Release cdylib (target/release/libj2v_3d.so or j2v_3d.dll)

# 4. Or compile and package everything into a portable distribution with one command:
# Windows (PowerShell):
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# Linux / macOS (Bash):
./scripts/package.sh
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

When encountering extension nodes (`math`, `typst`, `3d`), `j2v` searches for the respective dynamic library at runtime in the following locations:

1. Environment variables (`J2V_RATEX_PLUGIN`, legacy `J2V_MATH_PLUGIN`, `J2V_3D_PLUGIN`) for explicit override paths.
2. Directly next to the `j2v` executable (`<exe_dir>/libj2v_math.so`, `<exe_dir>/libj2v_3d.so`).
3. An `extensions/` or `plugins/` directory next to the executable (`<exe_dir>/extensions/`).
4. Working directory or build target folders (`./target/release/`, `./target/debug/`).

If an extension is not found, `j2v` renders a styled fallback card without crashing or aborting the video render.

---

## 5. Packaging &amp; Distribution Guide

### Distribution Package Anatomy

To ensure 100% rendering fidelity (text, code, CJK, symbols, math, 3D models, and emoji) across clean systems without requiring users or OSes to preinstall dependencies, the distribution package bundles fonts, dynamic extensions, documentation, and ready-to-run examples:

```
j2v-v0.1.0-<platform>-<arch>/
├── j2v                      # Standalone CLI binary (j2v.exe on Windows)
├── extensions/              # Optional dynamic C-ABI extensions
│   ├── libj2v_math.so       # RaTeX math formula extension (or j2v_math.dll / .dylib)
│   └── libj2v_3d.so         # WGPU/Kiss3d 3D animation extension (or j2v_3d.dll / .dylib)
├── assets/
│   └── fonts/               # Bundled variable & fallback fonts (~70 MB)
│       ├── Google_Sans/     # UI & text typography (Variable: GRAD,opsz,wght)
│       ├── Noto_Sans_Mono/  # Code & monospace typography (Variable: wdth,wght)
│       ├── Noto_Sans_JP/    # Japanese CJK fallback
│       ├── Noto_Sans_KR/    # Korean CJK fallback
│       ├── Noto_Sans_SC/    # Simplified Chinese CJK fallback
│       ├── Noto_Sans_TC/    # Traditional Chinese CJK fallback
│       ├── Noto_Sans_Symbols/   # Technical & math symbols
│       ├── Noto_Sans_Symbols_2/ # Miscellaneous pictographs & arrows
│       └── Noto_Color_Emoji/    # Full color emoji glyphs
├── examples/                # Curated self-contained demo projects
│   ├── showcase.json
│   ├── ratex-math-demo.json
│   ├── 3d-demo.json
│   ├── rich-code-demo.json
│   └── ...
├── docs/                    # Complete offline documentation suite
├── QUICKSTART.md            # Quick reference guide
├── README.md                # Engine overview & specifications
├── licenses/                # RaTeX MIT and KaTeX SIL OFL notices
├── THIRD_PARTY_LICENSES.md  # Complete third-party attribution
└── LICENSE                  # J2V Source-Available License
```

> **Zero-Copy Memory-Mapped Font Loading**:
> Font files are loaded via Skia's zero-copy memory mapping (`mmap`). Only the glyph tables actively used by the project are mapped into physical RAM (e.g. standard Latin videos consume &lt; 15 MB RAM for fonts; CJK and Emoji tables are paged on demand).
>
> **Asset Resolution Priority**:
> The `j2v` binary automatically discovers its fonts at runtime via:
> 1. Environment variables: `J2V_FONTS_DIR` or `J2V_ASSETS_DIR`
> 2. Relative to executable: `<exe_dir>/assets/fonts` or `<exe_dir>/fonts`
> 3. Standard user data directory:
>    - Linux/macOS: `~/.local/share/j2v/fonts` (or `$XDG_DATA_HOME/j2v/fonts`)
>    - Windows: `%APPDATA%\j2v\fonts` or `%LOCALAPPDATA%\j2v\fonts`

---

### Automated Packaging Scripts

The repository includes cross-platform packaging scripts in `scripts/`:

#### 1. Windows (`scripts/package.ps1`)
Runs in PowerShell, compiles `j2v-cli`, `j2v-math`, and `j2v-3d` in release mode, configures Windows short paths, verifies execution, and compresses everything into a portable `.zip` in `dist/`:

```powershell
# Compile and create portable ZIP package
powershell -ExecutionPolicy Bypass -File scripts\package.ps1

# Package already-compiled binaries without rebuilding:
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipBuild

# Assemble folder only without compressing into a ZIP:
powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -NoZip
```

#### 2. Linux & macOS (`scripts/package.sh`)
POSIX-compliant bash script that builds release binaries, strips symbols, and creates a `.tar.gz` archive in `dist/`:

```bash
# Compile and create distribution tarball
./scripts/package.sh

# Fast packaging of existing build artifacts:
./scripts/package.sh --skip-build

# Target specific architecture (e.g. cross-compiling for ARM64):
./scripts/package.sh --target aarch64-unknown-linux-gnu
```

---

### Manual Packaging Steps

If assembling packages manually or integrating into a custom build system:

#### 1. Linux (`x86_64` &amp; `aarch64`)

```bash
# 1. Build optimized release binaries & extensions
cargo build --release -p j2v-cli -p j2v-math -p j2v-3d

# 2. Strip debug symbols
strip target/release/j2v
strip target/release/libj2v_math.so
strip target/release/libj2v_3d.so

# 3. Assemble distribution folder
PKG_NAME="j2v-v0.1.0-linux-x64"
mkdir -p dist/${PKG_NAME}/assets dist/${PKG_NAME}/extensions dist/${PKG_NAME}/examples dist/${PKG_NAME}/docs

cp target/release/j2v dist/${PKG_NAME}/
cp target/release/libj2v_math.so target/release/libj2v_3d.so dist/${PKG_NAME}/extensions/
cp -r assets/fonts dist/${PKG_NAME}/assets/
cp examples/showcase.json examples/ratex-math-demo.json examples/3d-demo.json dist/${PKG_NAME}/examples/
cp -r docs/* dist/${PKG_NAME}/docs/
cp README.md LICENSE dist/${PKG_NAME}/

# 4. Create tarball (.tar.gz)
tar -czvf dist/${PKG_NAME}.tar.gz -C dist ${PKG_NAME}
```

#### 2. macOS (Apple Silicon, Intel &amp; Universal Binary)

```bash
# 1. Add targets
rustup target add aarch64-apple-darwin x86_64-apple-darwin

# 2. Build both architectures
cargo build --release -p j2v-cli -p j2v-math -p j2v-3d --target aarch64-apple-darwin
cargo build --release -p j2v-cli -p j2v-math -p j2v-3d --target x86_64-apple-darwin

# 3. Create Universal Binaries using lipo
mkdir -p dist/universal/extensions
lipo -create -output dist/universal/j2v \
  target/aarch64-apple-darwin/release/j2v \
  target/x86_64-apple-darwin/release/j2v

lipo -create -output dist/universal/extensions/libj2v_math.dylib \
  target/aarch64-apple-darwin/release/libj2v_math.dylib \
  target/x86_64-apple-darwin/release/libj2v_math.dylib

lipo -create -output dist/universal/extensions/libj2v_3d.dylib \
  target/aarch64-apple-darwin/release/libj2v_3d.dylib \
  target/x86_64-apple-darwin/release/libj2v_3d.dylib

# 4. Strip symbols and ad-hoc sign
strip dist/universal/j2v dist/universal/extensions/*.dylib
codesign --force --options runtime --sign - dist/universal/j2v
codesign --force --options runtime --sign - dist/universal/extensions/*.dylib

# 5. Assemble package and create archive
PKG_NAME="j2v-v0.1.0-macos-universal"
mkdir -p dist/${PKG_NAME}/assets dist/${PKG_NAME}/extensions dist/${PKG_NAME}/examples
cp dist/universal/j2v dist/${PKG_NAME}/
cp dist/universal/extensions/* dist/${PKG_NAME}/extensions/
cp -r assets/fonts dist/${PKG_NAME}/assets/
cp README.md LICENSE dist/${PKG_NAME}/
tar -czvf dist/${PKG_NAME}.tar.gz -C dist ${PKG_NAME}
```

#### 3. Windows (`x86_64-pc-windows-msvc`)

```powershell
# In PowerShell:
$PKG_NAME = "j2v-v0.1.0-windows-x64"
New-Item -ItemType Directory -Path "dist\$PKG_NAME\assets" -Force
New-Item -ItemType Directory -Path "dist\$PKG_NAME\extensions" -Force

Copy-Item "C:\rust\target\release\j2v.exe" "dist\$PKG_NAME\"
Copy-Item "C:\rust\target\release\j2v_math.dll" "dist\$PKG_NAME\extensions\"
Copy-Item "C:\rust\target\release\j2v_3d.dll" "dist\$PKG_NAME\extensions\"
Copy-Item -Recurse "assets\fonts" "dist\$PKG_NAME\assets\"
Copy-Item "README.md", "LICENSE" "dist\$PKG_NAME\"

Compress-Archive -Path "dist\$PKG_NAME\*" -DestinationPath "dist\$PKG_NAME.zip" -Force
```

---

### Release Optimization Profile (`Cargo.toml`)

To achieve optimal runtime throughput and minimal binary footprint:

```toml
[profile.release]
opt-level = 3        # Maximum optimizations
lto = "thin"         # Link-Time Optimization across workspace crates
codegen-units = 1    # Maximize compiler optimization opportunities
strip = true         # Automatically strip symbols from binary output
# Note: Keep default panic = "unwind" so C-ABI dynamic extensions (j2v-math, j2v-3d)
# safely isolate internal panics via std::panic::catch_unwind without process aborts.
```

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
            artifact_name: j2v-linux-x64
            archive_ext: tar.gz
            exe: j2v
            math_ext: libj2v_math.so
            three_d_ext: libj2v_3d.so
          - os: macos-latest
            target: aarch64-apple-darwin
            artifact_name: j2v-macos-arm64
            archive_ext: tar.gz
            exe: j2v
            math_ext: libj2v_math.dylib
            three_d_ext: libj2v_3d.dylib
          - os: windows-latest
            target: x86_64-pc-windows-msvc
            artifact_name: j2v-windows-x64
            archive_ext: zip
            exe: j2v.exe
            math_ext: j2v_math.dll
            three_d_ext: j2v_3d.dll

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

      - name: Build Release Binaries & Extensions
        run: cargo build --release -p j2v-cli -p j2v-math -p j2v-3d --target ${{ matrix.target }}

      - name: Package Distribution (Windows)
        if: runner.os == 'Windows'
        run: powershell -ExecutionPolicy Bypass -File scripts\package.ps1 -SkipBuild -Target ${{ matrix.target }}

      - name: Package Distribution (Unix)
        if: runner.os != 'Windows'
        run: ./scripts/package.sh --skip-build --target ${{ matrix.target }}

      - name: Upload Artifacts
        uses: actions/upload-artifact@v4
        with:
          name: ${{ matrix.artifact_name }}
          path: dist/*.${{ matrix.archive_ext }}
```

---

## 📄 Licensing & Third-Party Model Notices

### J2V Engine License
J2V is licensed under the **J2V Source-Available License & Community Trust Covenant** (see [LICENSE](LICENSE)).
- **Free for Individuals & Small Teams ($\le 2$ people)**: Free to view, compile, study, and create videos for personal channels, portfolio, and freelance client work.
- **Commercial License Required**: Any company, agency, studio, or organization with **3 or more people** (employees + contractors) or enterprise backend pipeline deployments requires a written commercial license from **ThinTake (OPC) Private Limited**.
- **Community Trust Covenant**: Permanently guarantees that if ThinTake ever closes the source code or paywalls the free tier, the entire software automatically and irrevocably converts to the **GNU General Public License v3.0 (GPLv3)**.

### Speech Aligner Model License (`mms-300m-1130-forced-aligner-ONNX`)
- J2V supports optional sub-millisecond speech-to-text token alignment via the [`onnx-community/mms-300m-1130-forced-aligner-ONNX`](https://huggingface.co/onnx-community/mms-300m-1130-forced-aligner-ONNX) model family (derived from Meta's Massively Multilingual Speech project).
- **License Notice**: Meta's MMS model weights and their derived ONNX exports are licensed under the **Creative Commons Attribution-NonCommercial 4.0 International (CC-BY-NC 4.0)** license.
- **No Bundled Weights**: J2V **never bundles** these model weights into the engine binary, releases, or git repository. Users running the forced-alignment service (e.g. via `docker-compose.yml` or `examples/align-server/`) are responsible for ensuring compliance with Meta's CC-BY-NC 4.0 non-commercial terms, or substituting commercially permissive alignment models (e.g. Apache-2.0 whisper-based aligners) for commercial enterprise deployments.

### Third-Party Software, Fonts & Subsystems
J2V incorporates open-source libraries, variable fonts, icon packs, and graphics subsystems under various permissive licenses (MIT, Apache-2.0, BSD-3-Clause, ISC, OFL-1.1) and weak copyleft (MPL-2.0).
For complete attribution statements, MPL-2.0 source availability notices, Google Skia & FreeType copyright notices, font licenses, and an exhaustive inventory of all third-party Rust crates, see [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).


