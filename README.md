# J2V (Rust + Google Skia)

[![CI](https://github.com/ThinTake/j2v/actions/workflows/ci.yml/badge.svg)](https://github.com/ThinTake/j2v/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/License-J2V%20Source--Available%20(%E2%89%A42%20Free)-blue.svg)](LICENSE)

**Render broadcast-quality videos and static graphics from plain JSON — no Chromium, no Node.js, no React bundler.**

J2V is a single native **Rust + Google Skia** engine that turns declarative JSON (using familiar HTML tags and 292 CSS properties) into deterministic MP4/WebM videos and batch PNG/JPEG/WebP image packs. It was designed from day one for **AI agents, automated media pipelines, and developers** who want programmatic motion graphics without shipping a headless browser stack.

> **Built for AI Agents & Developers:** J2V embeds its own offline documentation engine (`j2v docs`), native stdio and HTTP MCP servers (`j2v mcp` / `j2v-server`), sub-2ms RFC 6902 JSON validation/patching, and installable agent skills (`j2v skill install`). See [`docs/README.md`](docs/README.md) and [`skills/README.md`](skills/README.md).
>
> **Transparency Note — Built with AI Agents:** J2V is architected and steered by [ThinTake](https://thintake.org/labs) with extensive help from AI coding agents. Every subsystem is guarded by automated Rust unit/integration tests, deterministic Skia pixel regression suites, and offline WPT CSS conformance vectors.

## Table of Contents

- [Visual Showcase](#visual-showcase)
- [Why J2V? (vs. Remotion & HyperFrames)](#why-j2v-vs-remotion--hyperframes)
  - [Key Features](#key-features)
- [Hello World (`hello.json`)](#hello-world-hellojson)
- [Quickstart](#quickstart)
  - [Portable Binary (Zero Toolchain)](#portable-binary-zero-toolchain)
  - [Add J2V to your PATH](#add-j2v-to-your-path)
  - [AI Agent Setup](#ai-agent-setup)
- [Architecture Overview](#architecture-overview)
- [CLI Commands Overview](#cli-commands-overview)
- [Documentation Map](#documentation-map)
- [Building from Source](#building-from-source)
- [Licensing & Third-Party Model Notices](#licensing--third-party-model-notices)
  - [J2V Engine License](#j2v-engine-license)
  - [Speech Aligner Model License (`mms-300m-1130-forced-aligner-ONNX`)](#speech-aligner-model-license-mms-300m-1130-forced-aligner-onnx)
  - [Speech Aligner Model License (WhisperX, `services/whisperx-aligner/`)](#speech-aligner-model-license-whisperx-serviceswhisperx-aligner)
  - [Third-Party Software, Fonts & Subsystems](#third-party-software-fonts--subsystems)

---

## Visual Showcase

[Watch the J2V demo](https://github.com/user-attachments/assets/0cf4d17c-52fd-4ec0-9da3-b4a2cd34b87c)

[Watch On YouTube: https://youtu.be/kq6Po9veMsY](https://www.youtube.com/watch?v=kq6Po9veMsY)

---

## Why J2V? (vs. Remotion & HyperFrames)

Tools like **Remotion** (React + headless Chromium) and **HyperFrames** (HTML/CSS/JS + headless Chromium) are great if you already want a full browser and Node.js runtime in your render pipeline. **J2V takes a different architectural bet:**

| Dimension | J2V | Remotion | HyperFrames |
| :--- | :--- | :--- | :--- |
| **Rendering Core** | **Native Rust + Google Skia** (single binary, zero browser) | React + Headless Chromium + Node.js | HTML/CSS/JS + Headless Chromium + Node.js |
| **Authoring Format** | **Declarative JSON** (118 HTML/J2V tags, 292 CSS props, sandboxed Rhai templates) | React / TypeScript (JSX + bundler) | HTML / CSS / JS (GSAP / web timelines) |
| **Validation & Safety** | **<2 ms schema + CSS + DAG validator** with RFC 6902 pointers; no arbitrary JS execution | TypeScript / runtime browser errors | Lint + headless browser audit |
| **Timeline Model** | **Narration-first DAG** (`vo@word:launch`, `title@in:end + 0.2s`, `until:`) — edit script without retiming | Frame-indexed (`useCurrentFrame()`) | Registered HTML/JS timelines |
| **Static Graphics (`images[]`)** | **First-class batch PNG/JPEG/WebP** (`j2v images`, HiDPI `scale`, alpha, zero FFmpeg) | Single-frame `renderStill` via Chromium | Video-focused HTML capture |
| **Agent & Server Interface** | **Built-in stdio + HTTP MCP**, embedded `j2v docs`, `j2v strip` contact sheets, `--inspect-overlay` | CLI + Agent Skills + Lambda/Studio | CLI + Agent Skills + Studio app |

### Key Features

- **Zero Browser Overhead:** One self-contained native binary with bundled fonts and vendored offline icon packs (`lucide`, `tabler`, `simple`, `material`). No `node_modules`, no Chromium processes, and predictable memory usage in Docker or CI.
- **Narration-First DAG Timelines:** Anchor animations, callouts, charts, and captions directly to spoken words (`vo@word:launch`) or sibling animation milestones (`title@in:end + 0.2s`). Change a sentence in your script and the entire timeline recalculates in under 1 ms.
- **Familiar Web Layout & Styling:** Flexbox, CSS Grid, Inline Formatting Context, `@keyframes`, SVG SMIL (`<animate*>`), Oklab color interpolation, and 292 implemented CSS properties verified against offline WPT conformance vectors.
- **One Engine for Video *and* Images:** Author `scenes[]` for narrated MP4/WebM videos or `images[]` for multi-size social kits, YouTube thumbnails, OG cards, and transparent PNG/WebP stickers—sharing the exact same themes, templates, and overlays.
- **Rich Built-in Visual Nodes:** Syntax-highlighted code blocks (`rich-code`), animated charts, layered diagrams, terminals, tables, QR codes, Lottie, waveforms, karaoke captions, plus optional `cdylib` plugins for RaTeX/LaTeX math (`j2v-math`) and 3D scenes (`j2v-3d`).
- **Fast Visual QA Loop for Agents:** Validate JSON in `<2 ms`, extract keyframes (`j2v frame`) or multi-scene contact sheets (`j2v strip`) with layout bounding-box overlays (`--inspect-overlay`), and patch targeted fields via RFC 6902 `j2v patch`.

---

## Hello World (`hello.json`)

A complete 1080p animated video in ~30 lines of JSON — Flexbox layout, entrance presets, and animation-event DAG timing (`title@in:end + 0.15s`) with zero frame math:

```json
{
  "version": "1.0",
  "meta": { "title": "Hello J2V", "width": 1920, "height": 1080, "fps": 30 },
  "scenes": [
    {
      "id": "intro",
      "duration": "4s",
      "background": "#0f172a",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "width": "100%", "height": "100%",
            "display": "flex", "flexDirection": "column",
            "alignItems": "center", "justifyContent": "center", "gap": "20px"
          },
          "children": [
            {
              "tag": "h1", "id": "title",
              "content": "Hello, J2V.",
              "style": { "fontSize": "96px", "fontWeight": 800, "color": "#f8fafc" },
              "animationIn": { "preset": "slideUp", "duration": "0.6s" }
            },
            {
              "tag": "p", "id": "subtitle",
              "start": "title@in:end + 0.15s",
              "content": "Native Rust + Google Skia — zero browser.",
              "style": { "fontSize": "36px", "color": "#38bdf8" },
              "animationIn": { "preset": "fadeIn", "duration": "0.5s" }
            }
          ]
        }
      ]
    }
  ]
}
```

```bash
j2v validate hello.json && j2v render hello.json -o .j2v/hello.mp4
```

---

## Quickstart

### Portable Binary (Zero Toolchain)
Download and extract the latest release archive (`j2v-v<version>-<os>-<arch>`) containing the standalone `j2v` binary, bundled fonts, optional `extensions/` (`j2v_math`, `j2v_3d`), `examples/`, and offline `docs/`:

```bash
# 1. Validate syntax, layout, and timeline references (< 2ms)
./j2v validate examples/showcase.json

# 2. Extract a single 1080p keyframe to PNG (~150ms)
./j2v frame examples/showcase.json -t 1.0s -o .j2v/preview.png

# 3. Generate a multi-frame filmstrip contact sheet (~250ms)
./j2v strip examples/showcase.json -n 6 -c 3 -o .j2v/filmstrip.png

# 4. Batch-render static / motion-frozen images (PNG, JPEG, WebP — zero FFmpeg)
./j2v images examples/social-kit-images.json -o .j2v/social-kit

# 5. Render full MP4 (requires ffmpeg on PATH)
./j2v render examples/showcase.json -o .j2v/showcase.mp4
```

> **FFmpeg Note:** `validate`, `patch`, `duration`, `inspect`, `frame`, `strip`, `images`, `svg-to-png`, `docs`, `nodes`, `styles`, `skill`, and `mcp` run **100% natively without FFmpeg**. Only video `j2v render` pipes YUV frames to `ffmpeg` (`winget install Gyan.FFmpeg` / `brew install ffmpeg` / `sudo apt install ffmpeg`).

#### Add J2V to your PATH

Move the extracted folder somewhere permanent (e.g. `C:\Tools\j2v-v0.1.22-windows-x64` on Windows, `~/tools/j2v-v0.1.22-linux-x64` on Linux) and add **that folder** to your user `PATH` once — then `j2v`, `j2v-server`, and `j2v-preview` run from any terminal. Add the folder itself rather than copying just `j2v.exe`/`j2v` elsewhere: bundled fonts are resolved from `<exe_dir>/assets/fonts`.

**Windows (PowerShell, permanent user PATH — no admin needed):**

```powershell
$dir = "C:\Tools\j2v-v0.1.22-windows-x64"   # folder containing j2v.exe
$userPath = [Environment]::GetEnvironmentVariable("Path", "User")
if (($userPath -split ';') -notcontains $dir) {
    [Environment]::SetEnvironmentVariable("Path", "$userPath;$dir".Trim(';'), "User")
}
# reopen your terminal, then verify:
j2v --help
```

Prefer the GUI? Open *"Edit the system environment variables"* → *Environment Variables…* → under *User variables* select `Path` → *Edit…* → *New* → paste the folder path. For the current session only, `$env:Path += ";$dir"` is enough.

**Linux/macOS (bash/zsh):**

```bash
# adjust the folder to where you extracted it; use ~/.zshrc instead of ~/.bashrc if you run zsh
echo 'export PATH="$HOME/tools/j2v-v0.1.22-linux-x64:$PATH"' >> ~/.bashrc
source ~/.bashrc
j2v --help
```

### AI Agent Setup
```bash
# Install J2V agent skills (j2v-video, j2v-image, j2v-server-video-author, j2v-rhai-templates)
j2v skill install --skill all --force

# Or link all repo skills (including j2v-brag) into .agents/skills/
bash scripts/link-skills.sh                                     # Linux / macOS
powershell -ExecutionPolicy Bypass -File scripts/link-skills.ps1 # Windows

# Start the native stdio MCP server (Cursor, Claude, OpenCode, etc.)
j2v mcp
```

---

## Architecture Overview

J2V is organized as a modular Rust workspace (see [`docs/explanation/architecture.md`](docs/explanation/architecture.md) and [`AGENTS.md`](AGENTS.md) for engine internals):

| Crate / App | Responsibility |
| :--- | :--- |
| **`j2v-types`** | Serde AST (`Project`, `Scene`, `Node`, `Style`), CSS cascade/units, `${var}` substitution, RFC 6902 validator |
| **`j2v-css`** | Load-time CSS compiler (`lightningcss`), selector matching, `@keyframes`, built-in `.animate-*` utilities |
| **`j2v-timeline`** | Nom timeline grammar, topological DAG solver, cycle detection, word-sync & reading-pace estimator |
| **`j2v-animation`** | Cubic-bezier/spring easings, presets, transforms, Oklab color lerp, CSS `@keyframes` runtime, scene transitions |
| **`j2v-layout`** | Taffy Flexbox/Grid bridge and intrinsic HarfBuzz text measurement |
| **`j2v-template`** | Reusable components, slots, Rhai sandbox, `={{ }}` & `onFrame` frame pre-baking |
| **`j2v-agent-script`** | Workspace-jailed `run_rhai` automation runtime (`fs_*`, JSON, regex, XML, word-anchor helpers) |
| **`j2v-render`** | Parallel Google Skia rasterizer, SkParagraph, shaders, particles, charts, diagrams, tables, terminals |
| **`j2v-icons`** | Offline vendored icon packs (`lucide`, `tabler`, `simple`, `material`) |
| **`j2v-audio`** | Symphonia decoders, Rubato 48 kHz FFT resampler, equal-power mixer, multi-provider TTS & disk cache |
| **`j2v-encoder`** | Zero-disk-IO YUV420p/YUVA420p pipe to FFmpeg, hardware encoder probing, contact-sheet filmstrips |
| **`j2v-docs`** | Embedded `docs/**/*.md` catalog, ranked search, section slicing, and skill stub generator |
| **`j2v-live-core`** | Headless live playback engine (scaled render pool, 128 MB frame LRU, 48 kHz `cpal` audio clock) |
| **`j2v-preview`** | Native desktop live preview app (`apps/j2v-preview`) with scrubbing, frame step, and quality switch |
| **`j2v-cli`** | Standalone CLI (`j2v`) and stdio MCP server (`j2v mcp`) |
| **`j2v-server`** | HTTP microservice (`j2v-server`) with streamable MCP, async render queue, process isolation, and dashboard |
| **`j2v-math`** / **`j2v-3d`** | Optional runtime `cdylib` plugins for RaTeX/LaTeX equations and WGPU/Kiss3d 3D scenes |

---

## CLI Commands Overview

Full flag and MCP tool documentation lives in [`docs/reference/cli-and-mcp.md`](docs/reference/cli-and-mcp.md).

| Command | Purpose |
| :--- | :--- |
| `j2v validate` | Structural, semantic, CSS, and timeline validation with RFC 6902 pointers & fuzzy suggestions |
| `j2v patch` | Apply RFC 6902 JSON Patch operations (`--dry-run`, stdin piping, post-patch validation) |
| `j2v frame` | Extract a single keyframe (`png`/`jpeg`/`webp`) at absolute or relative time (`hero@75%`) |
| `j2v strip` | Generate a labeled multi-frame filmstrip / contact sheet across scenes |
| `j2v images` | Batch-render static or motion-frozen multi-image packs (`images[]`) to PNG/JPEG/WebP with HiDPI `scale` & alpha support |
| `j2v svg-to-png` | Rasterize standalone static or SMIL-animated SVG (`--time`) directly to PNG without a project or FFmpeg |
| `j2v render` | Stream-render MP4 (hardware-accelerated `auto`/`nvenc`/`videotoolbox`/`vaapi`) or transparent WebM (`--alpha`) |
| `j2v preview` | Launch interactive native desktop live preview window |
| `j2v duration` / `inspect` | Resolve timeline DAG, scene bounds, and `@word:` alignment spans in <1 ms |
| `j2v split` / `bundle` | Split monolithic projects into `$ref` scene files or bundle them back into one JSON |
| `j2v mcp` | Run the native stdio Model Context Protocol server |
| `j2v docs` / `nodes` / `styles` | Query embedded documentation, node specs, and CSS properties offline |
| `j2v icons` / `templates` | Search/preview vendored icons and inspect bundled component templates |
| `j2v voices` / `config` / `assets` | Discover TTS voices, configure providers, fetch licensed photos, and preview audio |
| `j2v skill` | Install/print embedded agent skills (`j2v-video`, `j2v-image`, `j2v-server-video-author`, `j2v-rhai-templates`) |

---

## Documentation Map

- **Documentation Portal:** [`docs/README.md`](docs/README.md) (Tutorials, How-To Guides, Reference, Explanation)
- **AI Agent Docs & Entrypoints:** [`docs/agent/README.md`](docs/agent/README.md) · [`docs/llms.txt`](docs/llms.txt) · [`skills/README.md`](skills/README.md)
- **Configuration & Deployment:** [`CONFIG.md`](CONFIG.md) · [`DEPLOYMENT.md`](DEPLOYMENT.md) · [`docker-compose.yml`](docker-compose.yml) · [`.env.example`](.env.example)
- **Engine Contributor Guide:** [`AGENTS.md`](AGENTS.md)

---

## Building from Source

Requires **Rust 1.80+**, C/C++ build tools (`clang`/`pkg-config` + `libfontconfig1-dev` on Linux; Xcode CLT on macOS; Visual Studio 2022 C++ + LLVM + Ninja on Windows), and `ffmpeg` for `render`.

```bash
# Core CLI + optional dynamic extensions
cargo build --release -p j2v-cli
cargo build --release -p j2v-math
cargo build --release -p j2v-3d

# Package a portable distribution archive
./scripts/package.sh                                          # Linux / macOS
powershell -ExecutionPolicy Bypass -File scripts/package.ps1  # Windows
```

> **Windows `MAX_PATH` Note:** Enable Windows Long Paths or set `$env:CARGO_TARGET_DIR = "C:\rust\target"` and `$env:CARGO_HOME = "C:\rust\cargo_home"` before building. See [`AGENTS.md`](AGENTS.md) and [`scripts/GUIDE.md`](scripts/GUIDE.md) for packaging and CI details.

---

## Licensing & Third-Party Model Notices

### J2V Engine License
J2V is licensed under the **J2V Source-Available License & Community Trust Covenant** (see [LICENSE](LICENSE)).
- **Free for Individuals & Small Teams ($\le 2$ people)**: Free to view, compile, study, and create videos for personal channels, portfolio, and freelance client work.
- **Commercial License Required**: Any company, agency, studio, or organization with **3 or more people** (employees + contractors) or enterprise backend pipeline deployments requires a written commercial license from **ThinTake (OPC) Private Limited**.
- **Community Trust Covenant**: Permanently guarantees that if ThinTake ever closes the source code or paywalls the free tier, the entire software automatically and irrevocably converts to the **GNU General Public License v3.0 (GPLv3)**.

### Speech Aligner Model License (`mms-300m-1130-forced-aligner-ONNX`)
- J2V supports optional sub-millisecond speech-to-text token alignment via the [`onnx-community/mms-300m-1130-forced-aligner-ONNX`](https://huggingface.co/onnx-community/mms-300m-1130-forced-aligner-ONNX) model family (derived from Meta's Massively Multilingual Speech project).
- **License Notice**: Meta's MMS model weights and their derived ONNX exports are licensed under the **Creative Commons Attribution-NonCommercial 4.0 International (CC-BY-NC 4.0)** license.
- **No Bundled Weights**: J2V **never bundles** these model weights into the engine binary, releases, or git repository. Users running the forced-alignment service (e.g. via `docker-compose.yml` or `examples/align-server/`) are responsible for ensuring compliance with Meta's CC-BY-NC 4.0 non-commercial terms, or substituting commercially permissive alignment models (e.g. Apache-2.0 whisper-based aligners) for commercial enterprise deployments.

### Speech Aligner Model License (WhisperX, `services/whisperx-aligner/`)
- J2V optionally supports the [WhisperX](https://github.com/m-bain/whisperX) forced aligner (`services/whisperx-aligner/`, opt-in `whisperx-aligner` profile in `services/docker-compose*.yaml`) as an alternative to the MMS aligner above. It exposes the same `/align` contract and aligns the known narrator transcript to audio with wav2vec2 CTC models; only WhisperX's alignment component is used (no Whisper ASR or diarization models).
- **Software License**: The WhisperX library is licensed under the **BSD 2-Clause License**.
- **English Model (baked into the aligner image)**: [`facebook/wav2vec2-base-960h`](https://huggingface.co/facebook/wav2vec2-base-960h) is licensed under the **Apache License 2.0** — a commercially permissive alternative to the CC-BY-NC MMS weights for English narration.
- **Per-Language Models (downloaded on first use, not in this repository)**: licenses vary by model and are stated on each model's Hugging Face repository / torchaudio bundle page. In particular, the default French/German/Spanish/Italian VoxPopuli wav2vec2 models (`VOXPOPULI_ASR_BASE_10K_*`, via torchaudio) are licensed under **CC-BY-NC 4.0** (see [torchaudio's bundle documentation](https://docs.pytorch.org/audio/stable/generated/torchaudio.pipelines.VOXPOPULI_ASR_BASE_10K_DE.html)), and some Hugging Face-hosted defaults declare no license at all. Users running the WhisperX service for languages other than English are responsible for checking and complying with the specific model's license. No aligner weights are committed to this git repository or bundled into the J2V engine binary.

### Third-Party Software, Fonts & Subsystems
J2V incorporates open-source libraries, variable fonts, icon packs, and graphics subsystems under various permissive licenses (MIT, Apache-2.0, BSD-3-Clause, ISC, OFL-1.1) and weak copyleft (MPL-2.0).
For complete attribution statements, MPL-2.0 source availability notices, Google Skia & FreeType copyright notices, font licenses, and an exhaustive inventory of all third-party Rust crates, see [`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md).
