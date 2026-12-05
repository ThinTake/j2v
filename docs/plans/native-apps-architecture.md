# J2V Native Apps Architecture Specification (`j2v-preview` & `j2v-studio`)

> **Status:** Draft Architecture Spec  
> **Companion Doc:** [`docs/plans/native-studio-preview.md`](./native-studio-preview.md)  
> **Scope:** Two standalone native Rust desktop applications built directly on top of the `j2v-*` workspace crates—completely independent of `j2v-server` (which remains strictly for MCP / remote rendering).

---

## 1. Product Split & Goals

We are building **two native Rust applications** backed by **one shared headless playback engine**:

1. **`j2v-preview` (Free & Source-Available CLI Preview Utility)**
   - Triggered directly from the CLI (`j2v preview <project.json>`).
   - Lets users scrub and play back a J2V project in real time without encoding an MP4.
   - Minimal, fast, read-only, and ships under the repository's source-available license.
2. **`j2v-studio` (Two-Mode Desktop Studio)**
   - **Mode 1 — Watch Agent (Hot-Reload Mode):** Watches `project.json` and all referenced files (`scenes/*.json`, `brand.json`, `templates/*.json`, `*.rhai`, `assets/*`) to preview live as an AI coding agent makes edits, with resilient fallback on invalid JSON, diagnostics, and 1-click "Copy for Agent" snippets.
   - **Mode 2 — Editor Mode:** Full visual creation and editing of J2V projects—property inspector, multi-track timeline trimming, scene/node authoring, template prop editing, RFC 6902 `json-patch` Undo/Redo, and background MP4/WebM export.

### Architectural Non-Goals
- **No `j2v-server` dependency:** Both apps link `j2v-types`, `j2v-timeline`, `j2v-template`, `j2v-audio`, `j2v-render`, and `j2v-encoder` in-process.
- **No WASM / browser runtime:** Native Skia (`skia-safe`), FFmpeg, `kiss3d`, and `libloading` stay native.
- **Zero GUI bloat in `j2v` CLI / Docker builds:** Headless `j2v render` and `j2v-server` binaries must never link windowing or GPU UI libraries (`wgpu`, X11/Wayland, Cocoa, Win32).

---

## 2. Workspace & Crate Boundaries

```text
j2v-rust (Free / Source-Available)
├── crates/j2v-live-core        # Headless live playback & inspect engine (NO GUI deps)
│   ├── coordinator.rs          # EngineCoordinator: Arc<ResolvedProject>, caches, commands
│   ├── render_pool.rs          # Skia CPU raster worker, adaptive 50%/100% scale, frame LRU
│   ├── audio_clock.rs          # Pre-mixed 48kHz stereo bus via cpal (sample-driven clock)
│   ├── inspect_bridge.rs       # Viewport <-> canvas hit-testing over abs_node_bounds
│   └── watcher.rs              # Feature-gated (`watch`) notify file watcher & dep graph
├── apps/j2v-preview            # App 1: Standalone Rune workspace (isolated from root [patch.crates-io])
└── crates/j2v-cli              # Adds `j2v preview <path>` -> execs sibling `j2v-preview`

j2v-studio (App 2: Two-Mode Desktop App — separate workspace crate or private repo)
└── Depends on j2v-live-core (with `watch`), j2v-types, j2v-template, j2v-encoder
    ├── mode_watch/             # Watch Agent Mode: hot-reload, diagnostics, Copy-for-Agent
    ├── mode_editor/            # Editor Mode: DocumentStore, Inspector, Timeline Editor
    ├── document_store.rs       # Multi-file JSON state + RFC 6902 json-patch Undo/Redo
    └── export_runner.rs        # Background --draft and full MP4/WebM render jobs
```

### Why Separate Workspace & Sibling Binary for `j2v preview`?
1. **`[patch.crates-io]` & Dependency Isolation:** `anomalyco/rune` requires root-level `[patch.crates-io]` overrides (`winit`, `wgpu-hal`, `naga`, `parley_engine`, `sctk-adwaita`, `accesskit_*`), whereas `j2v-3d` links `vendor/kiss3d` (`wgpu = "30"`, `winit = "0.30"`). Keeping `apps/j2v-preview` in its own standalone Cargo workspace (excluded from root `Cargo.toml`) avoids patch collisions and keeps headless CI/Docker builds of `j2v` and `j2v-server` completely free of desktop graphics dependencies.
2. **Seamless CLI UX:** When the user runs `j2v preview project.json [--time 4.2s]`, `j2v-cli` locates and spawns the sibling `j2v-preview` binary (passing the project path and flags). If `j2v-preview` is not installed alongside `j2v` or on `PATH`, it reports a clean end-user error.

---

## 3. Shared Headless Engine (`crates/j2v-live-core`)

Implements the GUI-agnostic engine defined in `docs/plans/native-studio-preview.md`:

- **Pure Random-Access Rendering:** Calls `j2v_render::render_project_frame` on background worker threads sharing immutable `RenderResources` (`FontRegistry`, `ImageCache`, `VideoCache`, `LottieCache`, `SvgCache`, `QrMatrixCache`, `AudioCache`, `MathCache`) plus `SceneLayoutCache`, `ParagraphCache`, and `BackgroundCache`.
- **Preview Quality & Scaled Rasterization:**
  - Supports `25%`, `50%`, `75%`, `100%`, and `Auto` (defaulting to `Auto`, which starts at `100%` and automatically steps down when Skia rasterization time exceeds the frame budget).
  - Uses `RenderContext::new_scaled(logical_w, logical_h, scale)` so Skia rasterizes directly at the scaled pixel dimensions while `SceneLayoutCache` remains in logical project coordinates (genuine raster speedup without layout shift).
- **Frame Ring-Buffer (LRU):** Memory-bounded LRU cache around the playhead with ahead-of-playhead pre-rendering for locked 30/60fps playback.
- **Audio-Driven Clock:** Pre-mixes the project audio bus once on load/reload into `Arc<Vec<f32>>` (48 kHz stereo) via `j2v-audio` and streams via `cpal` (with atomic volume/mute control and wall-clock fallback when muted/headless). Playback video timestamps derive strictly from the audio output sample counter so speech, captions, and presenter animations never drift.
- **Hit-Testing & Spatial Info (Phase 3 / `j2v-studio`):** Wraps `j2v_render::collect_frame_inspect_info()` and `SceneLayoutCache::abs_node_bounds` to map viewport `(x, y)` coordinates to the deepest hovered/clicked node.

### Clean UI Boundary
`j2v-live-core` communicates with any GUI frontend strictly through channels/handles:
- **UI → Engine (`EngineCommand`):** `LoadProject`, `SeekSeconds(f64)`, `SeekFrame(u64)`, `StepFrames(i64)`, `SetPlaying(bool)`, `TogglePlayPause`, `SetQuality(PreviewQuality)`, `SetVolume(f32)`, `SetMuted(bool)`, `Shutdown`.
- **Engine → UI (`EngineEvent`):** `FrameReady(FrameBuffer { width, height, timestamp, frame_index, quality_used, render_ms, rgba: Arc<[u8]> })`, `ProjectLoaded(ProjectSummary)`, `LoadFailed(String)`, `PlaybackStateChanged`, `QualityAdapted`, `AudioDeviceWarning`.

---

## 4. App 1: `j2v-preview` (Source-Available CLI Preview Utility)

**Launch:** `j2v preview <project.json> [--time <selector>] [--quality <25|50|75|100|auto>] [--muted]`

### Features
- **Live Canvas:** `rune::Pixels` RGBA8 texture blit (`SurfaceFit::Fit`) with alpha checkerboard backdrop for transparent projects and live resolution/render-time indicator.
- **Timeline Scrubber:** Scene boundary markers + seek slider + current timecode / total duration / frame index readout.
- **Transport Controls:**
  - `Space` / Play-Pause button: Play / Pause
  - `←` / `→` / Prev-Next buttons: Step ±1 frame (`Shift` = ±10 frames)
- **Volume Control:** Mute toggle (`M`) + 0%–100% volume slider controlling the 48 kHz audio bus in real time.
- **Preview Quality Switch:** `25% | 50% | 75% | 100% | Auto` (default `Auto`), allowing smooth playback when hardware cannot keep up with 100% quality.

### Explicitly Out of Scope for `j2v-preview`
- Continuous file-watching / hot-reload
- Editing, property inspection, or file writes
- Audio waveform rendering & `@word:` token rail
- Copy-for-Agent bridge & layout audit overlays
- Full MP4/WebM export UI

---

## 5. App 2: `j2v-studio` (Watch Agent + Editor)

### 5.1 Mode 1 — Watch Agent (Hot-Reload Mode)
Designed for real-time human-in-the-loop review while an AI agent edits project files:
- **Multi-File Watcher (`notify`, 100–150ms debounce):** Dynamically discovers and watches root `project.json`, `$ref` scene files (`scenes/*.json`), `brand.json`, referenced `templates/*.json` and `*.rhai` scripts, and referenced `assets/*`.
- **Atomic Reload & Last-Known-Good Fallback:** Parses, expands, resolves, and validates on a background thread. Invalid/half-written JSON never blanks the canvas—the last valid `Arc<ResolvedProject>` stays rendered while exact RFC 6902 validation errors surface in a non-blocking **Diagnostics Drawer**.
- **Granular Cache Invalidation:**
  - Scene file edited → re-resolve scene, evict only that scene from `SceneLayoutCache` + frame LRU; keep TTS and other scenes warm.
  - Asset edited → evict only that asset path from `SvgCache` / `ImageCache`.
  - Unchanged narrator text → reuse cached TTS WAV + `WordTiming` tables.
- **Playhead Modes:**
  - *Preserve Playhead (Default):* Stay at `t` (clamped to `[0, new_duration]`).
  - *Follow Agent Edits (Toggle):* Auto-jump to `@75%` of whichever scene file was just saved.
- **Rich Timeline Rail:** Scene rail with transition overlaps, 48kHz audio waveform envelope, clickable `@word:` token ticks, collapsible node bars, presenter action diamonds, and `I` / `O` loop markers.
- **Canvas Inspector & Copy-for-Agent Bridge:** Hover/click picking over `abs_node_bounds`, 1-click copy for `#id` (and `#code:line(N)`), `vo@word:<token> + offset`, and full contextual feedback snippets, plus toggleable QA overlays (safe zones, presenter trajectories, layout audit).

### 5.2 Mode 2 — Editor Mode
Turns the same project into an interactive visual editor without breaking modular JSON authoring:

#### Prerequisite: `SourceOrigin` Mapping in `j2v-template`
Because J2V expands `$ref` scenes, templates, slots, and variables before rendering, `j2v-template` must record a lightweight provenance map during expansion:
```rust
pub struct SourceOrigin {
    pub file: PathBuf,       // e.g. "scenes/02-metrics.json" or "project.json"
    pub json_pointer: String,// RFC 6901 pointer, e.g. "/nodes/3"
    pub template_call: Option<TemplateCallOrigin>, // If generated by a template
}
```
- **Direct nodes:** Edits patch `file` at `json_pointer`.
- **Template-expanded nodes:** Edits target the template call's `props` at `template_call` (or offer an explicit "Detach / Edit Template" action).

#### DocumentStore & Undo/Redo
- Every edit in Editor Mode is represented as an RFC 6902 `json-patch` (with its computed inverse patch) applied to the originating file in memory, immediately triggering an incremental re-resolve in `j2v-live-core`.
- Supports multi-step `Ctrl+Z` / `Ctrl+Shift+Z` Undo/Redo and atomic multi-file Save (`Ctrl+S`).

#### Mode Handoff & External-Change Conflict Safety
- **Watch Agent Mode:** Disk is the source of truth; UI is read-only.
- **Editor Mode:** `DocumentStore` is the source of truth; automatic disk overwrites pause.
  - Switching `Watch Agent → Editor`: snapshots current clean disk state into `DocumentStore`.
  - Switching `Editor → Watch Agent`: if dirty, prompts **Save & Watch** / **Discard & Watch** / **Cancel**.
  - External file change while Editor Mode has unsaved edits: shows a non-blocking conflict banner (**"Disk changed — Reload from Disk / Keep Editor Changes"**) so agent work and user edits never silently clobber each other.

#### Scoped Editor Capabilities (MVP → Full)
1. **Canvas Selection & Manipulation:**
   - Click-to-select via `InspectBridge`.
   - **Taffy Flexbox/Grid Dragging Rule:** Dragging a flex-flow child adjusts `transform: translate(dx, dy)` (or `margin` when opted in) rather than breaking flex layout; elements with `position: absolute` update `left`/`top` directly.
2. **Property Inspector:**
   - Content: text, code, narrator script, image/video/SVG `src`, icon picker (`j2v-icons`).
   - Style: typography, colors, padding/margin/gap, border/radius, opacity, transform.
   - Motion & Timing: `start`, `duration`, animation presets, easing, scene transitions.
   - Template Props: schema-driven form generated from `j2v-template` schema.
3. **Interactive Timeline Editing:**
   - Drag scene/node bar edges to trim `start` / `duration` (snapping to frames, scene boundaries, and `@word:` ticks).
   - Reorder scenes, insert new scenes/nodes/templates, adjust transition overlap duration.
4. **Background Export Controls:**
   - One-click `--draft` (720p 15fps) and full 1080p/4K MP4 or transparent WebM (`--alpha`) export via `j2v-encoder` with live FPS, ETA, and hardware encoder status (`nvenc`/`videotoolbox`/`libx264`).

---

## 6. GUI Framework Strategy (`anomalyco/rune` Primary, `egui` Fallback)

### Primary Choice: `anomalyco/rune` (MIT)
Selected specifically to maximize **AI-assisted development velocity**:
- **Deterministic Headless Verification:** Rune apps can run headlessly to capture PNG screenshots, dump the full element/accessibility tree, and execute scripted input—giving coding agents a closed-loop visual QA workflow matching J2V's own `capture_frame` + `inspect.rs`.
- **Fast Iteration:** `rune dev` supports UI hot-patching without full Rust rebuilds.
- **GPU-Accelerated & MIT Licensed:** Native Metal (`macOS`) / `wgpu` (`Windows`/`Linux`) rendering with dynamic pixel buffer support and MIT licensing compatible with both `j2v-preview` and `j2v-studio`.

### Risk Mitigation (Pre-Release Isolation)
Because `anomalyco/rune` is pre-release (pinned to a `dev` git rev, with Windows builds requiring MSYS2 `dlltool` on PATH):
1. Keep **100% of engine, cache, audio, watcher, and document-patching logic** inside `j2v-live-core` and `document_store.rs` with zero Rune imports.
2. Validate Rune on **`j2v-preview` (App 1)** first against two explicit Go/No-Go gates before building `j2v-studio`:
   - **Gate A (60fps Skia Blit):** Sustained 60fps RGBA8 texture upload from `j2v-live-core` while scrubbing 1080p projects with zero memory/atlas leaks.
   - **Gate B (Cross-Platform Packaging):** Clean reproducible builds on Linux, macOS, and Windows.
3. **Fallback:** If either gate fails, swap the thin UI shell to `egui` (`eframe` + `egui-wgpu`, MIT/Apache-2.0) without touching `j2v-live-core`.

---

## 7. Visual Design System (ThinTake v1.1 Flat-First)

Both apps share a single theme module aligned with ThinTake v1.1 Flat-First:
- **Strictly Flat-First:** Zero gradients, zero outer glows, zero backdrop blurs, zero drop shadows. Depth is established solely via 1px solid borders and surface shifts.
- **Dark Studio Surface Tokens:**
  - Primary Canvas / Viewport Backdrop: `#090D16` (Obsidian)
  - Elevated Panels (Timeline, Inspector, Diagnostics): `#111726` (Dark Elevated)
  - Structural 1px Borders: `#1E293B` (Border Dark)
  - Primary Text / Icons: `#FFFFFF` (Ink Inverse)
  - Secondary / Muted Labels: `#94A3B8` (Ink Inverse Muted)
  - Active Accent (Playhead, Selection, Mode Indicator): `#F97316` (Saffron)
- **Contrast Guardrail:** Never render `#2563EB` text, icons, borders, or strokes directly on `#090D16` or `#111726` dark surfaces.
- **Squircle Motif:** Status dots, mode indicators, and active tab markers use `#F97316` in a 1:1 square with `40%` corner radius.
- **Typography:** `Plus Jakarta Sans` (UI labels/headers), `Inter` (body/inspector), `JetBrains Mono` (timecodes, frame counts, coordinates, JSON pointers, `@word:` tokens).
- **Spacing & Radii:** Strict 8px base grid; `8px` radius for buttons/inputs, `10px` for strips, `12px` for panels.

---

## 8. Phased Implementation Roadmap

1. **Phase 1 — `crates/j2v-live-core`:** Build `EngineCoordinator`, Skia worker pool with adaptive scaling & frame LRU, `cpal` 48kHz audio-driven clock, and `InspectBridge`.
2. **Phase 2 — `crates/j2v-preview` + `j2v preview` (Rune Validation Spike):** Build App 1 in `anomalyco/rune` (pinned git rev), wire `j2v preview` launcher in `j2v-cli`, and verify Gates A & B (60fps Skia blit + cross-platform builds).
3. **Phase 3 — `j2v-studio` Mode 1 (Watch Agent):** Add `notify` multi-file watcher, atomic reload + Diagnostics Drawer, granular cache invalidation, waveform + `@word:` timeline, QA overlays, and 1-click Copy-for-Agent.
4. **Phase 4 — `j2v-studio` Mode 2 (Editor):** Add `SourceOrigin` provenance in `j2v-template`, `DocumentStore` with RFC 6902 `json-patch` Undo/Redo, conflict-safe mode switching, Property Inspector, timeline drag-to-trim, and background export controls.
