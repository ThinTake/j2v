# How-To: Project-Level Audio, Sound Effects & Music Mixing

This guide covers adding background music tracks, synchronizing scene-level sound effects, mixing voiceover narration, controlling volume and panning, and applying audio ducking techniques in J2V.

---

## 1. J2V Audio Architecture

The J2V audio engine operates on an offline, sample-accurate mixing pipeline:
- **Master Audio Clock**: Fixed at **48,000 Hz `f32` stereo** (the broadcast MP4/AAC standard).
- **Format Support**: Decodes MP3, WAV, AAC, FLAC, OGG, and M4A audio via Symphonia.
- **Resampling**: All audio assets (regardless of original sample rate or channel count) are resampled once to 48 kHz using Rubato FFT sinc resamplers.
- **Master Bus**: All tracks are summed into a 32-bit floating-point master buffer before encoding to high-bitrate AAC (`-b:a 320k`).

---

## 2. Project-Level Background Music (`project.audio`)

Declare background music tracks at the project root under the `audio` field. You can pass a single track object or an array of tracks:

```json
{
  "version": "1.0",
  "meta": { "title": "Audio Demo" },
  "audio": [
    {
      "id": "bgm-main",
      "src": "assets/music/cinematic-ambient.mp3",
      "volume": 0.25,
      "loop": true,
      "pan": 0.0,
      "start": "0s",
      "duration": "24s"
    }
  ],
  "scenes": []
}
```

### Track Properties:
| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `src` | `string` | *(required)* | Path to the audio file (relative to project root), URL, or `data:` URI. |
| `id` | `string` | `null` | Identifier for referencing by `waveform` nodes or scripts. |
| `volume` | `number` | `1.0` | Linear gain from `0.0` (silent) to `1.0` (full). |
| `pan` | `number` | `0.0` | Stereo panning from `-1.0` (hard left) to `1.0` (hard right). Equal-power curve. |
| `loop` | `boolean` | `false` | Loops audio continuously across the playback window. |
| `offset` | `number` \| `string` | `0` | Number of seconds to skip into the source audio file. |
| `start` | `number` \| `string` | `0s` | Global timeline start time. |
| `duration` | `number` \| `string` | *end of video* | Total playback window duration. |
| `muted` | `boolean` | `false` | When `true`, contributes silence without removing track from config. |

---

## 3. Scene-Level Sound Effects (`audio` Node)

For pinpoint sound effects (e.g. card whooshes, button clicks, pop sounds), place `audio` nodes inside scenes. Their timestamps are scene-relative and integrate into the topological DAG. Prefer procedural SFX — no files to download, deterministic, offline:

```json
{
  "tag": "audio",
  "id": "sfx-whoosh",
  "start": "card@start",
  "attrs": {
    "sfx": "whoosh",
    "volume": 0.55
  }
}
```

File-based SFX still work when you need a signature sound (`"attrs": {"src": "assets/sfx/whoosh.wav", "volume": 0.8, "pan": -0.3}`); `src` wins if both are set. Audition the catalog with `j2v sfx list` / `j2v sfx preview whoosh -o .j2v/sfx/whoosh.wav`.

### 3b. Auto-Foley (`autoSfx` — Zero-Boilerplate Micro-SFX)

For tactile motion feel without authoring dozens of `<audio>` nodes, set one project-level block:

```json
{
  "version": "1.0",
  "meta": { "title": "Auto Foley Demo" },
  "autoSfx": { "enabled": true, "style": "subtle-editorial", "gainDb": -18.0, "minGapMs": 180 },
  "scenes": []
}
```

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `enabled` | `boolean` | `true` | Master switch. `false` (or omitting `autoSfx`) emits zero cues. |
| `style` | `string` | `"subtle-editorial"` | `"subtle-editorial"` \| `"crisp-tech"` (brighter) \| `"minimal"` (quieter). |
| `gainDb` | `number` | `-18.0` | Output gain in dB; mixed peaks stay below −12 dBFS. |
| `minGapMs` | `number` | `180` | Same-type debounce in ms (rapid staggers collapse to one cue). |

What fires: `popIn`/`scaleIn`/`fadeInUp` mounts → `soft_pop`; cursor/presenter taps → `soft_click`; presenter ink (`circle`/`underline`/`box`/`connect`) or `<mark annotate>` → `pen_scratch` (stretched to `min(duration, 0.5s)`); camera zoom Δ>0.12 or non-`cut` transitions → `subtle_whoosh`. Cues duck −6 dB under narration. See `examples/auto-foley-demo.json` (render + listen: `j2v render examples/auto-foley-demo.json -o .j2v/auto-foley-demo.mp4` — it ships with a two-scene voiceover so you can hear the ducking).

---

## 4. Voiceover & Automatic Video Audio Extraction

- **`narrator` nodes**: Automatically synthesize speech via TTS or play pre-recorded voice files (`attrs.src`), sample-accurate to the spoken duration.
- **`video` nodes**: Any `video` element with an audio track automatically has its audio extracted, resampled, and mixed in sync with its playback speed (`speed`), start trim (`trimStart`), and `loop` settings!

---

## 5. Audio Ducking Strategy

Audio ducking lowers the volume of background music while voiceover narration is speaking, ensuring dialogue remains distinct and clear.

### Method 1: Static Gain Balancing (Recommended for Most Projects)
Because J2V's master mix bus operates in 32-bit floating point with generous headroom:
- Set speech narration (`narrator`) to `"volume": 1.0`.
- Set background music (`project.audio`) to `"volume": 0.18` to `0.25`.
- This creates clean, broadcast-standard separation between voice and music without requiring complex sidechain compressors.

### Method 2: Segmented Track Ducking (For Dramatic Intro / Outro Swells)
To play the background music loud during the intro, duck it during narration, and swell it back up at the outro, define multiple project audio track slices:

```json
"audio": [
  {
    "id": "bgm-intro",
    "src": "assets/music/theme.mp3",
    "start": "0s",
    "duration": "3s",
    "volume": 0.8
  },
  {
    "id": "bgm-narration",
    "src": "assets/music/theme.mp3",
    "start": "3s",
    "duration": "14s",
    "offset": 3.0,
    "volume": 0.2
  },
  {
    "id": "bgm-outro",
    "src": "assets/music/theme.mp3",
    "start": "17s",
    "duration": "5s",
    "offset": 17.0,
    "volume": 0.75
  }
]
```

---

## 6. Complete Recipe: Mixed Audio Scene

Save as `audio-mix-demo.json`:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Audio Mixing Demo",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "background": "#0b0f19"
  },
  "audio": [
    {
      "id": "bgm",
      "src": "assets/music/ambient.wav",
      "volume": 0.2,
      "loop": true
    }
  ],
  "scenes": [
    {
      "id": "scene-demo",
      "duration": "6s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "narrator",
          "id": "voice",
          "start": "0.5s",
          "attrs": {
            "text": "Listen to how the background track sits gently behind the voice narration, while the sound effect pops in with punch.",
            "lang": "en",
            "model": "supertonic-local:supertonic-3",
            "voice": "M1",
            "volume": 1.0
          }
        },
        {
          "tag": "audio",
          "id": "card-pop",
          "triggerBy": "voice@start + 0.2s",
          "attrs": {
            "src": "assets/sfx/pop.wav",
            "volume": 0.9,
            "pan": 0.4
          }
        },
        {
          "tag": "div",
          "triggerBy": "voice@start + 0.2s",
          "duration": "until:voice@end",
          "animationIn": { "preset": "popIn", "duration": "0.4s" },
          "style": {
            "left": "200px",
            "top": "300px",
            "backgroundColor": "#1e293b",
            "padding": "32px 48px",
            "borderRadius": "16px",
            "border": "1px solid #38bdf8"
          },
          "children": [
            {
              "tag": "text",
              "content": "SOUND EFFECT SYNCHRONIZED",
              "style": {
                "fontSize": "32px",
                "fontWeight": 700,
                "color": "#38bdf8"
              }
            }
          ]
        }
      ]
    }
  ]
}
```

---

## 7. Rendering Audio from CLI

When rendering your video, FFmpeg encodes the mixed 48 kHz stereo master bus:

```bash
# Standard MP4 render with 320 kbps high-fidelity AAC audio
j2v render audio-mix-demo.json -o output.mp4

# Custom audio bitrate (e.g. 192k or 320k)
j2v render audio-mix-demo.json -o output.mp4 --audio-bitrate 192k

# Video-only render (skips audio decode, mix bus, and muxing)
j2v render audio-mix-demo.json -o output.mp4 --no-audio
```
