# Media Nodes Reference

This reference covers the visual, auditory, and speech generation nodes in J2V: `video`, `img`, `audio`, `waveform`, `captions`, and `narrator`.

---

## 1. Architecture Overview

Media handling in J2V operates across two high-throughput subsystems:

1. **Visual Media (`video`, `img`)**: Decoded on-demand into Google Skia bitmap or vector surfaces. Frames are scaled and clipped using Skia's Lanczos3 and bilinear filtering, respecting CSS `objectFit` and `objectPosition` rules.
2. **Audio Mixing (`audio`, `video` embedded tracks, `narrator`)**: Decoded via Symphonia and Rubato into a unified, sample-accurate **48,000 Hz `f32` stereo** audio bus before being encoded into AAC (for MP4) or Opus (for WebM).
3. **Reactive Visuals (`waveform`, `captions`)**: Sample PCM envelopes or subtitle timestamps on the node's local clock to render audio-reactive spectrums or word-highlighted subtitle pills.

---

## 2. `video` Node

Renders video footage frame-by-frame with timeline synchronization, playback speed scaling, trimming, looping, and automatic hardware decoding.

When a `video` node contains an embedded audio track, the engine automatically extracts, decodes, resamples, and mixes the audio into the master render bus with sample accuracy, matching the video's `speed`, `trimStart`, and `loop` settings without requiring a separate `audio` node.

### A. Minimal Example

```json
{
  "tag": "video",
  "id": "hero_timelapse",
  "start": "0s",
  "duration": "10s",
  "attrs": {
    "src": "assets/timelapse.mp4",
    "speed": 1.5,
    "trimStart": "2.0s",
    "loop": true
  },
  "style": {
    "width": "100%",
    "height": "100%",
    "objectFit": "cover"
  }
}
```

### B. Attribute Reference

All attributes are placed inside `attrs`:

| Attribute | Type | Default | Allowed Values | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` | `string` | *(required)* | Path or URL | Relative file path, absolute path, or HTTP/HTTPS URL (`.mp4`, `.mov`, `.webm`, `.mkv`). Can also be passed via node `content`. |
| `speed` | `number` | `1.0` | `0.1` – `10.0` | Video playback speed multiplier (`2.0` = double speed, `0.5` = slow motion). |
| `playbackRate` | `number` | `1.0` | `0.1` – `10.0` | Resampling playback rate alias for audio and video synchronization. |
| `trimStart` | `string` \| `number` | `"0s"` | Time value | Initial skip offset into the source video file (e.g. `"3.5s"`, `"90f"`, or `3.5`). |
| `offset` | `string` \| `number` | `"0s"` | Time value | Alias for `trimStart`. |
| `loop` | `boolean` | `false` | `true`, `false` | When `true`, loops the video continuously across the node's timeline lifespan. |
| `muted` | `boolean` | `false` | `true`, `false` | When `true`, suppresses embedded audio playback without removing visual rendering. |
| `playing` | `boolean` | `true` | `true`, `false` | When `false`, contributes silence and freezes the video frame. |
| `volume` | `number` | `1.0` | `0.0` – `1.0` | Linear gain multiplier for the embedded audio track. |
| `pan` | `number` | `0.0` | `-1.0` – `1.0` | Equal-power stereo panning for the embedded audio track. |

### C. Style Properties

| Style Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `objectFit` | `string` | `"cover"` | How the video frames scale within the layout box: `"contain"`, `"cover"`, `"fill"`, `"none"`. |
| `objectPosition` | `string` | `"center"` | Alignment of the frame within the box: `"center"`, `"top left"`, `"50% 25%"`. |
| `borderRadius` | `string` \| `number` | `0` | Corner rounding radius with anti-aliased clipping. |
| `opacity` | `number` | `1.0` | Node transparency from `0.0` to `1.0`. |
| `boxShadow` | `string` | `null` | Drop shadow rendered around the video frame. |

### D. Hardware Decode Acceleration

FFmpeg hardware decode acceleration can be enabled globally via the CLI or environment variables:

```bash
# Auto-detect available GPU hardware decoder
j2v render project.json -o out.mp4 --hwaccel auto

# Windows Direct3D 11 Video Acceleration
j2v render project.json -o out.mp4 --hwaccel d3d11va

# Linux VAAPI
j2v render project.json -o out.mp4 --hwaccel vaapi

# Apple VideoToolbox (macOS)
j2v render project.json -o out.mp4 --hwaccel videotoolbox

# NVIDIA CUDA / NVDEC
j2v render project.json -o out.mp4 --hwaccel cuda
```

> [!NOTE]
> When hardware decoding is enabled, the engine automatically normalizes NV12/P010 surfaces to planar `yuv420p` before RGB conversion, ensuring bit-for-bit color parity with CPU software decoding. If hardware initialization fails, the engine falls back to CPU decoding without interrupting the render.

---

## 3. `img` Node

Renders static and vector images with Skia scaling, rounded corners, drop shadows, and opacity. The tag name `image` is a supported alias.

### A. Minimal Example

```json
{
  "tag": "img",
  "attrs": {
    "src": "assets/logo.png"
  },
  "style": {
    "width": "480px",
    "height": "320px",
    "objectFit": "contain",
    "borderRadius": "16px",
    "boxShadow": "0 10px 25px rgba(0,0,0,0.4)"
  }
}
```

### B. Supported Formats & Data URIs

The `src` attribute accepts:
1. **Raster Assets**: PNG, JPEG, WebP, GIF.
2. **Vector SVG Files**: `.svg` files are parsed via `usvg` and rendered as resolution-independent vector graphics. Declarative SVG SMIL animations (`<animate>`, `<set>`, `<animateColor>`, `<animateTransform>`, `<animateMotion>`) play automatically from `local_time` and honor the same playback `attrs` as `<svg>` (`smil`, `speed`, `timeOffset`, `time`/`seek`).
3. **Data URIs (RFC 2397)**:
   - Base64: `data:image/png;base64,iVBORw0KGgoAAAANSUhEUg...`
   - Percent-encoded SVG: `data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg'...%3E%3C/svg%3E`
   - Raw SVG payloads starting with `<svg` are automatically detected.

### C. Attribute & Style Reference

| Property | Placement | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` | `attrs` / `content` | `string` | *(required)* | File path, remote HTTP/HTTPS URL, or `data:` URI. |
| `objectFit` | `style` | `string` | `"contain"` | Scaling mode: `"contain"`, `"cover"`, `"fill"`, `"none"`. |
| `objectPosition` | `style` | `string` | `"center"` | CSS alignment keywords (`"center"`, `"left top"`, `"right bottom"`) or percentages (`"25% 75%"`). |
| `borderRadius` | `style` | `length` | `0` | Corner radius in pixels or percentage. |
| `opacity` | `style` | `number` | `1.0` | Node opacity from `0.0` (invisible) to `1.0` (opaque). |
| `boxShadow` | `style` | `string` | `null` | Drop shadow specification (e.g. `"0 20px 40px rgba(0,0,0,0.5)"`). |

---

## 4. `audio` Node

Controls background music, voiceovers, and sound effects. `audio` nodes do not render visual pixels; they feed the Symphonia/Rubato offline 48 kHz mixing engine.

### A. Minimal Example

```json
{
  "tag": "audio",
  "id": "background_music",
  "start": "0s",
  "duration": "30s",
  "attrs": {
    "src": "audio/soundtrack.mp3",
    "volume": 0.75,
    "loop": true,
    "offset": "5s"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Range | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` | `string` | *(required unless `sfx`)* | Path, URL, Data URI | Path to audio file (`.mp3`, `.wav`, `.aac`, `.flac`, `.ogg`, `.m4a`), remote URL, or `data:` URI. `src` wins if both `src` and `sfx` are set (warning). |
| `sfx` | `string` | *(required unless `src`)* | `click`, `pop`, `tick`, `typing`, `whoosh`, `chime`, `success`, `error`, `thud`, `shutter`, `swoosh`, `ding`, `riser`, `notification`, `keypress` (+ aliases) | Procedural effect, synthesized offline at 48 kHz. No node `duration` = clip's own length; with `duration` the clip plays into that window. See `audio-and-tts.md` §3b. |
| `volume` | `number` | `1.0` | `0.0` – `1.0` | Linear volume gain multiplier (`0.0` = silence, `1.0` = 100%). |
| `pan` | `number` | `0.0` | `-1.0` – `1.0` | Stereo panning position (`-1.0` = full left, `0.0` = center, `1.0` = full right) using equal-power law. |
| `offset` | `string` \| `number` | `"0s"` | Time value | Initial skip offset into the source audio file (e.g. `"1.5s"`, `"45f"`, `2.0`). |
| `playbackRate` | `number` | `1.0` | `0.1` – `10.0` | Resampling playback speed multiplier. |
| `loop` | `boolean` | `false` | `true`, `false` | Loops audio continuously over the node's duration. |
| `muted` | `boolean` | `false` | `true`, `false` | Mutes audio output without altering DAG timeline intervals. |
| `playing` | `boolean` | `true` | `true`, `false` | When `false`, contributes complete silence. |

---

## 5. `waveform` Node

Renders audio-reactive visualizations: spectrum bars, smooth wave curves, radial voice rings, and Siri-style glowing ribbons. Waveforms can be driven by a real decoded audio track or by a deterministic synthetic signal.

### A. Minimal Example

```json
{
  "tag": "audio",
  "id": "podcast_track",
  "attrs": {
    "src": "audio/interview.wav",
    "volume": 0.9
  }
},
{
  "tag": "waveform",
  "attrs": {
    "mode": "bars",
    "audioId": "podcast_track",
    "bars": 48,
    "gap": 4,
    "radius": 4,
    "gradient": ["#38bdf8", "#818cf8", "#c084fc"]
  },
  "style": {
    "width": "900px",
    "height": "200px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `mode` | `string` | `"bars"` | Visual style: `"bars"`, `"wave"`, `"radial"`, `"glow-line"`. |
| `audioId` | `string` | `null` | Node `id` of a live `audio` or `narrator` element. Samples that audio clock and PCM envelope. |
| `src` | `string` | `null` | Independent audio file path/URL sampled at node-local time. |
| `synthetic` | `boolean` | `false` | When `true`, animates with a deterministic synthetic voice wave (no audio file required). Overrides `audioId` and `src`. |
| `bars` | `integer` | `36` | Number of spectrum samples across the visualizer (clamped to `1` – `256`). |
| `gap` | `number` | `4` | Horizontal gap in pixels between bars or radial spokes. |
| `radius` | `number` | `4` | Corner rounding radius for spectrum bars. |
| `mirror` | `boolean` | `true` | When `true`, bars grow symmetrically from the vertical center; `false` anchors bars to the bottom baseline. |
| `color` | `string` | `"#38bdf8"` | Solid color used when `gradient` is omitted. |
| `gradient` | `string[]` | `["#38bdf8", "#818cf8", "#c084fc"]` | Array of 2+ color strings forming a linear or radial gradient ramp. |
| `strokeWidth` | `number` | `3` | Line stroke width for `wave` and `glow-line` modes, or minimum spoke thickness for `radial`. |
| `innerRadius` | `number` | `50` | Inner circle cut-out radius in pixels for `radial` mode. |
| `minHeight` | `number` | `4` | Floor amplitude in pixels ensuring quiet passages remain subtly visible. |
| `maxHeight` | `number` | `height * 0.85` | Peak amplitude extent in pixels. |

### C. Visual Modes

- **`bars`**: Vertical rounded columns. Width is calculated as `(width - (n - 1) * gap) / n`. Mirrored around center by default.
- **`wave`**: Continuous smooth Bézier curve connecting sample offsets, stroked with round caps and joins.
- **`radial`**: Circular ring with $2\pi / n$ angular spokes radiating outward from `innerRadius`. Ideal for square cards (`400x400`).
- **`glow-line`**: Multi-phase ribbon lines with sine envelopes simulating Siri-style voice assistants.

---

## 6. `captions` Node

Renders timed subtitle pills with automatic multi-line wrapping, overlap stacking, and word-by-word karaoke highlighting.

### A. Minimal Example

```json
{
  "tag": "captions",
  "attrs": {
    "wordHighlight": true,
    "highlightColor": "#facc15",
    "cues": [
      {
        "start": "0.5s",
        "end": "3.0s",
        "text": "Welcome to our native video rendering engine"
      },
      {
        "start": "3.0s",
        "duration": "2.5s",
        "text": "Ultra-fast broadcast quality output"
      }
    ]
  },
  "style": {
    "width": "800px",
    "height": "300px",
    "fontSize": "32px",
    "color": "#ffffff"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `cues` | `array` | `[]` | Array of cue objects: `{ start, end?, duration?, text }`. `start`/`end` accept time strings (`"1.5s"`, `"45f"`) or numbers. |
| `src` | `string` | `null` | Local file path to an `.srt` or `.vtt` subtitle file. Parsed at project load time. |
| `maxLines` | `integer` | `2` | Maximum simultaneously visible stacked cue pills (1 to 10). |
| `wordHighlight` | `boolean` | `false` | Karaoke mode: highlights currently spoken words using `highlightColor` with bold weight, dimming unspoken words. |
| `highlightColor` | `string` | `"#38bdf8"` | Foreground color for the active word during karaoke playback. |

### C. Cue Model & Timing Rules

- **Node-Local Timing**: Cue timestamps are evaluated against the *captions node's local time*. A cue with `"start": "1.0s"` appears 1.0 second after the captions node starts.
- **Word-Level Timing**: When inline cues or `.srt` files lack per-word timestamps, the engine partitions cue duration evenly across words (`duration / word_count`). WebVTT files with inline timestamps (`<00:01.000>Hello <00:02.000>World`) are mapped with millisecond accuracy.
- **Narrator Binding (`audioId`)**: Point `attrs.audioId` at a `narrator`
  id to drive karaoke from measured word timings instead of uniform splits:
  - **Cue-less mode** — with no `cues`/`src`, cues are synthesized from the
    narrator's word table (sentence-ish groups of ≤8 words).
  - **Explicit cues** — cue boundaries are kept, but each cue's word
    highlights snap to the overlapping narrator spans (unmatched tokens are
    interpolated inside the cue window).
  ```json
  { "tag": "captions", "attrs": { "audioId": "vo", "wordHighlight": true } }
  ```
- **Layout & Centering**: Pills are drawn with a semi-transparent backdrop (`rgba(0,0,0,0.65)`), rounded corners (10px radius), and bottom-center alignment within the node's layout rectangle.

---

## 7. `narrator` Node

The `narrator` node provides Text-to-Speech (TTS) narration. It functions as an invisible timeline anchor that synthesizes speech, caches audio on disk, determines exact audio durations, and allows visual nodes to trigger relative to speech milestones.

### A. Minimal Example

```json
{
  "tag": "narrator",
  "id": "voiceover_1",
  "start": "0s",
  "attrs": {
    "text": "In this tutorial, we explore native hardware acceleration.",
    "lang": "en",
    "model": "supertonic-local:supertonic-3",
    "voice": "M1",
    "pace": 1.0,
    "volume": 1.0
  }
}
```

### B. Chaining Visual Elements to Speech

Elements synchronize dynamically using topological DAG references:

```json
{
  "tag": "div",
  "id": "highlight_card",
  "triggerBy": "voiceover_1@start + 0.3s",
  "duration": "until:voiceover_1@end",
  "animationIn": {
    "preset": "fadeInUp",
    "duration": "0.5s"
  },
  "style": {
    "width": "600px",
    "height": "200px",
    "backgroundColor": "#1e293b"
  }
}
```

### C. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `text` | `string` | `""` | The speech script text to synthesize. Can also be supplied via node `content`. (Leave `src` omitted for TTS narration; `text` alongside pre-recorded `src` is used only as a transcript for forced word alignment.) |
| `src` | `string` | `null` | **Pre-recorded external audio file ONLY.** When provided, TTS synthesis is completely bypassed — NEVER set `src` on a TTS narrator node or point it to a `preview_voice` / `assets/tts/` cache file. |
| `lang` | `string` | `"en"` | BCP-47 language tag or ISO code (e.g. `en`, `hi-IN`, `bn-IN`, `ko`, `ja`, `fr`). Forwarded to the provider; used for voice validation. |
| `model` | `string` | *(tts.defaultModel)* | Strict `"service:model"` (e.g. `sarvam:bulbul:v4-flash`). Omit to use `tts.defaultModel`. |
| `voice` | `string` | *(auto)* | Voice identifier within the model (e.g. `M1`, `M2`, `F1`, `aparna_hi_customer`, `shubh`). Omit to use the model/global default voice. |
| `pace` | `number` | `1.0` | Speech rate multiplier (clamped to `[0.1, 5.0]`; `1.0` is standard speed). |
| `pitch` | `number` | `0.0` | Pitch adjustment for Sarvam models (clamped to `[-0.5, 0.5]`; ignored by other drivers). |
| `volume` | `number` | `1.0` | Audio volume multiplier (`0.0` to `1.0`). |
| `pan` | `number` | `0.0` | Equal-power stereo panning (`-1.0` to `1.0`). |
| `playbackRate` | `number` | `1.0` | Resampling playback speed. |
| `offset` | `string` \| `number` | `0` | Skip into source audio file. |
| `speechDuration` | `string` \| `number` | *(auto)* | Explicit speech-length override used when the node has no node-level `duration`. Normally left unset so the synthesized/estimated audio length wins. |

### D. Word Count Pace Estimation & Synthesis

When offline or prior to network synthesis, J2V calculates narrator node durations using conversational speech pacing:

$$\text{duration} = \max\left(0.6,\, \frac{\text{word\_count}}{2.5 \times \text{pace}}\right)$$

Standard conversational human speech is calculated at **150 words per minute (2.5 words per second)**:
- 5 words at `pace: 1.0` $\rightarrow 5 / 2.5 = 2.0\text{s}$.
- 5 words at `pace: 1.5` $\rightarrow 2.0 / 1.5 = 1.33\text{s}$.

During rendering, the synthesized WAV audio length replaces the estimate, shifting all downstream `triggerBy: "voiceover@end"` nodes with millisecond precision.

### E. Service Selection (`project.tts` + `attrs.model`)

Services are configured at the project level under `project.tts` (`services` map with `openaiCompatible` | `sarvam` | `elevenlabs` drivers); each narrator selects one with strict `model="service:model"` (or inherits `tts.defaultModel`):
- **Sarvam AI** (`sarvam:bulbul:v4-flash`, `sarvam:bulbul:v3`): 11 Indian languages (`hi-IN`, `bn-IN`, `gu-IN`, `kn-IN`, `ml-IN`, `mr-IN`, `od-IN`, `pa-IN`, `ta-IN`, `te-IN`, `en-IN`). Requires `SARVAM_API_KEY`.
- **Supertonic 3** (`supertonic-local:supertonic-3`): local OpenAI-compatible synthesis across 31 languages (`en`, `ko`, `ja`, `es`, `fr`, `de`, `it`, etc.) at `http://127.0.0.1:7788/v1`.
