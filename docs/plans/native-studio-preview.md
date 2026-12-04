# J2V Native Studio Preview (`j2v-studio` / `j2v dev`): Feature & Architecture Specification

This document specifies the features and internal behavior for a standalone, native Rust live scrubber and hot-reload preview application built directly on top of the `j2v-*` workspace crates. It is intentionally **GUI-framework agnostic** (compatible with `egui`, `iced`, `gpui`, `slint`, etc.).

---

## 1. Core Design Philosophy

- **In-Process Native Engine**: Link directly against `j2v-types`, `j2v-timeline`, `j2v-template`, `j2v-audio`, and `j2v-render` in-process. Never spawn CLI subprocesses or encode intermediate PNGs for preview frames.
- **Agent-First Human-in-the-Loop Workflow**: Designed for watching an AI agent edit `project.json` and `scenes/*.json` in real time, scrubbing instantly to verify visuals, and copying exact `#id` / `@word:` references back to the agent with one click.
- **Resilient to Half-Written Edits**: Agents frequently write files in chunks or introduce temporary syntax errors. The preview must **never crash or blank the canvas** on invalid JSON.

---

## 2. Live Viewport & Direct Skia Frame Blitting

### How It Works
- Render the active timestamp `t` into a dedicated `skia_safe::surfaces::raster_n32_premul` buffer on a background render worker thread.
- Upload the raw RGBA8 pixel slice directly into a GPU texture managed by the GUI framework.
- **Adaptive Preview Resolution**:
  - While actively dragging the scrubber: render at **50%–75% viewport scale** (e.g., 960×540) for ~4–10ms frame latency.
  - On mouse release / pause: automatically refine to **100% native scale** (1920×1080) in the background and swap the texture once ready.
- **Viewport Controls**: Fit-to-window, 50% / 100% / 200% zoom, pan, checkerboard toggle for transparent `--alpha` projects, and aspect-ratio safe framing.

---

## 3. Smart Hot Reloading & Granular Cache Invalidation

### What Is Watched
Use a native filesystem watcher (`notify`) with a **100ms–150ms debounce** window tracking:
- Root `project.json`
- All `$ref` scene files (`scenes/*.json`)
- External theme/brand files (`brand.json`)
- Referenced templates (`templates/*.json`) and companion Rhai scripts (`*.rhai`)
- Referenced media/vector assets (`assets/*`)

### Reload Pipeline Behavior
1. **Atomic Reload & Last-Known-Good Fallback**:
   - Parse, expand templates, resolve timeline, and run `j2v-types` validation on a background thread.
   - If parsing or validation fails (e.g., syntax error mid-edit):
     - Keep displaying the **last valid `ResolvedProject`** on the canvas.
     - Surface the exact RFC 6902 validation errors and line numbers in a non-blocking **Diagnostics Drawer** with a red status badge.
   - When the project becomes valid again, swap the `Arc<ResolvedProject>` atomically and clear the diagnostics banner.
2. **Granular Cache Invalidation**:
   - **Single scene file modified** (`scenes/02-problem.json`): re-resolve that scene, evict only that scene's entry in `SceneLayoutCache` and the frame ring-buffer cache, and keep TTS disk caches + other scenes warm.
   - **Single asset modified** (`assets/diagram.svg` or `photo.png`): evict only that asset path from `SvgCache` / image cache and re-render the active frame.
   - **Narrator text unchanged**: never re-run TTS or forced alignment; reuse cached WAV + `WordTiming` tables.
3. **Playhead Modes**:
   - **Preserve Playhead (Default)**: Keep the scrubber at the exact timestamp `t` (clamped to `[0, new_duration]`).
   - **Follow Agent Edits (Toggle)**: Automatically jump the playhead to `@75%` of whichever `scenes/*.json` file was just saved, so the user immediately sees the settled frame of what the agent just edited.

---

## 4. Timeline Scrubber, Waveform & Audio-Synced Playback

### Visual Timeline Tracks
- **Scene Rail**: Color-coded scene blocks with names, durations, and shaded transition overlap zones.
- **Narration & Word Track**:
  - Waveform peak envelope computed once on reload from `j2v-audio`'s 48 kHz stereo mix buffer.
  - Clickable **`@word:` token ticks** from `WordTiming` (hovering shows `"latency" @ 4.12s`, clicking jumps directly to that word).
- **Node & Beat Tracks**:
  - Collapsible per-scene node bars (`resolved_start..resolved_end`).
  - Diamond markers for `<presenter>` actions (`point`, `circle`, `trace`) and `beats` transitions.

### Playback Engine & Audio Sync
- **Audio-Driven Clock**:
  - Pre-mix the project audio bus once on reload into a shared `Arc<Vec<f32>>` (48 kHz stereo) and stream via `cpal` / `rodio`.
  - During playback, derive the video frame timestamp directly from the **audio output sample counter** rather than wall-clock `Instant::now()` so speech, karaoke captions, and `<presenter>` strokes never drift.
- **Background Frame Ring-Buffer (LRU)**:
  - Maintain a 60–120 frame LRU cache of rendered RGBA frames around the playhead.
  - A background worker pool (`rayon` / dedicated threads) pre-renders upcoming frames ahead of the playhead for locked 30/60fps playback.
- **Transport Shortcuts**:
  - `Space`: Play / Pause
  - `←` / `→`: Step ±1 frame (`Shift` = ±10 frames)
  - `[` / `]`: Jump to previous / next scene
  - `I` / `O`: Set In / Out loop markers for tight iteration on a single beat

---

## 5. Interactive Canvas Inspector & "Copy for Agent" Bridge

Designed specifically to close the feedback loop between a human reviewer and an AI coding agent:

- **Hover & Click Element Picking**:
  - Transform mouse viewport coordinates into scene canvas coordinates and hit-test against `ComputedSceneLayout::abs_node_bounds` (preferring deepest child / smallest area).
  - Highlight the hovered node's bounding box, padding box, `#id`, tag, and computed `(x, y, w, h)`.
- **One-Click Copy Snippets for Agent Prompts**:
  - Clicking an element offers quick copy buttons:
    - **Target ID**: `#kpi-latency` (or `#api-code:line(4)` when clicking a specific line inside `<rich-code>`)
    - **Word-Synced Timestamp**: `vo@word:latency + 0.15s` (computed automatically from the nearest `WordTiming` at the current playhead)
    - **Full Feedback Snippet**: e.g. `Scene "02-metrics" @ vo@word:latency (4.25s) — target #kpi-latency [x: 112, y: 340, w: 480, h: 220]`
- **Live QA Overlays (Toggleable)**:
  - **Safe Zones & Grid**: Title-safe margins (`72px 112px` for 16:9, platform cage for 9:16).
  - **Presenter Trajectories**: Dashed paths and numbered action badges from `inspect.rs`.
  - **Layout Audit Overlay**: Real-time red boxes for sibling overlaps, amber outlines for wrapped pills, and contrast-ratio badges powered directly by `layout_audit.rs`.

---

## 6. Background Export & Draft Controls

- **One-Click `--draft` Preview Export**: Triggers a fast 720p 15fps draft render in a background thread with a live progress bar and "Open Output" button, without blocking UI scrubbing.
- **Full Render Export**: Triggers final 1080p/4K MP4 or transparent WebM (`--alpha`) export using `j2v-encoder`, displaying current frame rate, ETA, and hardware encoder status (`nvenc`/`videotoolbox`/`libx264`).
- **Frame Snapshot**: Instant "Save Current Frame PNG" (`Ctrl+S` / `Cmd+S`) to `.j2v/snapshot-<time>.png`.

---

## 7. High-Level Internal Threading Model

```
┌───────────────────────────┐
│   Native GUI Main Thread  │  Input, timeline UI, texture blit, overlay draw
└──────▲─────────────┬──────┘
       │ Texture /   │ Playhead t,
       │ Audit /     │ Reload events,
       │ Diagnostics │ Export commands
┌──────┴─────────────▼──────┐
│   Engine Coordinator      │  Owns Arc<ResolvedProject>, SceneLayoutCache,
│   (Async / Worker Actor)  │  Asset caches, Frame LRU ring-buffer
└──────▲──────▲──────▲──────┘
       │      │      │
  ┌────┘      │      └────┐
  ▼           ▼           ▼
FileWatcher  RenderPool  AudioPlayer
(`notify`)  (Skia CPU)  (`cpal`/48kHz)
```

Keep all Skia rendering, file I/O, template expansion, and audio mixing strictly off the GUI main thread so the scrubber stays at a locked 60+ fps UI refresh rate even on complex scenes.
