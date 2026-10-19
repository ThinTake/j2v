# Media Nodes (`<img>`, `<video>`, `<audio>`)

The media nodes handle visual and auditory assets across the J2V rendering engine. Images and video frames are decoded and composited with Skia graphics, while audio tracks are synchronized with sample accuracy through the offline Symphonia/Rubato audio mixer.

- **Implementation**:
  - Images: [`crates/j2v-render/src/image_node.rs`](../crates/j2v-render/src/image_node.rs), [`crates/j2v-render/src/assets.rs`](../crates/j2v-render/src/assets.rs)
  - Videos: [`crates/j2v-render/src/video.rs`](../crates/j2v-render/src/video.rs)
  - Audio: [`crates/j2v-audio/src/mixer.rs`](../crates/j2v-audio/src/mixer.rs), [`crates/j2v-audio/src/decode.rs`](../crates/j2v-audio/src/decode.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs) (`"img"`, `"video"`, `"audio"` arms)

---

## 1. Image Node (`<img>` or `<image>`)

Renders raster image assets (PNG, JPEG, WebP, GIF) with full CSS `object-fit` scaling, rounded corners, borders, shadows, and opacity.

### A. Minimal Usage
```json
{
  "tag": "img",
  "attrs": {
    "src": "assets/hero.png"
  },
  "style": {
    "width": "600px",
    "height": "400px",
    "borderRadius": "16px",
    "objectFit": "cover"
  }
}
```

### B. Attribute & Style Reference

| Property | Target | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` / `content` | `attrs` / node | string | `null` | Local file path (relative to project root), remote HTTP/HTTPS URL, or `data:image/...;base64,...` URI. |
| `objectFit` | `style` | string | `"contain"` | Scaling mode within bounds: `"contain"`, `"cover"`, `"fill"`, `"none"`. |
| `borderRadius` | `style` | length | `0` | Corner rounding radius in pixels or percentage. Clamped clipping avoids bleeding. |
| `opacity` | `style` | number | `1.0` | Node transparency from `0.0` (invisible) to `1.0` (fully opaque). |
| `boxShadow` | `style` | string | `null` | Outer drop shadow (e.g. `"0 20px 40px rgba(0,0,0,0.5)"`). |

---

## 2. Video Node (`<video>`)

Renders video footage frame-by-frame with precise timeline synchronization, frame seeking, playback speed control, trimming, and automatic audio track extraction.

### A. Minimal Usage
```json
{
  "tag": "video",
  "attrs": {
    "src": "assets/timelapse.mp4",
    "speed": 1.5,
    "trimStart": "3.0s",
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

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `src` / `content` | string | `null` | Path to the video file or URL (`.mp4`, `.mov`, `.webm`, `.mkv`). |
| `speed` | number | `1.0` | Video playback speed multiplier (`2.0` = 2× fast forward, `0.5` = slow motion). |
| `trimStart` | time / string | `"0s"` | Starting offset into the source video file (e.g. `"5s"`, `"90f"`, or `5.0`). |
| `loop` | boolean | `false` | When `true`, loops the video continuously over the node's lifespan. |

### C. Automatic Audio Extraction
When a `<video>` node contains an embedded audio track, the engine automatically extracts, decodes, resamples, and mixes the audio into the master render bus with sample accuracy, matching the video's `speed`, `trimStart`, and `loop` settings without requiring a separate `<audio>` node.

---

## 3. Audio Node (`<audio>`)

Controls background music, voiceover tracks, and sound effects within the timeline. Audio nodes do not render visual pixels on canvas; they feed the Symphonia/Rubato offline audio mixing engine.

### A. Minimal Usage
```json
{
  "tag": "audio",
  "attrs": {
    "src": "assets/soundtrack.mp3",
    "volume": 0.8,
    "loop": true
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Range | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` | string | `null` | Local path or URL | Path to audio file (`.mp3`, `.wav`, `.aac`, `.flac`, `.ogg`, `.m4a`). |
| `volume` | number | `1.0` | `0.0` – `2.0+` | Gain multiplier (`0.0` = silent, `1.0` = 100%, `1.5` = +3.5 dB boost). |
| `pan` | number | `0.0` | `-1.0` – `1.0` | Stereo panning (`-1.0` = full left, `0.0` = center, `1.0` = full right) using equal-power curve. |
| `playbackRate` | number | `1.0` | `0.25` – `4.0` | Pitch and speed playback rate multiplier. |
| `trimStart` / `offset` | time / number | `"0s"` | Positive time | Initial skip offset into the source audio file. |
| `loop` | boolean | `false` | `true` / `false` | Loops audio continuously over the node's duration. |
| `muted` | boolean | `false` | `true` / `false` | Mutes audio without removing the node from the DAG. |

---

## 4. High-Performance Media Pipeline

- **Images**: Loaded and cached via `ImageCache`. Supports base64 Data URIs directly with zero disk roundtrips.
- **Videos**: Decoded frame-by-frame on demand. Frames are scaled directly to the target canvas using Skia's Lanczos3 / Bilinear filtering with zero intermediate files.
- **Audio**: Decoded once via Symphonia, resampled via Rubato to 48 kHz, and mixed into a 32-bit floating point audio bus before single-pass AAC encoding into the final MP4 container.
