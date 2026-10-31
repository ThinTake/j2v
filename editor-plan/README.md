# J2V Visual Video Editor — Master Architecture & Multi-Phase Roadmap

Welcome to the comprehensive multi-phase plan for building the **J2V Visual/GUI Video Editor** using **Flutter Desktop** and the native **J2V Rust Engine**.

---

## 1. System Vision

**J2V** is an ultra-high-performance native JSON-to-Video rendering engine. While traditional video editors operate on rigid, absolute timestamped timelines, J2V treats speech and narration as dynamic topological anchors, resolving animation lifecycles and layout through a declarative Directed Acyclic Graph (DAG) and Taffy CSS Flexbox/Grid engine.

The **J2V Visual Editor** brings this declarative engine to life in an interactive, commercial-grade desktop environment (reminiscent of Figma meets CapCut and Premiere Pro):
- **Sub-8ms Near-Real-Time Preview**: Powered by hardware-accelerated Direct3D 11 / Metal native textures shared directly with Skia in Rust.
- **Dynamic DAG Timeline**: Visualizing and editing elastic relationships (`triggerBy: "voice@50%"`, `until: "next@start"`), audio waveforms, and speech cues.
- **Direct Canvas Manipulation**: Interactive bounding boxes, transform gizmos (resize, move, rotate), and smart alignment snapping that map directly to CSS rules.
- **Two-Way Synchronization**: Every visual edit produces an atomic **RFC 6902 JSON Patch** with an instant undo/redo stack; direct JSON edits live-reload the canvas.
- **Asset & Template Workflows**: Visual asset manager, template palettes, project bundling (`j2v bundle`), and integrated video export.

---

## 2. Technology Stack & Architectural Division

```mermaid
flowchart TB
    subgraph Frontend["Front-End: Flutter Desktop (Dart)"]
        UI_Shell["Desktop Shell (Windowing, Docking, Menus, Shortcuts)"]
        Viewport["Viewport Canvas (Flutter Texture Widget + Overlay Gizmos)"]
        Timeline["Multi-Track Timeline (CustomPainter + Gesture Recognizers)"]
        Inspector["Properties & CSS Inspector (Forms, Pickers, Curves)"]
        Outliner["Scene & Layer Outliner (Tree View)"]
        AssetMgr["Asset Manager & Template Palette"]
        CodeEditor["Live Dual-Mode JSON Code Editor"]
    end

    subgraph FFI["Bridge Layer: flutter_rust_bridge v2"]
        FRB_RPC["Typed Async RPCs (load, patch, inspect, undo, redo)"]
        FRB_Stream["Playback Event Stream (audio clock, timecode, stats)"]
        FRB_Tex["External Texture Registrar (D3D11 / Shared Memory)"]
    end

    subgraph Backend["Engine Core: j2v-editor-core (Rust)"]
        Session["EditorSession (Loaded Project, Playhead, Selection, Undo Stack)"]
        TimelineDAG["j2v-timeline (DAG Solver, Elastic Bounds, Relative Sync)"]
        LayoutCache["j2v-layout (Taffy Tree, Absolute Node Bounds)"]
        SkiaRender["j2v-render (Skia Surfaces, Shaders, SVG, Code, Charts)"]
        AudioMix["j2v-audio (48kHz Master Clock & Live Playback via CPAL)"]
        Patcher["RFC 6902 Patch Engine & AST Serializer"]
        Encoder["j2v-encoder (FFmpeg Pipe & Progress Reporter)"]
    end

    Frontend <--> FFI
    FFI <--> Backend
```

### Why This Stack Wins:
1. **Zero-Copy Native Texture**: Rust draws via Google Skia directly onto a shared Direct3D 11 texture (Windows) or Metal texture (macOS). Flutter displays this via `<Texture(textureId: id)>`. **No uncompressed pixel data enters the Dart heap.**
2. **UI Velocity & Polish**: Flutter provides an unrivaled desktop widget ecosystem for multi-split docking, gesture-driven timelines, color pickers, and smooth animations.
3. **Decoupled Architecture**: All video logic, DAG solving, layout math, and patch applications remain in Rust (`crates/j2v-editor-core`). The Flutter UI acts as a thin, reactive presentation layer.

---

## 3. Multi-Phase Roadmap Overview

The plan is structured into **6 progressive phases**, ensuring each phase produces a fully functional, testable milestone:

| Phase | Milestone Name | Key Capabilities | User Experience |
| :---: | :--- | :--- | :--- |
| **Phase 1** | **Minimal Preview MVP** | • Project loading (`.json`)<br/>• Hardware Native Texture streaming<br/>• Play/Pause/Scrub transport<br/>• Timecode & FPS counter<br/>• Viewport Zoom & Pan | A blazing-fast, 60 FPS J2V video player and preview tool. |
| **Phase 2** | **Inspector & Outliner** | • Scene & Layer tree hierarchy<br/>• Read-only timeline with audio waveforms<br/>• Computed style & CSS box model inspector<br/>• Canvas hover & selection outline | Inspect any node's properties, bounds, and timing across scenes. |
| **Phase 3** | **Canvas Gizmos & Patching** | • Interactive canvas hit-testing<br/>• 8-handle resize, move, & rotate gizmos<br/>• Smart magnetic alignment snapping<br/>• RFC 6902 Patch generation<br/>• Full Undo / Redo (`Ctrl+Z` / `Ctrl+Y`) | Click, drag, and resize visual elements directly on screen. |
| **Phase 4** | **Full Multi-Track Timeline** | • Clip trimming, moving, & splitting<br/>• **Elastic DAG dependency visualizer & editor**<br/>• Real-time 48kHz audio playback (CPAL)<br/>• Audio scrub bursts & cue snapping | A true NLE timeline with J2V's unique dynamic narration anchors. |
| **Phase 5** | **Asset & Template Library** | • Media browser (images, video, audio, fonts)<br/>• Drag-and-drop to canvas/timeline<br/>• Template component palette (`<ui-card>`, etc.)<br/>• Custom font loader | Create rich videos by dragging media and templates into scenes. |
| **Phase 6** | **Import/Export & Production** | • Project packaging & bundling (`j2v bundle`)<br/>• Split project modularization (`j2v split`)<br/>• Live dual-mode JSON code editor<br/>• In-app video render dialog (FFmpeg progress) | Complete standalone desktop video production studio. |

---

## 4. Directory & Document Index

The detailed plans for each component and phase are organized in this `editor-plan/` directory:

- [`01-architecture-and-bridge.md`](./01-architecture-and-bridge.md) — Technical architecture, `j2v-editor-core` Rust crate, `flutter_rust_bridge` v2, Native Direct3D 11 texture sharing, and latency budget.
- [`02-phase-1-preview-mvp.md`](./02-phase-1-preview-mvp.md) — Phase 1: Minimal preview-only app with playback transport, timecode, and viewport zoom/pan.
- [`03-phase-2-inspector-and-outliner.md`](./03-phase-2-inspector-and-outliner.md) — Phase 2: Scene/layer outliner, read-only timeline tracks, audio waveforms, and computed style inspector.
- [`04-phase-3-canvas-gizmos-and-patching.md`](./04-phase-3-canvas-gizmos-and-patching.md) — Phase 3: Interactive canvas manipulation, hit-testing, selection gizmos, alignment guides, and RFC 6902 patch undo/redo.
- [`05-phase-4-interactive-timeline.md`](./05-phase-4-interactive-timeline.md) — Phase 4: Multi-track NLE timeline, clip editing, elastic DAG dependency arrows (`triggerBy`/`until:`), and 48kHz CPAL audio engine.
- [`06-phase-5-assets-and-templates.md`](./06-phase-5-assets-and-templates.md) — Phase 5: Media asset manager, drag-and-drop asset ingestion, template component palette, and project fonts.
- [`07-phase-6-import-export-and-render.md`](./07-phase-6-import-export-and-render.md) — Phase 6: Project bundling/unbundling, live dual-mode JSON code editor, and hardware-accelerated video rendering dialog.
