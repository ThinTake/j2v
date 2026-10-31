# Phase 4: Full Multi-Track NLE Timeline, Dynamic DAG Dependencies, and Audio Engine

Phase 4 delivers the core of what makes J2V uniquely powerful: an interactive Non-Linear Editing (NLE) timeline that natively understands and visually manipulates **topological DAG narration dependencies** alongside real-time 48kHz audio.

---

## 1. Objectives & Scope

1. **Multi-Track NLE Timeline**: Dragging, trimming, splitting, duplicating, and snapping visual clips and audio tracks.
2. **Visual DAG Dependency Graph**:
   - Visualizing elastic connections between clips (`triggerBy: "voice@50%"`, `triggerBy: "title@end + 0.2s"`).
   - Dynamic duration visualization (`until: "next@start|1.5s"`).
   - Visual drag-to-bind gesture: Drag an anchor line from one clip to another to create relative timeline bindings.
3. **Real-Time 48kHz Audio Engine**:
   - Background audio thread using `cpal` streaming mixed 48,000 Hz audio resampled via Rubato.
   - Master hardware audio clock driving the video playhead with sample-accurate lip-sync.
4. **Interactive Audio Scrubbing & Cue Snapping**:
   - Responsive micro-burst audio scrubbing during playhead drag.
   - Magnetic snapping to word boundaries and speech cues.

---

## 2. Dynamic DAG Timeline Visualization

Standard NLEs only display fixed-length rectangles. In J2V, clips have **declarative topological relationships**:

```
Track 1 (Narration):
░░░░░░░░░░░░░░ [ "Welcome" "to" "our" "launch" ] ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░
                        │
                        ╰───▶ [ 50% Word Anchor ]
                                    │
Track 2 (Title):                    ▼ (triggerBy: voice@50%)
                 [===== "Welcome Title" (1.8s) =====]
                                    │
Track 3 (Card):                     ╰──────────▶ (triggerBy: title@end + 0.3s)
                                                 [===== Card (until: next@start) =====] ──▶
```

### Visual Representation of DAG Constructs:
- **Relative Start (`triggerBy`)**: Drawn as a smooth cubic-bezier curve from the anchor point (e.g. word boundary or clip end) to the dependent clip's leading edge.
- **Dynamic Stretch (`until:`)**: The trailing edge of the clip features a patterned "elastic spring" chevron, indicating its duration dynamically stretches until the downstream anchor fires.
- **Minimum Clamp Bar**: A subtle bracket underneath showing the minimum duration fallback (e.g. `| 1.5s`).

---

## 3. Interactive Timeline Gestures

```mermaid
flowchart TD
    A["User drags clip body"] --> B["Shift start time or relative offset (+0.3s)"]
    C["User drags right edge handle"] --> D["Trim clip duration (adjusts duration or until constraint)"]
    E["User drags left edge handle"] --> F["Trim in-point (adjusts start_time and duration)"]
    G["User presses Ctrl+K at Playhead"] --> H["Razor Tool: Split node into two sequenced nodes"]
    I["User drags anchor node pin"] --> J["Connect to another clip: sets triggerBy"]
```

### 1. Razor Tool / Split at Playhead (`Ctrl+K` or `S`):
- Splitting a clip divides its interval into two sibling nodes:
  - Clip A: retains entrance preset, sets duration to split point.
  - Clip B: starts at split point, retains original exit preset.

### 2. Drag-to-Bind Relative Dependencies:
- Hovering a clip reveals an **Anchor Pin (●)** on its start, midpoint, and end.
- Dragging a line from Clip B's start pin to Clip A's end pin creates a relative trigger:
  ```json
  { "triggerBy": "clip_a@end + 0.0s" }
  ```
- Downstream nodes in the DAG shift automatically across the timeline.

---

## 4. Multi-Threaded Audio Engine (`cpal` + `j2v-audio`)

To guarantee broadcast-grade playback without drift or stutter, audio is handled via a dedicated high-priority OS audio thread:

```rust
pub struct AudioPlaybackController {
    audio_stream: cpal::Stream,
    master_clock: Arc<AtomicU64>, // Current played sample index
    playback_state: Arc<AtomicBool>,
}

impl AudioPlaybackController {
    pub fn new(audio_cache: &j2v_audio::AudioCache, project: &ResolvedProject) -> Result<Self, String> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("No audio output device")?;
        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: cpal::SampleRate(48000),
            buffer_size: cpal::BufferSize::Default,
        };

        // Render master project audio mix bus into memory buffer
        let master_audio_buffer: Arc<Vec<f32>> = Arc::new(render_project_master_mix(project, audio_cache));
        let clock = Arc::new(AtomicU64::new(0));

        let stream = device.build_output_stream(
            &config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                // Fill output buffer from master_audio_buffer at clock position
                // Advance clock atomically
            },
            |err| eprintln!("Audio stream error: {}", err),
            None,
        ).map_err(|e| e.to_string())?;

        Ok(Self {
            audio_stream: stream,
            master_clock: clock,
            playback_state: Arc::new(AtomicBool::new(false)),
        })
    }
}
```

---

## 5. Timeline Snapping Engine

When moving clips or scrubbing the playhead, the timeline snaps with magnetic attraction within a **6-pixel threshold**:

1. **Playhead Line**: Snapping clips to current playhead.
2. **Speech Cues**: Snapping clip in/out points to spoken word start and end timestamps.
3. **Scene Transitions**: Snapping to scene boundaries and overlap regions.
4. **Sibling Boundaries**: Snapping adjacent clips end-to-end to avoid unintended black frames.

---

## 6. Verification & Acceptance Criteria

1. **DAG Topological Shift**:
   - Altering the pace or text of speech narration dynamically shifts all dependent clips on the timeline in real time.
2. **Audio Lip-Sync**:
   - Spoken words revealed in `<speech>` or `<captions>` nodes match audio syllables within $\pm 10\text{ms}$.
3. **Split Tool Correctness**:
   - Splitting a 3-second animated text node at $1.5\text{s}$ produces two seamless nodes with identical cumulative duration and visual appearance.
