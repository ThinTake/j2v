# Phase 1: Minimal Preview MVP with Playback Controls

Phase 1 delivers the foundational milestone: a standalone desktop video player and preview application for J2V projects. It establishes the native texture pipeline, playback clock, and interactive viewport.

---

## 1. Objectives & Scope

1. **Load J2V Projects**: Open any valid J2V `.json` file from disk via native OS file dialog or drag-and-drop.
2. **Hardware-Accelerated Frame Preview**: Render project frames directly onto a Flutter `Texture` widget at native display refresh rates (60–120 FPS).
3. **Smooth Scrubbing**: Instant, lag-free scrubbing when dragging the timeline slider (< 8ms latency).
4. **Playback Transport**: Play, pause, loop, step forward/backward by single frames, and jump to scene start/end.
5. **Interactive Viewport**: Centered canvas with zoom controls (Fit, 50%, 100%, 200%, smooth wheel zoom) and pan (Space + drag).
6. **Diagnostics HUD**: Timecode display (`HH:MM:SS:FF`), active scene name, duration, real-time FPS counter, and per-frame render latency.

---

## 2. User Interface Wireframe

```
┌────────────────────────────────────────────────────────────────────────┐
│ [Open Project...]  examples/narrator-demo.json        [Fit ▼] [100%] │
├────────────────────────────────────────────────────────────────────────┤
│                                                                        │
│                                                                        │
│                         ┌───────────────────┐                          │
│                         │                   │                          │
│                         │    J2V Video      │                          │
│                         │     Canvas        │                          │
│                         │   (1920 x 1080)   │                          │
│                         │                   │                          │
│                         └───────────────────┘                          │
│                                                                        │
│                                                                        │
├────────────────────────────────────────────────────────────────────────┤
│ 00:01.45 / 00:08.20 [Scene 1: Intro]                 60 FPS (4.8ms)   │
│ ──[◀◀]──[◀ 1f]──[ ▶ / ⏸ ]──[1f ▶]──[▶▶]──[ 🔁 ]                     │
│ ═══════════════●══════════════════════════════════════════════════════ │
└────────────────────────────────────────────────────────────────────────┘
```

---

## 3. Rust Backend Implementation (`crates/j2v-editor-core`)

### 3.1 Session Initialization
```rust
pub struct Phase1Session {
    pub project_path: PathBuf,
    pub loaded_project: j2v_types::Project,
    pub resolved: j2v_timeline::types::ResolvedProject,
    pub baked_frames: j2v_types::BakedNodeFrames,
    pub font_registry: j2v_render::FontRegistry,
    pub render_resources: j2v_render::RenderResources,
    pub render_context: j2v_render::RenderContext,
    pub current_time: f64,
    pub duration: f64,
    pub is_playing: bool,
}

impl Phase1Session {
    pub fn new(project_path: PathBuf) -> Result<Self, String> {
        let align = j2v_audio::AlignOverrides::from_env();
        let loaded = j2v_cli::project_load::load_resolve_and_bake_with_align(
            &project_path,
            None,
            false,
            &align,
        ).map_err(|e| format!("Failed to load project: {}", e))?;

        let base_dir = project_path.parent().unwrap_or_else(|| Path::new("."));
        let mut font_reg = j2v_render::FontRegistry::new();
        font_reg.load_project_fonts(&loaded.project, base_dir);

        let duration = loaded.resolved.duration;
        let ctx = j2v_render::RenderContext::new(
            loaded.resolved.width as i32,
            loaded.resolved.height as i32,
        )?;

        Ok(Self {
            project_path,
            loaded_project: loaded.project,
            resolved: loaded.resolved,
            baked_frames: loaded.baked_frames,
            font_registry: font_reg,
            render_resources: j2v_render::RenderResources::new(base_dir),
            render_context: ctx,
            current_time: 0.0,
            duration,
            is_playing: false,
        })
    }
}
```

### 3.2 Frame Rendering to Native Texture
```rust
impl Phase1Session {
    /// Renders frame at `time` and blits to target texture buffer.
    pub fn render_frame_to_buffer(&mut self, time: f64, out_buffer: &mut [u8]) -> f64 {
        let start = std::time::Instant::now();
        self.current_time = time.clamp(0.0, self.duration);

        j2v_render::render_project_frame(
            &self.resolved,
            self.current_time,
            &mut self.render_context,
            &self.font_registry,
            &self.render_resources.images,
            &self.render_resources.videos,
            &self.render_resources.lotties,
            &self.render_resources.svgs,
            &self.render_resources.qrs,
            &self.render_resources.audios,
            &self.render_resources.maths,
        );

        let _ = self.render_context.extract_pixels(out_buffer);
        start.elapsed().as_secs_f64() * 1000.0
    }
}
```

---

## 4. Flutter Front-End Implementation (`apps/j2v-studio`)

### 4.1 State Management (Riverpod)
```dart
@riverpod
class PlaybackController extends _$PlaybackController {
  @override
  PlaybackState build() {
    return PlaybackState(
      currentTime: 0.0,
      duration: 0.0,
      isPlaying: false,
      isLooping: true,
      fps: 60.0,
      renderLatencyMs: 0.0,
    );
  }

  void seek(double seconds) { ... }
  void togglePlay() { ... }
  void stepFrame(int deltaFrames) { ... }
}
```

### 4.2 Interactive Viewport (`InteractiveViewer`)
```dart
Widget buildViewport(BuildContext context, int textureId, double width, double height) {
  return InteractiveViewer(
    boundaryMargin: const EdgeInsets.all(200.0),
    minScale: 0.1,
    maxScale: 5.0,
    child: Center(
      child: Container(
        decoration: BoxDecoration(
          boxShadow: [
            BoxShadow(
              color: Colors.black.withOpacity(0.5),
              blurRadius: 20,
              spreadRadius: 5,
            ),
          ],
        ),
        child: AspectRatio(
          aspectRatio: width / height,
          child: Texture(textureId: textureId),
        ),
      ),
    ),
  );
}
```

### 4.3 Keyboard Shortcuts
- `Space`: Toggle Play / Pause
- `Left Arrow` / `J`: Step back 1 frame (or 10 frames with `Shift`)
- `Right Arrow` / `L`: Step forward 1 frame (or 10 frames with `Shift`)
- `Home`: Jump to project start (`0.0s`)
- `End`: Jump to project end
- `Ctrl + O`: Open project file dialog
- `Ctrl + 0`: Reset viewport zoom to "Fit"

---

## 5. Verification & Acceptance Criteria

1. **Test Project Compatibility**:
   - Successfully load and play complex test files:
     - `examples/narrator-demo.json`
     - `examples/text-showcase-test.json`
     - `examples/charts-demo.json`
2. **Performance Benchmarks**:
   - Scrubbing latency measured from mouse position change to texture swap: **< 8ms**.
   - Continuous 60 FPS playback with CPU utilization < 25% on 4-core machine.
3. **Accuracy**:
   - Pixel-identical output compared to `j2v frame -t 1.5s -o frame.png`.
