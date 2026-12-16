# CLI & MCP Server Reference

This document provides the authoritative technical reference for the J2V command-line interface (`j2v`) and the built-in Model Context Protocol (MCP) server. It covers command syntax, parameter specifications, error handling, machine-readable JSON schemas, and agent pairing configurations.

> Static multi-image packs (`"images": [...]`) use the same CLI, MCP, and HTTP surfaces. For the full image-project schema, settled vs `at` sampling, `$ref`, HiDPI/alpha/quality controls, and `/api/images` endpoints, see the [Image Projects Reference](image-projects.md).

---

## 1. CLI Architecture & Execution Pipeline

The `j2v` binary is a unified CLI written in Rust. It executes the entire video production lifecycle without browser engines, Chromium headless dependencies, or Node.js runtimes.

```mermaid
flowchart LR
    A["Raw Project JSON"] --> B["Bundle & Expand Templates"]
    B --> C["TTS Synthesis / Cache"]
    C --> D["DAG Timeline Resolver"]
    D --> E["Frame Dynamics Pre-Bake"]
    E --> F["Parallel Skia Rasterizer"]
    F --> G["Planar YUV Pipe"]
    G --> H["FFmpeg Muxer (MP4/WebM)"]
```

### Pipeline Execution Invariants

1. **Deterministic Execution**: Given identical inputs, frame extraction and video renders produce bit-identical visual output across different thread counts and operating systems.
2. **Zero Disk Intermediates**: Frames stream directly from multi-threaded CPU/GPU raster workers across an OS memory pipe into FFmpeg's `stdin` as planar YUV 4:2:0 or YUVA 4:2:0 pixels. No temporary image sequences are ever written to disk.
3. **Sub-Millisecond Queries**: Commands such as `validate`, `duration`, and `inspect` bypass rasterization entirely, resolving timelines and checking semantics in under 5ms.
4. **Autonomous Agent Readiness**: Every command supports `--json` formatting, outputting structured JSON with RFC 6902 JSON pointers and actionable suggestions.

---

## 2. CLI Command Synopsis

```bash
j2v [COMMAND] [OPTIONS]
j2v --mcp
```

### Global Options

| Option | Shorthand | Description |
| :--- | :--- | :--- |
| `--mcp` | | Starts the Model Context Protocol (MCP) server over `stdio` (equivalent to `j2v mcp`). |
| `--enable-file-tools` | `--file-tools` | Enables workspace file-editing and patching MCP tools (`patch_project`, `write_project_file`, `batch_write_project_files`, `patch_project_file`, `delete_project_file`, `read_project_file`). Disabled by default for coding agents. |
| `--workspace` | `--workspace-root` | Workspace root directory jailing `run_rhai` scripts in MCP mode (defaults to current working directory). |
| `--help` | `-h` | Prints usage synopsis and available options. |
| `--version` | `-V` | Prints version information. |

### Environment Variables

| Variable | Values | Description |
| :--- | :--- | :--- |
| `J2V_ENABLE_FILE_TOOLS` | `true`, `1`, `false` | Enables MCP file-editing tools when set to `true` (default: `false`). |
| `J2V_WORKSPACE` | Directory path | Sets the workspace jail root for `run_rhai` in MCP mode. |
| `J2V_PROFILE` | `1`, `0` | Enables microsecond-level stage timing breakdown (threads, encoder, decode, raster, readback, pipe). |
| `J2V_PROGRESS` | `1`, `0` | Emits throttled `[j2v-progress] {json}` frame-progress lines on stderr during `--json` renders (used by `j2v-server` for live job progress). Stdout stays pure JSON. |
| `J2V_ENCODER` | `software`, `auto`, `nvenc`, `qsv`, `amf`, `videotoolbox`, `vaapi` | Default video encoder selection. |
| `J2V_HWACCEL` | `none`, `auto`, `d3d11va`, `vaapi`, `videotoolbox`, `cuda` | Default hardware decoder for `video` source assets. |
| `J2V_RATEX_PLUGIN` | File path | Explicit path to `j2v_math.dll` / `libj2v_math.so`. `J2V_MATH_PLUGIN` remains a legacy alias. |
| `J2V_3D_PLUGIN` | File path | Explicit path to `j2v_3d.dll` / `libj2v_3d.so`. |
| `SARVAM_API_KEY` | String | API key for Sarvam AI Indic voice synthesis. |

---

## 3. Command Reference

### 3.1 `j2v validate`

Validates a project JSON file against structural schemas, CSS styling constraints, node attribute requirements, template definitions, and relative timeline references.

```bash
j2v validate [project] [OPTIONS]
```

#### Arguments & Options

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `project` | Path | `project.json` | Path to the target J2V project file. |
| `--json` | Flag | `false` | Outputs validation results as structured JSON. |
| `--align-mode` | String | `auto` | Word-level alignment override (`auto`, `estimate`, `off`/`none`, `required`/`forced`). |
| `--scenes` | CSV / List | None | Filter validation to specific scene IDs, 0-based indices, or ranges (e.g. `0..4`, `intro,outro`) without cloning `project.json`. |

#### Key Diagnostic Capabilities

- **Exact RFC 6902 JSON Pointers**: Errors and warnings pinpoint the exact property path (e.g. `/scenes/0/nodes/1/attrs/src` or `/scenes/1/nodes/2/style/x`).
- **Fuzzy Typo Matcher**: Levenshtein distance algorithm automatically matches misspelled properties to known candidates:
  - **CSS Properties**: Detects kebab-case (e.g. `font-size` $\to$ `fontSize`) and typos (`colr` $\to$ `color`).
  - **Animation Presets**: Matches invalid presets (`fadein` $\to$ `fadeIn`, `slideup` $\to$ `slideInUp`).
  - **Easings**: Resolves casing mistakes (`easeInOut` $\to$ `ease-in-out`).
  - **Node Tags**: Matches misspelled tags (`heding` $\to$ `h1`).
- **Semantic Rule Enforcement**:
  - Mutual exclusivity of `content` and `children` on container nodes.
  - Tag requirements (e.g. `video` requires `attrs.src`, `qrcode` requires `content`).
  - Cycle detection in relative timeline references (`triggerBy`, `until:`).
  - Validation of template props, types, and slot usage.

#### Machine-Readable JSON Output Schema

```json
{
  "success": false,
  "errors": [
    {
      "path": "/scenes/0/nodes/2/style/x",
      "message": "Unsupported style property 'x'. In J2V, 2D coordinates are expressed via left/top with position: absolute, or via transform: 'translateX(...)'.",
      "severity": "Error",
      "suggestion": "Replace 'x' with 'left' or 'transform'.",
      "scene": "scene-intro",
      "sceneIndex": 0,
      "nodeId": "header_title",
      "nodeTag": "h1"
    }
  ],
  "warnings": [
    {
      "path": "/scenes/0/nodes/0/attrs/color",
      "message": "Attribute 'color' is usually a style property. Did you mean to place it in 'style'?",
      "severity": "Warning",
      "suggestion": "Move 'color' to 'style.color'.",
      "scene": "scene-intro",
      "sceneIndex": 0,
      "nodeId": "bg_rect",
      "nodeTag": "div"
    }
  ],
  "summary": {
    "errorCount": 1,
    "warningCount": 1,
    "scenesChecked": 3,
    "nodesChecked": 28
  }
}
```

---

### 3.2 `j2v patch`

Applies an array of RFC 6902 JSON Patch operations to a project JSON file, verifying semantic validity before committing changes. This enables AI agents to make surgical edits without serializing megabytes of unchanged JSON.

```bash
j2v patch [project] [patch_file] [OPTIONS]
```

#### Arguments & Options

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `project` | Path | `project.json` | Path to the target project JSON file. |
| `patch_file` | Path | None | Path to a file containing an array of RFC 6902 patch operations. |
| `-p`, `--patch` | String | None | Inline JSON array string of RFC 6902 patch operations. |
| `-o`, `--output` | Path | None | Destination path. When omitted, updates `project` in place. |
| `--dry-run` | Flag | `false` | Applies the patch in memory and validates without writing to disk. |
| `--json` | Flag | `false` | Outputs patch execution and post-validation results in JSON format. |

#### Supported Operations

Standard RFC 6902 operations: `"add"`, `"remove"`, `"replace"`, `"move"`, `"copy"`, and `"test"`.

#### Examples

```bash
# Apply inline patch in-place
j2v patch project.json -p '[{"op": "replace", "path": "/meta/title", "value": "New Title"}]'

# Test an operation with validation (dry run)
j2v patch project.json -p '[{"op": "replace", "path": "/meta/fps", "value": 60}]' --dry-run

# Pipe patch operations via standard input
echo '[{"op": "add", "path": "/scenes/0/nodes/-", "value": {"tag": "h1", "content": "Welcome"}}]' | j2v patch project.json -p -
```

---

### 3.3 `j2v frame`

Extracts and rasterizes a single video frame at a given timestamp or relative selector directly to PNG, JPEG, or WebP.

```bash
j2v frame [project] [OPTIONS]
```

#### Arguments & Options

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `project` | Path | `project.json` | Path to project JSON file. |
| `-t`, `--time` | String | `"0s"` | Time selector (see syntax below). |
| `-s`, `--scene` | String | None | Scopes time relative to a specific scene ID or 0-based scene index. |
| `-o`, `--output` | Path | Auto | Output file path (default: `./<title>-f<time>s.<ext>`). |
| `-w`, `--width` | Integer | Project width | Target width in pixels. Height scales automatically using high-quality **Lanczos3** filtering. |
| `--format` | String | `"png"` | Output format: `"png"`, `"jpeg"`, or `"webp"`. |
| `-q`, `--quality` | Integer | `90` | Compression quality (`1`–`100`) for JPEG and WebP. |
| `--inspect-overlay` | Flag | `false` | Renders SMPTE/EBU safe zones (5% action / 10% title), center crosshair, node bounding boxes, tag/id dimension chips, and 3D coordinate axis gizmos directly over the frame for spatial visual debugging. |
| `--json` | Flag | `false` | Outputs frame extraction and spatial inspection metadata as JSON. |

#### Time Selector Grammar

The `--time` selector accepts multiple formats:
- **Absolute Seconds**: `"12.5s"`, `"12.5"`
- **Milliseconds**: `"500ms"`
- **Frame Numbers**: `"45f"`, `"f45"`
- **Standard Timecode**: `"01:23.45"` ($mm:ss.ms$), `"01:15:30"` ($hh:mm:ss$)
- **Timeline Keywords**: `"start"` ($0.0s$), `"end"` (total project duration)
- **Percentage of Total Duration**: `"50%"`
- **Scene-Relative Syntax**:
  - `"intro@1.5s"` (1.5s into scene with ID `intro`)
  - `"scene2@start+0.5s"`
  - `"outro@end-1.0s"`
  - `"0@50%"` (midpoint of first scene)

#### Example Output (`--json`)

```json
{
  "success": true,
  "outputPath": "preview.png",
  "time": 2.5,
  "frame": 75,
  "width": 1920,
  "height": 1080,
  "format": "png",
  "bytes": 284102,
  "scene": "scene-intro",
  "renderTimeMs": 28.4
}
```

---

### 3.3b `j2v svg-to-png`

Rasterizes one SVG (static or declarative SMIL-animated) directly to PNG through J2V's native `usvg` → Skia path and SMIL evaluator. No project JSON, timeline, audio, or FFmpeg is required. Use it to preview SVG artwork created by an agent before embedding it in a video.

```bash
j2v svg-to-png <input.svg-or-dash> [OPTIONS]
```

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `input` | Path | Required | SVG file path, or `-` to read markup from stdin. |
| `-o`, `--output` | Path | Auto | Destination PNG. Defaults to `.j2v/<input-stem>.png`, or `.j2v/svg-preview.png` for stdin. |
| `-w`, `--width` | Integer | Intrinsic | Output width. When height is omitted, aspect ratio is preserved. |
| `--height` | Integer | Intrinsic | Output height. When width is omitted, aspect ratio is preserved. |
| `-t`, `--time` | Float | `0.0` | Sample timestamp in seconds for declarative SVG SMIL animations. |
| `--background` | Color | `transparent` | Canvas background for transparent areas and letterboxing. |
| `--json` | Flag | `false` | Returns `success`, `outputPath`, `width`, `height`, `bytes`, and `renderTimeMs`. |

When both dimensions are supplied, the SVG is fitted with `contain` and centered. Output is limited to 16,384 pixels per side and 64 megapixels. Declarative SVG SMIL elements (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, `<animateMotion>`) evaluate natively at `--time` (`0.0s` by default); scripting (`onFrame` / ECMAScript) is not evaluated. Embedded data-URI assets work, but external file/URL image references are intentionally ignored so inline SVG cannot read server-side files. J2V `${variable}` interpolation and inherited `currentColor` require project context, so pass resolved SVG markup to the standalone preview.

```bash
j2v svg-to-png .j2v/diagram.svg --width 1200 --time 1.5 -o .j2v/diagram.png --json
Get-Content .j2v/diagram.svg -Raw | j2v svg-to-png - -o .j2v/diagram.png
```

---

### 3.4 `j2v strip`

Renders an evenly spaced filmstrip / contact sheet grid of frame thumbnails into a single high-resolution image.

```bash
j2v strip [project] [OPTIONS]
```

#### Arguments & Options

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `project` | Path | `project.json` | Path to project JSON file. |
| `-n`, `--count` | Integer | `8` | Number of frames to sample evenly across the timeline. |
| `--every` | String | None | Sample interval (e.g. `"1.5s"`, `"500ms"`, `"30f"`). |
| `--times` | String | None | Comma-separated list of time selectors (e.g. `"0s,intro@50%,end"`). |
| `-s`, `--scene` | String | None | Restricts contact sheet sampling strictly to a specific scene. |
| `--scenes` | CSV / List | None | Batched multi-scene QA mode: scene IDs, 0-based indices, ranges (`0..4`), or `all` rendered from one loaded project pass (max `100` total frames per invocation). |
| `--frames-per-scene` | Integer | `3` | Frames sampled evenly per scene in batched `--scenes` mode (`1..=20`). |
| `--scenes-per-sheet` | Integer | All | Maximum scenes stacked per paginated QA contact sheet (`<stem>-01.png`, `<stem>-02.png`, ...). |
| `--from` | String | Start | Start of sampling interval. |
| `--to` | String | End | End of sampling interval. |
| `-c`, `--columns` | Integer | Auto | Number of grid columns (auto-balanced if omitted). |
| `--thumb_width` | Integer | Auto | Thumbnail card width (`720px` for landscape, `420px` for portrait). |
| `--gap` | Integer | `12` | Gap between thumbnail cards in pixels. |
| `--pad` | Integer | `20` | Outer canvas padding in pixels. |
| `--label_style` | String | `"bar"` | Label mode: `"bar"` (bottom footer), `"badge"` (corner pill), or `"none"`. |
| `-o`, `--output` | Path | Auto | Output path (default: `./<title>-strip.png`). |
| `--align-mode` | String | `auto` | Word-level alignment mode override (`auto`, `estimate`, `off`/`none`, `required`/`forced`). |
| `--json` | Flag | `false` | Outputs contact sheet grid metadata in JSON format. |

#### Visual Presentation Invariant

Every thumbnail card in the filmstrip is rendered with a **crisp 1px outer border and a dedicated timecode label bar**. This guarantees visual isolation and prevents background color bleed across adjacent cards.

---

### 3.5 `j2v render`

Stream-renders the entire project to an encoded video file via an in-memory streaming pipe to FFmpeg.

```bash
j2v render [project] [OPTIONS]
```

#### Arguments & Options

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `project` | Path | `project.json` | Path to project JSON file. |
| `-o`, `--output` | Path | `output.mp4` | Destination video path. Must end in `.webm` if `--alpha` is active. |
| `--fps` | Integer | `meta.fps` | Target rendering framerate override. |
| `--threads` | Integer | $\text{CPUs} / 2$ | Parallel Skia worker threads (leaves CPU headroom for FFmpeg encoder). |
| `--preset` | String | `"fast"` | x264 CPU speed preset (`ultrafast` through `veryslow`). |
| `--crf` | Integer | `18` | Constant Rate Factor (`0`–`51`; lower produces higher visual quality). |
| `--bitrate` | String | None | Target video bitrate (e.g. `"4M"`, `"8000k"`). Overrides `--crf`. |
| `--encoder` | String | `"software"` | Video encoder: `"software"`, `"auto"`, `"nvenc"`, `"qsv"`, `"amf"`, `"videotoolbox"`, `"vaapi"`. |
| `--encoder_preset` | String | Auto | Hardware encoder preset override (e.g. NVENC `p1`–`p7`, QSV `veryfast`–`slow`). |
| `--hwaccel` | String | `"none"` | Hardware video decoder for `video` elements: `"none"`, `"auto"`, `"d3d11va"`, `"vaapi"`, `"videotoolbox"`, `"cuda"`. |
| `--alpha` | Flag | `false` | Renders a transparent WebM video (VP9 + `yuva420p`). |
| `--no-audio` | Flag | `false` | Disables audio mixing, outputting a video-only container. |
| `--audio-codec` | String | `"aac"` | Audio codec (`"aac"` for MP4; defaults to `"libopus"` for WebM). |
| `--audio-bitrate` | String | `"320k"` | Master audio bitrate. |
| `--audio-rate` | Integer | `48000` | Audio sampling frequency in Hz. |
| `--json` | Flag | `false` | Outputs final render performance statistics as JSON. |

#### Transparent WebM (`--alpha`) Invariants

When rendering with `--alpha`:
1. **Container**: The output file path **must** end in `.webm`. H.264/MP4 containers do not support alpha channels.
2. **Color Format**: Render workers rasterize into planar **YUVA 4:2:0** (`yuva420p`), preserving transparency across the memory pipe.
3. **Dimensions**: Video dimensions must be even numbers ($\text{width} \pmod 2 = 0$ and $\text{height} \pmod 2 = 0$).
4. **Background**: The project background (`meta.background`) should be set to `"transparent"`.
5. **Audio**: Default audio codec switches from AAC to `libopus`.

---

### 3.5b `j2v images`

Renders a static / motion-frozen multi-image project (top-level `"images"` array) directly to PNG, JPEG, or WebP without FFmpeg, audio, or TTS. Full schema and semantics: [Image Projects Reference](image-projects.md).

```bash
j2v images [project] [OPTIONS]
```

| Parameter | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `project` | Path | `project.json` | Path to the image project JSON file. |
| `-o`, `--output` | Path | `.j2v/images` | Output file for a single selected image with an image extension, otherwise output directory. |
| `--only` | String | All | Comma-separated image IDs, 0-based indices, or ranges (e.g. `"hero,1..2"`). |
| `--format` | String | Project | Override output format: `png`, `jpeg` (`jpg`), or `webp`. |
| `--quality` | Integer | Project | Override compression quality `1`–`100` for JPEG/WebP. |
| `--scale` | Float | Project | Override HiDPI render scale `0.1`–`4.0`. |
| `--width` | Integer | Project | Target output width in pixels (preserves aspect ratio). |
| `--inspect-overlay` | Flag | `false` | Draw safe zones, bounding boxes, dimension chips, and HUD; includes `inspect` metadata. |
| `--json` | Flag | `false` | Outputs render metadata (`success`, `count`, `outputDir`, `images[]`, `warnings`, `totalRenderTimeMs`). |

`j2v validate` and `j2v render` auto-detect projects with a top-level `"images"` array (`render` dispatches to the image pipeline; `bundle`/`split` preserve image entries and `$ref`s). `j2v schema --section image` prints the image-project schema.

---

### 3.6 `j2v duration`

Calculates the exact duration of the project, including transitions, outro overlaps, and narration speech tracks, without rendering pixels.

```bash
j2v duration [project] [OPTIONS]
```

#### Example Output (`--json`)

```json
{
  "success": true,
  "totalDuration": 18.4,
  "fps": 30,
  "totalFrames": 552,
  "scenes": [
    {
      "id": "scene-intro",
      "start": 0.0,
      "duration": 5.0,
      "nodesCount": 6,
      "transition": null
    },
    {
      "id": "scene-chart",
      "start": 4.4,
      "duration": 8.0,
      "nodesCount": 12,
      "transition": {
        "preset": "slideLeft",
        "duration": 0.6,
        "overlapStart": 4.4
      }
    },
    {
      "id": "scene-outro",
      "start": 11.8,
      "duration": 6.6,
      "nodesCount": 4,
      "transition": {
        "preset": "fade",
        "duration": 0.6,
        "overlapStart": 11.8
      }
    }
  ],
  "outro": {
    "preset": "fadeToBlack",
    "duration": 0.5
  },
  "resolveTimeMs": 1.2
}
```

---

### 3.7 `j2v inspect`

Dumps the fully resolved internal timeline DAG, including absolute timestamps, active intervals, and transition configurations.

```bash
j2v inspect project.json
j2v inspect project.json --json
```

---

### 3.8 `j2v bundle` & `j2v split`

Utilities for switching between monolithic and modular project architectures.

#### `j2v bundle`
Resolves all `$ref` scene pointers, inlines external assets, and expands all templates, producing a standalone, self-contained `bundled.json`.

```bash
j2v bundle project.json -o standalone.json
```

#### `j2v split`
Decomposes a monolithic `project.json` into modular scene files (`scenes/01-intro.json`, `scenes/02-chart.json`) and rewrites the root project to reference them via `$ref`.

```bash
j2v split project.json -d scenes/ -o project.json
```

---

### 3.9 `j2v voices`

Discovers available Text-to-Speech (TTS) voices and supported languages from the merged config service catalog (`tts.services`). Narrator nodes select voices with strict `model="service:model"`; use these commands to find valid pairs.

```bash
# List supported languages (with owning service:model)
j2v voices --list-languages

# Filter voices (all flags optional)
j2v voices -l hi-IN -g female --json
j2v voices --service sarvam --model bulbul:v4-flash

# Query voices with keyword search
j2v voices -q "conversational"

# Include disabled services
j2v voices --list-languages --include-disabled
```

Preview a voice through the exact render routing (warms the shared cache):

```bash
j2v assets preview-voice --text "Hello world" --lang en --model supertonic-local:supertonic-3 --voice M1
```

---

### 3.9b `j2v icons` (vendored icon packs — CLI parity for the icon MCP tools)

```bash
j2v icons list                                      # 4 packs, counts, variants, licenses
j2v icons search terminal --set lucide --limit 20  # scored search
j2v icons get lucide:terminal --color "#22D3EE"    # raw SVG to stdout
j2v icons get simple:github --color brand --format node --json
j2v icons sheet --query "arrow" --columns 6 -o .j2v/icons-sheet.png
j2v icons sheet --icons lucide:terminal,simple:github,material:play_arrow
```

### 3.9c `j2v sfx` (procedural UI sound effects — CLI parity for `list_sfx`)

```bash
j2v sfx list                          # 19 sounds, descriptions, defaults, aliases
j2v sfx list --json                   # machine-readable catalog
j2v sfx preview whoosh                # synthesize to .j2v/sfx/whoosh.wav
j2v sfx preview click --pitch 1.2 -o .j2v/sfx/click-hi.wav
j2v sfx preview riser --duration 1.2  # explicit clip length
```

MCP parity: `list_sfx` (catalog) + `preview_sfx` (synthesize to a WAV path; pass `name`, optional `pitch`/`duration`/`outputPath`). `preview_sfx` returns the file path, duration, sample rate, and cache key — never a binary blob.

---

### 3.10 `j2v docs`, `j2v nodes`, `j2v styles` (embedded single-source docs)

The same knowledge served by the MCP docs tools (`list_docs`, `get_doc`,
`search_docs`, `list_nodes`, `get_node`, `list_styles`, `search_styles`) is
available on the CLI for agents without an MCP connection. All content is
embedded in the binary from `docs/` at compile time (see `docs/agent/README.md`
for the single-source layout); set `J2V_DOCS_DIR` to a docs checkout to read
from the filesystem instead (docs development without rebuilding).

```bash
j2v docs list                          # catalog with token estimates
j2v docs list --audience agent         # workflow cheatsheets only
j2v docs show agent/spec               # one full page
j2v docs show reference/css-styles --section flex --max-chars 4000
j2v docs search "word anchor" --top-k 5
j2v nodes list                         # node-group catalog
j2v nodes show media                   # cheatsheet + full-reference link
j2v styles list                        # CSS sections with previews
j2v styles search "border radius"      # headed excerpts, no 34KB dump
```

### 3.11 `j2v skill` (agent skill installer)

Installs the thin skill entry points (`.agents/skills/` layout) whose bodies
all delegate to the docs tools above — installed skills never go stale because
content updates ship inside the binary. Both skills are registered in the
`j2v-docs` crate (`SKILLS`); adding a skill there is all it takes for the CLI
to serve it.

In the J2V repository itself, the skill sources live under `skills/` and
`.agents/skills/j2v-*` holds junctions to them for discovery. After cloning,
run `scripts/link-skills.ps1` on Windows or the shell loop in `skills/README.md`
on macOS/Linux.

```bash
j2v skill install                      # installs all skills → .agents/skills/*/
j2v skill install --skill j2v-video
j2v skill install --skill j2v-image
j2v skill install --skill j2v-rhai-templates
j2v skill install --dir path/to/skills --force
j2v skill show                         # print the video-author stub
j2v skill show --skill j2v-rhai-templates
```

---

## 4. Built-In Model Context Protocol (MCP) Server

J2V embeds a native stdio Model Context Protocol (MCP) server powered by the official Rust `rmcp` implementation. It enables AI coding agents (Claude Desktop, Cursor, Gemini CLI) to validate, inspect, edit, and render videos directly through structured JSON-RPC tool calls.

### 4.1 Launching the Server

The server runs over standard I/O:

```bash
# Option 1: Dedicated subcommand (file-editing tools disabled by default)
j2v mcp

# Option 2: Pin workspace jail for `run_rhai` scripts
j2v mcp --workspace ./projects/my-video

# Option 3: Global flag
j2v --mcp

# Option 4: Enable file-editing tools (for remote/sandboxed agents without filesystem access)
j2v mcp --enable-file-tools
# or set environment variable:
export J2V_ENABLE_FILE_TOOLS=true
```

### 4.2 Claude Desktop / AI Agent Configuration

Add J2V to your `claude_desktop_config.json` (or matching client configuration):

```json
{
  "mcpServers": {
    "j2v": {
      "command": "j2v",
      "args": ["mcp"],
      "env": {
        "SARVAM_API_KEY": "your_sarvam_api_key_here"
      }
    }
  }
}
```

> [!TIP]
> **Tool Surface Optimization for Coding Agents**:
> By default, workspace file editing and patching tools (`patch_project`, `write_project_file`, `batch_write_project_files`, `patch_project_file`, `delete_project_file`, `read_project_file`) are **disabled**.
>
> Coding agents (Antigravity, Cursor, Claude Code) already possess native filesystem tools (`write_file`, `edit_file`, `read_file`). Hiding duplicative tools saves ~2,500 prompt tokens per turn and prevents the model from attempting JSON patches when surgical code edits are preferred.
>
> To enable them for remote or web-based agents without native file tools, add `"args": ["mcp", "--enable-file-tools"]` or set `"J2V_ENABLE_FILE_TOOLS": "true"` in `env`.

### 4.3 Exported Tools & Parameter Schemas

Project-oriented MCP tools accept either an inline project JSON object/string via `project` or a local file path via `projectPath`. Standalone asset tools such as `preview_svg` instead accept inline content or an asset path.

#### Core Engine Tools (Active by Default)

| Tool Name | Description | Key Parameters |
| :--- | :--- | :--- |
| `validate_project` | Validates a project. Emits RFC 6902 pointers, fuzzy typo fixes, and speech/math checks. | `project`, `projectPath`, `alignMode`, `scenes` |
| `inspect_timeline` | Inspects DAG resolution, boundaries, node lifespans, and pre-flight timing anomalies. | `project`, `projectPath`, `scene`, `frames` |
| `inspect_narrator_tokens` | Inspects word-level speech alignment tokens and generated `@word:<token>` anchor targets. | `project`, `projectPath`, `nodeId`, `scene` |
| `get_duration` | Instant duration query with scene breakdown and frame counts. | `project`, `projectPath`, `scene`, `fps` |
| `capture_frame` | Extracts a single frame without video encoding. Returns direct image block by default. | `project`, `projectPath`, `time`, `scene`, `outputPath`, `width`, `format`, `returnImage` |
| `preview_svg` | Rasterizes inline SVG markup or an SVG file directly to PNG (evaluating SMIL at `time`, default `0.0s`). Returns an Image block by default. | `svg`, `svgPath`, `outputPath`, `width`, `height`, `time`, `background`, `returnImage`, `projectId` (server) |
| `capture_strip` | Generates a contact sheet thumbnail grid (including batched paginated multi-scene QA sheets). | `project`, `projectPath`, `count`, `every`, `times`, `scene`, `scenes`, `framesPerScene`, `scenesPerSheet`, `alignMode`, `columns`, `thumbWidth`, `returnImage`, `outputPath` |
| `render_images` | Batch-renders an image project (`images[]`) to PNG/JPEG/WebP without FFmpeg. Returns JSON metadata plus optional inline image blocks. | `projectPath`, `projectJson`, `output`, `only`, `format`, `quality`, `scale`, `width`, `inspectOverlay`, `includeImages` |
| `run_rhai` | Executes a workspace-jailed Rhai automation script (`fs_*`, JSON, regex, `xml_escape`, `gcd`, `j2v_word_anchors`, stdlib) with no shell/network access. | `script`, `args`, `workspace`, `timeoutMs`, `projectId` (server) |
| `render_video` | Stream-renders full MP4 or transparent WebM video. | `project`, `projectPath`, `outputPath`, `alpha`, `fps`, `threads`, `preset`, `crf`, `encoder`, `hwaccel` |
| `list_voices` | Lists TTS voices from the config catalog (optional service/model/language/gender/query filters). | `service`, `model`, `language`, `projectPath`, `gender`, `query`, `includeDisabled` |
| `list_languages` | Lists all supported TTS languages across enabled services, with the owning `service`/`model` per language. | `projectPath`, `query`, `includeDisabled` |
| `preview_voice` | Synthesizes a brief audio preview of a TTS voice and returns `narratorAttrs` (with strict `model`). | `text`, `lang`, `model`, `voice`, `pace`, `pitch`, `projectPath`, `outputDir` |
| `fetch_photo` | Fetches licensed photos from Wikimedia Commons with attribution credit snippet. | `query`, `outputPath`, `minWidth` |
| `suggest_music` | Recommends matching royalty-free background audio tracks by mood/genre. | `mood`, `genre`, `copyTo` |
| `get_project_schema` | Complete single-call discovery of project schema, node tags, animation presets, and transitions. | `section` |
| `list_docs` | Embedded docs catalog with token estimates. | `audience` |
| `get_doc` | One embedded docs page, optional `## ` section + char cap. | `id`, `section`, `maxChars` |
| `search_docs` | Ranked keyword search over all embedded docs. | `query`, `topK` |
| `list_nodes` | Node-group docs catalog. | `query` |
| `get_node` | One node-group doc (cheatsheet + full-reference link). | `name`, `maxChars` |
| `list_styles` | CSS doc sections with previews. | — |
| `search_styles` | Section-scoped CSS search. | `query`, `topK` |
| `list_templates` | Lists embedded and project component templates. | `category` |
| `list_sfx` | Lists procedural UI sound effects (click, whoosh, typing, swoosh, ding, riser, …) for `attrs.sfx`. | — |
| `preview_sfx` | Synthesizes one SFX to a WAV file; returns path + metadata (never a blob). | `name`, `pitch`, `duration`, `outputPath` |
| `get_template` | Retrieves component template definition, props schema, and slots. | `name` |
| `search_templates` | Keyword search across available component templates. | `query` |
| `list_icon_sets` | Vendored icon packs (lucide, tabler, simple, material) with counts/variants/licenses. | — |
| `search_icons` | Scored icon search with paste-ready node snippets. | `query`, `set`, `variant`, `limit`, `offset`, `includeSnippet` |
| `get_icon` | One icon as SVG and/or `{tag:'icon',attrs:{…}}` node. | `set`, `name`, `variant`, `color`, `strokeWidth`, `format` |
| `preview_icons` | Labeled PNG contact sheet for a query or `set:name` list (+ Image block). | `query`, `icons`, `set`, `variant`, `limit`, `columns`, `size`, `color`, `background`, `output`, `returnImage` |

> Local `j2v mcp` addresses projects by `projectPath`; the remote J2V server uses `projectId`. Both expose `list_languages`, `list_voices`, and `preview_voice`; on the remote server, `preview_voice` writes a workspace-relative WAV under `.j2v/voice-previews/` by default. For `preview_svg`, the remote server requires workspace-relative `svgPath` and `outputPath` values when `projectId` is supplied, anchors them inside `projects/<projectId>/`, and returns both workspace-relative `outputPath` and `outputAbsolutePath`. Without `projectId`, paths resolve against the server process working directory.

#### Workspace File Tools (Gated behind `--enable-file-tools`)

| Tool Name | Server / CLI | Description | Key Parameters |
| :--- | :--- | :--- | :--- |
| `patch_project` | CLI & Server | Applies RFC 6902 patch operations to `project.json` and re-validates. | `project`, `projectPath`, `patch`, `dryRun`, `outputPath` |
| `write_project_file` | Server | Writes a template, scene, script, or asset file to the project workspace. | `projectId`, `path`, `contentText`, `contentBase64`, `overwrite` |
| `batch_write_project_files` | Server | Atomically writes multiple files to a project workspace in a single round-trip. | `projectId`, `files: [{path, contentText, ...}]` |
| `patch_project_file` | Server | Applies RFC 6902 patch operations or string replacement to a workspace file. | `projectId`, `path`, `patch`, `target`, `replacement` |
| `delete_project_file` | Server | Deletes a file from the project workspace. | `projectId`, `path` |
| `read_project_file` | Server | Reads the contents of a file from the project workspace. | `projectId`, `path` |

#### Tool Call Example: `inspect_narrator_tokens`

```json
{
  "name": "inspect_narrator_tokens",
  "arguments": {
    "projectPath": "projects/promo.json",
    "nodeId": "vo_intro"
  }
}
```

#### Tool Call Example: `capture_frame` (Direct Image Return)

```json
{
  "name": "capture_frame",
  "arguments": {
    "projectPath": "projects/promo.json",
    "time": "scene-chart@75%",
    "width": 1280,
    "returnImage": true
  }
}
```

#### Tool Call Example: `preview_svg` (Direct Image Return)

```json
{
  "name": "preview_svg",
  "arguments": {
    "projectId": "promo",
    "svgPath": "assets/architecture.svg",
    "outputPath": ".j2v/architecture.png",
    "width": 1200,
    "time": 1.5,
    "background": "transparent",
    "returnImage": true
  }
}
```

Use `svg` instead of `svgPath` to pass raw markup inline. On local `j2v mcp`, omit `projectId` and use a normal local path.

#### Tool Call Example: `patch_project`

```json
{
  "name": "patch_project",
  "arguments": {
    "projectPath": "projects/promo.json",
    "patch": [
      {
        "op": "replace",
        "path": "/scenes/0/nodes/1/attrs/target",
        "value": 1500000
      },
      {
        "op": "replace",
        "path": "/scenes/0/nodes/1/style/color",
        "value": "#10b981"
      }
    ],
    "dryRun": false
  }
}
```

#### Tool Call Example: `capture_frame`

```json
{
  "name": "capture_frame",
  "arguments": {
    "projectPath": "projects/promo.json",
    "time": "scene-chart@50%",
    "width": 1280,
    "format": "png",
    "outputPath": "artifacts/preview-chart.png"
  }
}
```
