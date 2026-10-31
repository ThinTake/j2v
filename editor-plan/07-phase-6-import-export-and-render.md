# Phase 6: Project Bundling, Live Code Dual-Mode, and Video Rendering Dialog

Phase 6 completes the editor, equipping it with full production-grade export pipelines, project modularization and bundling tools, a live two-way code editor, and an integrated hardware-accelerated video rendering dialog.

---

## 1. Objectives & Scope

1. **Project Import, Export & Packaging**:
   - Save and export clean J2V `project.json` specifications.
   - **Bundle Project (`j2v bundle`)**: Consolidate external `$ref`s, templates, and media assets into a self-contained archive or folder.
   - **Split Project (`j2v split`)**: Modularize large projects into separate scene files with `$ref` references for team collaboration and Git branching.
2. **Live Dual-Mode Code Editor**:
   - Split-screen visual + code workbench.
   - Bidirectional real-time synchronization: visual edits update the JSON; typing in the code editor live-reloads the visual canvas.
   - Real-time RFC 6902 validation diagnostics with error markers at exact line and column numbers.
3. **Hardware-Accelerated Video Render Dialog**:
   - Presets: 1080p, 4K, 9:16 Vertical Reels/Shorts, Transparent WebM (`--alpha`), and Filmstrips (`j2v strip`).
   - Hardware encoder auto-detection: NVENC, Intel QSV, AMD AMF, Apple VideoToolbox, and CPU `libx264`.
   - Real-time render progress bar with FPS counter, ETA, and live thumbnail preview.

---

## 2. User Interface Wireframe

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│ EXPORT VIDEO — "launch-promo.mp4"                                                │
├──────────────────────────────────────────────────────────────────────────────────┤
│ PRESET: [ YouTube 1080p (1920×1080 @ 60 FPS)                              ▼ ]   │
│                                                                                  │
│ Format:     (●) MP4 (H.264)     (○) Transparent WebM (VP9)     (○) ProRes 422    │
│ Resolution: [ 1920 ] × [ 1080 ] [16:9 Landscape ▼]                               │
│ Frame Rate: [ 60 FPS ▼ ]        Quality: [ High (CRF 18) ▼ ]                     │
│ Audio:      [ 48,000 Hz, 320 kbps AAC Stereo ]                                  │
│ Encoder:    [ Hardware NVENC (NVIDIA GeForce RTX 4080)                    ▼ ]   │
│                                                                                  │
│ OUTPUT DESTINATION:                                                              │
│ C:\Users\hardik\Videos\launch-promo.mp4                            [ Browse... ] │
├──────────────────────────────────────────────────────────────────────────────────┤
│ RENDERING PROGRESS: Frame 420 / 720 (58.3%)                                      │
│ [████████████████████████████████░░░░░░░░░░░░░░░░░░░░] ETA: 00:03 (112 FPS)     │
│ ┌──────────────────────┐                                                         │
│ │ [Live Frame Preview] │ Active Scene: Scene 2 ("Features")                      │
│ └──────────────────────┘                                                         │
├──────────────────────────────────────────────────────────────────────────────────┤
│ [ Cancel ]                                                  [ Start Render ▶ ]   │
└──────────────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Project Packaging: Bundle & Split Integration

### 3.1 One-Click Project Bundling (`j2v bundle`)
- Resolves all `$ref` pointers (external scenes, components, and templates).
- Expands reusable templates into primitive AST nodes.
- Bundles all referenced media assets (`assets/images`, `assets/audio`, `assets/fonts`) into a standalone distribution directory or zip archive.
- Generates a fully self-contained `project.json` that renders identically on any machine without external dependencies.

### 3.2 Modular Scene Splitting (`j2v split`)
- For long-form video production, the editor can split scenes into separate files:
  ```
  my-video/
  ├── project.json            # Root configuration and $ref list
  ├── scenes/
  │   ├── 01-intro.json
  │   ├── 02-features.json
  │   └── 03-conclusion.json
  └── assets/
  ```
- Teams can edit individual scene files in parallel Git branches without merge conflicts.

---

## 4. Live Dual-Mode Code Editor

A dedicated tab or split view provides direct JSON code editing alongside the visual canvas:

```mermaid
flowchart LR
    subgraph Visual["Visual Canvas"]
        Gizmo["User drags Gizmo handle"]
    end

    subgraph State["EditorSession (Rust)"]
        Patch["RFC 6902 Patch Engine"]
    end

    subgraph Code["Code Editor (Dart)"]
        Monaco["Syntax-Highlighted JSON View"]
    end

    Gizmo -->|Commit Patch| Patch
    Patch -->|Emit Updated JSON Segment| Monaco
    Monaco -->|User types JSON change (Debounce 300ms)| Patch
    Patch -->|Validate & Re-resolve DAG| Visual
```

### Real-Time Validation Diagnostics:
- `j2v-types::validator` runs continuously on the code buffer.
- Errors are mapped to exact line numbers using RFC 6902 JSON Pointer paths:
  - Example: Error at `/scenes/0/nodes/2/attrs/src` -> highlights line 42 with tooltip `"File not found: assets/missing.png"`.

---

## 5. Video Rendering Pipeline (`j2v-encoder`)

The render dialog connects directly to J2V's high-throughput multi-threaded rendering pipe:

```rust
pub struct RenderJobConfig {
    pub project_path: PathBuf,
    pub output_path: PathBuf,
    pub fps: Option<u32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub format: ExportFormat, // Mp4, WebmAlpha, Gif
    pub encoder: EncoderChoice, // Auto, Nvenc, Qsv, Amf, Cpu
    pub crf: u8,
}

impl EditorSession {
    /// Launches rendering job on background thread pool and streams progress events.
    pub fn start_render_job(
        &self,
        config: RenderJobConfig,
        progress_sink: flutter_rust_bridge::StreamSink<RenderProgressEvent>,
    ) -> Result<(), RenderError>;
}
```

### Real-Time Progress Stream:
- Worker threads encode frames in parallel and stream progress via `StreamSink`:
  ```dart
  class RenderProgressEvent {
    final int currentFrame;
    final int totalFrames;
    final double percent;
    final double fps;
    final double etaSeconds;
    final Uint8List? thumbnailJpeg;
  }
  ```
- The Flutter dialog displays the progress bar, live thumbnail preview, and completion alerts.

---

## 6. Verification & Acceptance Criteria

1. **Bundle Round-Trip**:
   - Bundling a multi-file project and rendering the bundled output yields identical video frames.
2. **Code/Visual Parity**:
   - Changing a color in the JSON code editor immediately updates the visual canvas, and vice versa.
3. **Hardware Encode Verification**:
   - Successfully renders full 1080p 60 FPS video using GPU hardware acceleration (NVENC / QSV / AMF) with zero dropped frames.
