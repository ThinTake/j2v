# AGENTS.md — J2V Engine Developer & Coding Agent Guide

> **Scope:** Strictly for **AI coding agents and human developers modifying the J2V Rust codebase**. For end-user video authoring, use [`docs/agent/SKILL.md`](docs/agent/SKILL.md), [`skills/README.md`](skills/README.md), or `j2v docs list --audience agent`.

J2V is a native JSON-to-Video rendering engine in Rust + Google Skia (`skia-safe`) with zero browser/Chromium dependencies. Narration drives a declarative timeline DAG so visuals stay synchronized when speech changes. Architectural deep dives live in [`docs/explanation/`](docs/explanation/architecture.md).

---

## 1. Workspace Layout (17 Crates + Desktop Preview App)

| Crate / App | Responsibility |
| :--- | :--- |
| `crates/j2v-types` | Core AST (`Project`, `Scene`, `Node`, `Style`), CSS cascade/units, `${var}` substitution, RFC 6902 validator |
| `crates/j2v-css` | Load-time CSS compiler (`lightningcss`), selector matching, shorthand decomposition, `@keyframes` |
| `crates/j2v-timeline` | Nom time grammar parser, topological DAG solver, cycle detection, word-sync & pace estimation |
| `crates/j2v-animation` | Cubic-bezier/spring easings, presets, transforms, Oklab color lerp, CSS `@keyframes` runtime, transitions |
| `crates/j2v-layout` | Taffy Flexbox/Grid bridge and intrinsic HarfBuzz text measurement |
| `crates/j2v-render` | Parallel Skia rasterizer, SkParagraph, shaders, particles, charts, diagrams, tables, terminals, YUV420p |
| `crates/j2v-template` | Reusable component expansion, slots, Rhai sandbox, `={{ }}` / `onFrame` frame pre-baking |
| `crates/j2v-agent-script` | Workspace-jailed `run_rhai` automation sandbox (`fs_*`, JSON, regex, XML, word-anchor helpers) |
| `crates/j2v-icons` | Zero-dep vendored icon packs (`lucide`, `tabler`, `simple`, `material`) in `data/icons.pack` |
| `crates/j2v-audio` | Symphonia decoders, Rubato FFT 48 kHz resampler, mix bus, multi-provider TTS & disk cache |
| `crates/j2v-encoder` | Zero-disk-IO YUV420p/YUVA420p pipe to FFmpeg, hardware encoder probing, contact-sheet filmstrips |
| `crates/j2v-docs` | Compile-time embedded `docs/**/*.md` catalog, search/section slicing, and `j2v skill install` generator |
| `crates/j2v-live-core` | Headless live playback engine (scaled Skia render pool, 128 MB LRU cache, 48 kHz `cpal` audio clock) |
| `crates/j2v-cli` | Standalone `j2v` CLI binary and native stdio MCP server (`j2v mcp`) |
| `crates/j2v-server` | HTTP microservice with streamable MCP, async render queue, child-process isolation, TTL cleaner |
| `crates/j2v-math` | Optional `cdylib` plugin: RaTeX/LaTeX equation layout with embedded KaTeX fonts (loaded via `libloading`) |
| `crates/j2v-3d` | Optional `cdylib` plugin: WGPU + Kiss3d hardware-accelerated 3D primitives & glTF/GLB models |
| `apps/j2v-preview` | Standalone native desktop preview app (excluded from root workspace; see [`apps/j2v-preview/AGENTS.md`](apps/j2v-preview/AGENTS.md)) |

---

## 2. Build, Test & Verification Commands

### Cross-Platform Prerequisites
- **Rust:** Stable 1.80+ (`rustup default stable`).
- **FFmpeg:** Required on `PATH` only for `j2v render` (`validate`, `duration`, `frame`, `strip`, `docs`, `mcp` run natively without FFmpeg).
- **Windows `MAX_PATH` Fix (Critical):** Before running `cargo` on Windows PowerShell, redirect paths to avoid 260-char Skia/C++ build failures:
  ```powershell
  $env:CARGO_TARGET_DIR = "C:\rust\target"; $env:CARGO_HOME = "C:\rust\cargo_home"
  ```

### Standard Dev Loop
Always run `python3 scripts/check-docs.py` **before building** so embedded doc/skill drift, broken links, or hardcoded local file URIs are caught before `j2v-docs` compiles them into the binary.

```bash
# 1. Pre-build doc & skill integrity gate (run before cargo build)
python3 scripts/check-docs.py

# 2. Fast workspace check & targeted tests
cargo check --workspace
cargo test -p j2v-types          # AST, CSS cascade, RFC 6902 validator
cargo test -p j2v-timeline       # Nom parser, DAG solver, word sync
cargo test -p j2v-animation      # Easings, transforms, Oklab, typing
cargo test -p j2v-layout         # Taffy bridge, HarfBuzz metrics
cargo test -p j2v-template       # Expansion, slots, Rhai, pre-baking
cargo test -p j2v-audio          # Decoders, 48 kHz resampler, TTS cache
cargo test -p j2v-render         # Skia painters, parallel renderers
cargo test -p j2v-docs           # Embedded docs, search, skill parity
cargo test -p j2v-cli            # CLI args, time selectors, MCP

# 3. Build CLI & optional plugins
cargo build -p j2v-cli
cargo build -p j2v-math
cargo build -p j2v-3d

# 4. Full self-check (docs integrity + workspace tests + example corpus)
bash scripts/selfcheck.sh
```

### Visual Regression & Profiling (Always Output to `.j2v/`)
Never leave `.png`, `.mp4`, `.webm`, or `.wav` artifacts in the repo root, `examples/`, or `crates/`. Always write scratch outputs to git-ignored `.j2v/`:

```bash
mkdir -p .j2v
./target/debug/j2v validate examples/narrator-demo.json --json
./target/debug/j2v frame examples/narrator-demo.json -t "scene-english-narration@50%" -o .j2v/preview.png
./target/debug/j2v strip examples/narrator-demo.json -n 8 -c 4 -o .j2v/filmstrip.png
J2V_PROFILE=1 ./target/debug/j2v render examples/text-showcase-test.json -o .j2v/test.mp4
```

---

## 3. Non-Negotiable Engine Invariants

1. **Zero-Allocation Render Loops:** `paint_node` in [`crates/j2v-render/src/painter.rs`](crates/j2v-render/src/painter.rs) borrows `&node.attrs` and `node.style.as_ref()`. Never clone `Node`, `Style`, or `attrs` on the hot path. Transform/opacity CSS animations use `evaluate_css_transform_opacity_with_base` + per-thread `CSS_SPEC_CACHE`.
2. **Zero Scripting Inside Skia Render Workers:** Never execute Rhai during frame rasterization. All `{{ }}` expansion happens at load time (`j2v-template/src/expander.rs`) and all `={{ }}` / `onFrame` dynamics pre-bake into `BakedNodeFrames` (`frame_baker.rs`) before parallel rendering.
3. **Thread Safety (`fonts::font_lock`):** System font resolution (fontconfig / DirectWrite) is not thread-safe. Always hold `fonts::font_lock` when creating/shaping a new `SkParagraph`; cached paragraphs are read lock-free.
4. **Strict 48 kHz `f32` Stereo Audio Bus:** Resample every input stream once via Rubato FFT sinc interpolation before mixing ([`docs/explanation/audio-pipeline.md`](docs/explanation/audio-pipeline.md)).
5. **Structured Errors (`thiserror`):** Library crates must return typed errors — never `unwrap()`, `expect()`, or `panic!()` in rendering paths.
6. **Serde Contracts:** `#[serde(rename_all = "camelCase")]` everywhere; omit defaults/empty collections with `skip_serializing_if`.
7. **Relative Timeline Contracts:** Preserve `triggerBy`, `until:`, and `@word:` grammar/DAG semantics and keep tests in [`crates/j2v-timeline/src/`](crates/j2v-timeline/src/) green.
8. **Ephemeral Artifacts Stay in `.j2v/`:** Never commit rendered media or scratch JSON outside `.j2v/`.
9. **Vendored Icons & Single-Source Docs/Skills:**
   - Icons (`crates/j2v-icons/data/icons.pack`) are pinned offline via `scripts/icons/versions.json` (`python3 scripts/icons/sync.py --check`).
   - Edit agent skills in `docs/agent/` (not only `skills/`), then sync with `j2v skill install --skill all --force` and verify with `python3 scripts/check-docs.py`.

---

## 4. Common Gotchas

- **Dynamic plugins (`j2v-math`, `j2v-3d`):** Loaded at runtime via `libloading` from `J2V_RATEX_PLUGIN` / `J2V_3D_PLUGIN`, `<exe_dir>/`, `<exe_dir>/extensions/`, or `./target/{debug,release}/`. Missing plugins render a styled fallback card without crashing.
- **Transparent WebM (`--alpha`):** Requires `.webm` output (`libvpx-vp9`, `yuva420p`) and `meta.background: "transparent"`.
- **TTS & Aligner Services:** Sarvam AI needs `SARVAM_API_KEY`; local Supertonic runs on loopback port `7788` (`/v1/audio/speech`); offline duration falls back to word-count estimation (`estimate_narrator_duration`).
- **Subsystem Deep Dives:** [Architecture](docs/explanation/architecture.md) · [Narration DAG Solver](docs/explanation/narration-dag-solver.md) · [Template Baking](docs/explanation/template-expansion-and-baking.md) · [Audio Pipeline](docs/explanation/audio-pipeline.md) · [Parallel YUV Pipeline](docs/explanation/parallel-rendering-and-yuv.md)
