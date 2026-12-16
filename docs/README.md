# J2V Documentation Portal

Welcome to the technical documentation portal for **J2V (JSON-to-Video)**, a native, ultra-high-performance programmatic video rendering engine built in Rust and Google Skia (`skia-safe`).

J2V empowers developers and autonomous AI coding agents to render broadcast-quality, deterministic video directly from declarative JSON schemas with zero headless browser dependencies.

---

## For AI Agents (Fast Entrypoints)

Every guide in `docs/` is embedded in the `j2v` binary and served via MCP (`list_docs`, `get_doc`, `search_docs`, `list_nodes`, `get_node`, `search_styles`) and CLI (`j2v docs`, `j2v nodes`, `j2v styles`).

- [**`docs/llms.txt`**](llms.txt): Compact LLM-friendly index of all high-signal guides and references.
- [**Agent Docs Catalog (`docs/agent/`)**](agent/README.md): Single-source authoring workflows, 9 genre extensions, 6 scene blueprints, and compact node cheatsheets.
- [**Installable Agent Skills (`skills/`)**](../skills/README.md): `j2v-video`, `j2v-image`, `j2v-server-video-author`, `j2v-rhai-templates` (install via `j2v skill install --skill all --force`), and `j2v-brag`.

---

## The Diátaxis Documentation Map

J2V documentation is organized according to the [Diátaxis Framework](https://diataxis.fr/), separating documentation into four distinct quadrants based on user needs:

```mermaid
quadrantChart
    title J2V Diátaxis Documentation Framework
    x-axis Practical (Work) --> Theoretical (Knowledge)
    y-axis Acquisition (Learning) --> Application (Information)
    quadrant-1 "Reference (Information-oriented)"
    quadrant-2 "How-to Guides (Problem-oriented)"
    quadrant-3 "Tutorials (Learning-oriented)"
    quadrant-4 "Explanation (Understanding-oriented)"
    "01 Getting Started": [0.22, 0.25]
    "02 Narration & Sync": [0.28, 0.35]
    "03 Components & Templates": [0.35, 0.38]
    "Sync Animations to Speech": [0.22, 0.72]
    "Create Reusable Templates": [0.32, 0.82]
    "Frame Dynamics with Rhai": [0.38, 0.88]
    "Audio & Background Music": [0.18, 0.65]
    "Google & Custom Fonts": [0.25, 0.60]
    "Project Schema": [0.82, 0.90]
    "Timeline Grammar": [0.85, 0.78]
    "CSS Styles Reference": [0.90, 0.72]
    "Visual Nodes Dictionary": [0.78, 0.85]
    "Animation Presets & Easings": [0.75, 0.68]
    "CLI & MCP Reference": [0.72, 0.95]
    "Engine Architecture": [0.75, 0.25]
    "Narration DAG Solver": [0.88, 0.35]
    "Template Baking Lifecycle": [0.82, 0.28]
    "Strict 48kHz Audio Bus": [0.70, 0.18]
    "Parallel YUV Pipeline": [0.85, 0.22]
```

---

### 1. Tutorials (Learning-Oriented)
*Step-by-step practical lessons to guide newcomers through building their first videos.*

- [**Tutorial 01: Getting Started**](tutorials/01-getting-started.md): Install the CLI, configure FFmpeg, and render your first sample video.
- [**Tutorial 02: Narration & Timeline Sync**](tutorials/02-narration-and-sync.md): Synchronize visual elements dynamically to spoken voiceover using relative anchors.
- [**Tutorial 03: Components & Templates**](tutorials/03-components-and-templates.md): Build modular video projects using reusable templates, props, and slots.

---

### 2. How-To Guides (Problem-Oriented)
*Goal-oriented recipes solving concrete video production challenges.*

- [**How to Sync Animations to Speech**](how-to/sync-animations-to-speech.md): Anchor element lifecycles, keyframes, and transitions directly to voiceover events.
- [**How to Create Reusable Templates**](how-to/create-reusable-templates.md): Build reusable UI cards and layout components with slot distribution and schema validation.
- [**How to Script Frame Dynamics with Rhai**](how-to/script-frame-dynamics-rhai.md): Use `onFrame` hooks and `={{ ... }}` reactive expressions for dynamic procedural visuals.
- [**How to Manage Project-Level Audio & Music**](how-to/project-level-audio-and-music.md): Configure background audio, volume curves, equal-power panning, and multi-track mixing.
- [**How to Use Google & Custom Fonts**](how-to/use-google-and-custom-fonts.md): Load custom TTF/OTF typefaces, configure Google Fonts auto-downloading, and manage font caching.
- [**How to Configure Scene Transitions**](how-to/configure-scene-transitions.md): Configure cinematic cuts, wipes, dissolves, and procedural glitch transitions.
- [**How to Render Hardware-Accelerated 3D**](how-to/render-hardware-accelerated-3d.md): Render 3D geometric primitives, glTF/GLB models, and timeline math animations via WGPU/Kiss3d.
- [**How to Render and Animate RaTeX Equations**](how-to/render-ratex-math-formulas.md): Typeset LaTeX equations with embedded KaTeX fonts and morph between equation states.
- [**How to Perform Surgical JSON Patching**](how-to/surgical-json-patching.md): Use RFC 6902 JSON patches for automated, non-destructive AI agent video editing.
- [**How to Deploy with Docker / Coolify / Dokploy**](how-to/deploy-docker-coolify-dokploy.md): Run `j2v-server`, TTS, and forced-alignment services in containers.
- [**How to Configure OIDC (Pocket ID)**](how-to/configure-oidc-pocket-id.md): Protect `j2v-server` with OpenID Connect authentication.

---

### 3. Reference (Information-Oriented)
*Exhaustive, structured technical descriptions, syntax specifications, and API dictionaries.*

- [**Project Schema Specification**](reference/project-schema.md): Complete JSON schema data model for `Project`, `Scene`, `Node`, and metadata.
- [**Image Projects Reference (`images[]`)**](reference/image-projects.md): Static / motion-frozen multi-image packs — settled vs `at` sampling, `$ref`, HiDPI `scale`, transparent PNG/WebP, quality encoding, `j2v images`, `render_images`, and HTTP image endpoints.
- [**Timeline Grammar Reference**](reference/timeline-grammar.md): Syntax rules for time expressions, dynamic bounds (`until:`), and trigger arrays.
- [**CSS Styles & Layout Reference**](reference/css-styles.md): Complete list of supported CSS properties, box models, Flexbox, Grid, and units.
- [**Visual Nodes Dictionary**](reference/nodes/README.md): Master catalog of all built-in visual and structural nodes:
  - [Containers & Layout (`div`, `grid`, `callout`)](reference/nodes/containers.md)
  - [Typography & Text (`text`)](reference/nodes/typography.md)
  - [Code & Terminal (`code`, `rich-code`, `terminal`)](reference/nodes/code-and-terminal.md)
  - [Data Display (`chart`, `counter`, `ticker`, `progress`)](reference/nodes/data-display.md)
  - [Data Tables (`table`)](reference/nodes/tables.md)
  - [Media Nodes (`image`, `video`, `audio`, `narrator`)](reference/nodes/media.md)
  - [Graphics & FX (`svg`, `qrcode`, `particles`)](reference/nodes/graphics-and-fx.md)
  - [Vendored Icons (`icon`)](reference/nodes/icons.md)
  - [Diagrams & Flowcharts (`diagram`, `flow`)](reference/nodes/diagram.md)
  - [Math & 3D (`math`, `three-d`)](reference/nodes/math-and-3d.md)
  - [Interactive & Cues (`camera`, `cursor`, `callout`, `compare`, `presenter`)](reference/nodes/interactive-and-cues.md)
- [**Animation Presets & Easings**](reference/animation-presets-easings.md): Cubic-bezier presets, physical springs, and keyframe mechanics.
- [**Scene Transitions Reference**](reference/scene-transitions.md): Transition presets (`fade`, `wipe`, `slide`, `glitch`, `pixelate`, etc.) and blend masks.
- [**Audio & TTS Reference**](reference/audio-and-tts.md): TTS engine configuration, voice parameters, and audio stream attributes.
- [**Fonts & Typography Reference**](reference/fonts-and-typography.md): Typeface resolution, text layout metrics, and HarfBuzz shaping properties.
- [**Plugins & Extensions Overview**](reference/plugins-and-extensions.md): Architectural overview and navigation hub across all extension mechanisms.
- [**Reusable Component Templates Reference**](reference/templates.md): Custom semantic tags, property schemas, slot distribution, and namespacing.
- [**Rhai Scripting Reference**](reference/rhai-scripting.md): Sandboxed template scripting engine, operations budgets, standard library, and `fragment()` API.
- [**Agent Rhai Sandbox Reference (`run_rhai`)**](reference/agent-rhai-sandbox.md): Workspace-jailed Rhai automation runtime (`fs_*`, JSON, regex, word-anchor helpers, quotas, and tenant isolation).
- [**Frame Dynamics & Pre-Baking Reference**](reference/frame-dynamics.md): Reactive expressions `={{ ... }}`, `onFrame` hooks, audio analysis, and the `BakedNodeFrames` model.
- [**Dynamic C ABI Plugins Reference**](reference/dynamic-plugins.md): Standalone C ABI extensions (`j2v-math`, `j2v-3d`), search paths, and fallback cards.
- [**CLI Commands & Native MCP Reference**](reference/cli-and-mcp.md): Complete command-line arguments, profiling flags, and Model Context Protocol tool specifications.

---

### 4. Explanation (Understanding-Oriented)
*Architectural deep dives, design rationale, and conceptual models.*

- [**Engine Architecture: Native Rust + Skia vs Headless Browsers**](explanation/architecture.md): Why J2V replaces Chromium with native C++/Rust throughput, zero DOM reflow overhead, and deterministic frame evaluation.
- [**The Narration-First Timeline Paradigm & DAG Solver**](explanation/narration-dag-solver.md): Graph theory algorithms, topological sorting, cycle detection, and two-phase speech duration reconciliation.
- [**Template Expansion & Frame Pre-Baking**](explanation/template-expansion-and-baking.md): Two-phase execution lifecycle and the zero-scripting parallel rasterization invariant.
- [**Audio Architecture: Strictly 48 kHz Master Bus & Rubato Sinc Resampling**](explanation/audio-pipeline.md): Mathematical principles of equal-power panning, float32 accumulation headroom, and bit-transparent decoding.
- [**Parallel Rendering & Planar YUV Pipeline**](explanation/parallel-rendering-and-yuv.md): Multi-core Skia surface isolation, font thread safety (`font_lock`), in-worker SIMD YUV conversion, and kernel pipe optimization.

---

## Quick Reference Cheat Sheet

### Essential CLI Commands

```powershell
# Validate project syntax and check RFC 6902 paths
j2v validate project.json

# Render full video to MP4 with hardware acceleration
j2v render project.json -o output.mp4 --encoder auto

# Extract a single keyframe at an exact relative timestamp
j2v frame project.json -t "voiceover@50%" -o preview.png

# Generate an 8-frame filmstrip contact sheet
j2v strip project.json -n 8 -c 4 -o filmstrip.png

# Query total duration and scene breakdowns without rendering
j2v duration project.json

# Inspect project structure, node count, and asset dependencies
j2v inspect project.json

# List available TTS voices from the configured service catalog
j2v voices

# Launch the native Model Context Protocol (MCP) server for AI agents
j2v mcp
```

### Timeline Anchor Expressions

| Expression | Meaning | Example |
| :--- | :--- | :--- |
| `1.5s` / `500ms` / `45f` | Absolute time offset | `"start": "2.5s"` |
| `nodeId@start` | Starts when target node starts | `"start": "narrator_1@start"` |
| `nodeId@end` | Starts immediately after target node finishes | `"start": "narrator_1@end"` |
| `nodeId@start + 0.3s` | Starts with offset relative to target start | `"start": "hero@start + 0.3s"` |
| `nodeId@50%` | Anchors to percentage of target lifespan | `"start": "speech@50%"` |
| `until:nodeId@start\|1.5s` | Stretches until target starts, with minimum duration floor | `"duration": "until:step2@start\|2.0s"` |
| `triggerBy: [...]` | Triggers when the latest dependency in list resolves | `"triggerBy": ["voice@end", "timer@end"]` |

### Core Visual Nodes

| Node Tag | Description | Primary Attributes |
| :--- | :--- | :--- |
| `narrator` | First-class speech timeline anchor (TTS or voice track) | `text`, `voice`, `pace`, `volume` |
| `div` | Box-model layout container (Flexbox / CSS Grid) | `style` |
| `text` | Typography node with auto-sizing and typewriter reveal | `content`, `style.fontSize`, `style.color` |
| `code` | Syntax-highlighted code block with line numbering | `code`, `language`, `theme`, `lineNumbers` |
| `terminal` | Interactive CLI terminal emulator with typing caret | `lines`, `prompt`, `theme`, `typingSpeed` |
| `chart` | Data visualization (bar, line, area, donut, radar) | `chartType`, `data`, `colors`, `animate` |
| `callout` | Highlighted callout card with icon badge | `title`, `type` (`info`, `warning`, `tip`, `danger`) |
| `counter` | Animated numeric counter with number formatting | `from`, `to`, `prefix`, `suffix`, `format` |
| `qrcode` | High-density ISO/IEC 18004 QR code matrix | `value`, `ecLevel` (`L`, `M`, `Q`, `H`), `color` |
| `particles` | Procedural particle system (confetti, snow, embers) | `preset`, `count`, `gravity`, `speed` |
| `audio` | Background music or sound effect stem | `src`, `volume`, `pan`, `playbackRate`, `loop` |

### Standard Transition Presets

Available for scene cut transitions (`scene.transition.preset`):
- **Cuts & Blends**: `cut`, `fade`, `dissolve`, `fadeToBlack`
- **Directional Slides**: `slideLeft`, `slideRight`, `slideUp`, `slideDown`
- **Wipes**: `wipe`, `diagonalWipe`, `radialWipe`, `blinds`
- **Artistic & VFX**: `glitch`, `pixelate`, `paintBrush`, `liquidStreaks`, `liquidDrops`, `pageTurn`
