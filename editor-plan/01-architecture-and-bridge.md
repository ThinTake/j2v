# Technical Architecture & Rust-Flutter Bridge Specification

This document specifies the technical design, IPC communication, hardware texture pipeline, and core backend crate for the **J2V Visual Video Editor**.

---

## 1. System Structure & Repository Layout

The editor lives alongside the J2V engine as a first-class citizen in the monorepo:

```
j2v-rust/
├── crates/
│   ├── j2v-types/          # Existing AST & Validator
│   ├── j2v-timeline/       # Existing DAG Solver & Nom parser
│   ├── j2v-render/         # Existing Skia Render Pipeline
│   ├── j2v-layout/         # Existing Taffy Bridge
│   ├── j2v-audio/          # Existing 48kHz Mix Bus & TTS
│   ├── j2v-template/       # Existing Rhai & Template Expander
│   ├── j2v-encoder/        # Existing FFmpeg Streaming Pipe
│   └── j2v-editor-core/    # [NEW] Interactive Editor Session & Gizmo Engine
├── apps/
│   └── j2v-studio/         # [NEW] Flutter Desktop Application
│       ├── lib/
│       │   ├── src/
│       │   │   ├── bridge/     # Generated flutter_rust_bridge v2 bindings
│       │   │   ├── canvas/     # Interactive Viewport & Gizmo Painter
│       │   │   ├── timeline/   # Multi-Track NLE Timeline
│       │   │   ├── inspector/  # Style & Attribute Property Editors
│       │   │   ├── outliner/   # Layer Tree & Hierarchy
│       │   │   ├── assets/     # Asset Browser & Palette
│       │   │   ├── editor/     # Monaco / JSON Code View
│       │   │   └── state/      # Riverpod / State Notifiers
│       │   └── main.dart
│       ├── pubspec.yaml
│       └── windows/ / macos/ / linux/
```

---

## 2. Core Rust Crate: `j2v-editor-core`

`j2v-editor-core` encapsulates all mutable editor state, ensuring the Flutter frontend is purely a reactive view layer:

```rust
pub struct EditorSession {
    /// Active project source file path.
    pub project_path: PathBuf,
    /// Current raw AST (mutated via RFC 6902 patches).
    pub project: j2v_types::Project,
    /// Resolved DAG timeline with relative timings resolved.
    pub resolved: j2v_timeline::types::ResolvedProject,
    /// Pre-baked dynamic Rhai frames lookup table.
    pub baked_frames: j2v_types::BakedNodeFrames,
    /// Active scene layout cache with computed absolute node bounds.
    pub layout_cache: j2v_render::SceneLayoutCache,
    /// Render caches (fonts, images, videos, svgs, lotties, math).
    pub render_resources: Arc<RenderResources>,
    /// Active playhead position in seconds.
    pub current_time: f64,
    /// Current playback status (Paused, Playing, Scrubbing).
    pub playback_state: PlaybackState,
    /// Selection state (selected scene index, selected node IDs).
    pub selection: SelectionState,
    /// Undo/Redo history stack of atomic RFC 6902 patches.
    pub history: UndoRedoHistory,
    /// Background audio playback stream controller (CPAL).
    pub audio_controller: Option<AudioPlaybackController>,
}
```

### Key API Methods Exposed to Flutter:
```rust
impl EditorSession {
    /// Loads a project, resolves DAG, bakes frames, and initializes caches.
    pub fn open_project(path: &Path) -> Result<Self, EditorError>;

    /// Seeks the playhead to an exact timestamp, returns active frame metadata.
    pub fn seek(&mut self, time: f64) -> FrameStateInfo;

    /// Renders the frame at `current_time` directly to a target texture surface.
    pub fn render_current_frame(&mut self, target: &mut TextureSurfaceTarget) -> RenderTimingStats;

    /// Queries absolute bounding boxes (kurbo::Rect) for all nodes in the active scene.
    pub fn get_active_node_bounds(&self) -> HashMap<String, EditorRect>;

    /// Hit-tests a canvas point (cx, cy) against active node bounding boxes.
    pub fn hit_test(&self, point: (f32, f32)) -> Option<String>;

    /// Applies an RFC 6902 JSON patch, invalidates layout/timeline incrementally,
    /// and pushes the inverse patch onto the undo stack.
    pub fn apply_patch(&mut self, patch: json_patch::Patch, record_undo: bool) -> Result<PatchResult, EditorError>;

    /// Reverts the last patch.
    pub fn undo(&mut self) -> Result<(), EditorError>;

    /// Re-applies the reverted patch.
    pub fn redo(&mut self) -> Result<(), EditorError>;
}
```

---

## 3. High-Performance Hardware Texture Pipeline

To guarantee **< 8ms latency** and 60–120 FPS playback without memory thrashing, uncompressed video frames must **never** be passed across FFI as byte arrays (`Uint8List` in Dart).

```mermaid
sequenceDiagram
    participant Flutter as Flutter UI (Dart)
    participant Bridge as flutter_rust_bridge v2
    participant Core as j2v-editor-core
    participant Skia as Google Skia (Rust)
    participant GPU as Direct3D 11 / Metal GPU Texture

    Flutter->>Bridge: init_texture(width, height)
    Bridge->>GPU: Allocate Shared D3D11 Texture
    GPU-->>Flutter: Register TextureID (e.g. 1024)
    Flutter->>Flutter: Mount <Texture(textureId: 1024)>

    loop Every Frame (Seek / Playback at 60 FPS)
        Flutter->>Bridge: seek(time) / play_tick
        Bridge->>Core: render_frame(time, texture_handle)
        Core->>Skia: Wrap D3D11 Render Target as Skia Surface
        Skia->>GPU: Rasterize Vector & Image nodes GPU-to-GPU
        Core-->>Flutter: notify_frame_ready()
        Flutter->>Flutter: Flutter Compositor blits Texture at VSync (Zero Copy!)
    end
```

### Windows Implementation (Direct3D 11 Texture Sharing):
1. **Texture Allocation**: Flutter Desktop uses the `flutter_texture_registrar` API (via `irondash_texture_provider` or a custom lightweight Windows C++ runner plugin).
2. **Handle Sharing**: A Direct3D 11 2D texture (`DXGI_FORMAT_B8G8R8A8_UNORM`) is created with `D3D11_RESOURCE_MISC_SHARED_NTHANDLE` or `D3D11_RESOURCE_MISC_SHARED`.
3. **Skia GPU Target**:
   - `skia-safe` has the `gl` and `vulkan` features enabled.
   - On Windows, Skia can render directly to the Direct3D 11 texture using an ANGLE EGL surface or Skia Direct3D backend (`skia_safe::gpu::d3d`).
   - *Fallback Fast Path*: If direct GPU surface wrapping is unavailable on certain hardware, Rust renders to a pinned Skia CPU raster buffer and performs an instant Direct3D 11 `UpdateSubresource` memory blit (takes **~1.2ms** for 1080p, well below the 16.6ms budget).

---

## 4. Latency Budget Analysis

```
┌────────────────────────────────────────────────────────────────────────┐
│ Total Frame Budget: 16.6 ms (60 FPS) / 8.33 ms (120 FPS)               │
├───────────────┬──────────────────────────┬───────────────────┬────────┤
│ DAG & Query   │ Taffy Layout (Memoized)  │ Skia Draw Call    │ Blit   │
│  0.05 ms      │        0.10 ms           │     4.50 ms       │ 1.20 ms│
└───────────────┴──────────────────────────┴───────────────────┴────────┘
Total Render & Present Latency: ~5.85 ms (Headroom: > 10 ms!)
```

- **DAG Queries**: `project.get_frame_state(time)` runs in **sub-millisecond time** (binary search over scene bounds, active node filtering).
- **Memoized Layout**: `SceneLayoutCache` stores Taffy computed boxes. For static scenes or simple transforms, layout runs once and is cached.
- **Pre-baked Scripts**: Rhai dynamic expressions (`={{ ... }}`) are pre-baked at project load into `BakedNodeFrames`. The render loop only does an $O(1)$ lookup with zero scripting overhead.

---

## 5. Multi-Threaded Audio Engine & Lip-Sync Clock

Video playback must lock strictly to audio output to prevent audio drift or stutter.

```mermaid
flowchart LR
    A["CPAL Audio Thread (48kHz Mix Bus)"] -->|Audio Clock Output Callback| B["Hardware Sample Counter"]
    B -->|Atomic f64 timestamp| C["EditorSession::master_audio_time"]
    C -->|Flutter Event Stream| D["Flutter UI Playhead Updates (VSync)"]
    D -->|Request Frame at master_audio_time| E["Skia Frame Render"]
```

1. **Master Clock**: When playback starts, the audio mix thread (running via `cpal` and reading from `j2v-audio`'s 48,000 Hz `f32` stereo buffer) becomes the **master clock**.
2. **Audio-Video Synchronization**: The audio thread publishes an atomic timestamp `current_sample / 48000.0`. Flutter's display loop requests the video frame matching this exact timestamp. If the GPU experiences a momentary slowdown, it drops a visual frame rather than drifting out of sync with narration speech.
3. **Audio Scrubbing**: When the user drags the timeline scrub bar, the audio engine emits 50ms micro-bursts of resampled audio at the playhead position, matching standard NLE scrubbing behavior (Premiere / Final Cut).

---

## 6. RFC 6902 Patch Protocol & Undo Stack

Every action in the GUI is converted into an RFC 6902 JSON Patch before mutating the AST:

```json
// Example: User resizes an image box on canvas
[
  { "op": "replace", "path": "/scenes/0/nodes/2/style/width", "value": "450px" },
  { "op": "replace", "path": "/scenes/0/nodes/2/style/height", "value": "300px" }
]
```

### Inverse Patch Calculation for Atomic Undo/Redo:
Before applying the patch, `j2v-editor-core` captures the target's current value and generates an inverse patch:
```json
// Inverse patch (pushed to Undo stack):
[
  { "op": "replace", "path": "/scenes/0/nodes/2/style/width", "value": "380px" },
  { "op": "replace", "path": "/scenes/0/nodes/2/style/height", "value": "240px" }
]
```
This guarantees that **any visual drag, attribute tweak, or timeline trim is 100% reversible with zero data loss**.
