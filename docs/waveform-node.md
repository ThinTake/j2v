# Waveform Node

Audio-reactive visuals in the Rust (`j2v`) engine: spectrum bars, a smooth wave line, a radial voice ring, and Siri-style glow ribbons, all driven by decoded audio (RMS envelope sampled per frame) or a deterministic synthetic voice signal. Behavioral port of the TypeScript `<waveform>` node — same attrs, same PCM analysis math, same synthetic-wave math, drawn with Skia primitives.

- Example project: `examples/waveform-captions-demo.json` (scenes `wave-bars`, `wave-wave`, `wave-radial`, `wave-glow` — each with an `<audio id="groove">` node bound via `audioId` at different `offset` slices of `assets/waveform-groove.wav` — plus the `podcast-combo` pairing)
- Implementation: `crates/j2v-render/src/waveform_node.rs` (`pcm_envelope`, `synthetic_frequencies`, `waveform_values`, `waveform_mode`, `render_waveform_node`; PCM via `j2v-audio::AudioCache`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"waveform"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "audio",
    "id": "groove",
    "attrs": { "src": "assets/waveform-groove.wav", "volume": 0.9 }
},
{
    "tag": "waveform",
    "attrs": { "mode": "bars", "audioId": "groove", "bars": 48 },
    "style": { "width": "900px", "height": "220px" }
}
```

The signal comes from attrs — never `content` or `children`. When `style.width`/`height` are omitted the node fills the offered parent width (600px fallback) at 120px height. Explicit `width`/`height` always win. The `<audio>` node doubles as the soundtrack: the CLI mixer muxes the same file into the rendered mp4, so what you see is what you hear.

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `mode` | `"bars"` \| `"wave"` \| `"radial"` \| `"glow-line"` | `"bars"` | Visual style (§3). Unknown strings fall back to `bars`. |
| `synthetic` | boolean | `false` | Animate with the deterministic synthetic voice wave sampled at node-local time (no audio file needed). Wins over `audioId`/`src`. |
| `src` | string | — | Audio file path/URL. Decoded once via the shared `AudioCache` (any Symphonia-supported container: WAV, MP3, AAC/M4A, OGG, FLAC), sampled at node-local time. Undecodable → flat `minHeight` floor. |
| `audioId` | string | — | Bind to an `<audio>` node id: samples that node's file on its playback clock (node-local time + its `offset`). Unresolvable id or undecodable file → flat floor. |
| `bars` | int 4–256 | `36` | Number of spectrum samples (clamped to 1–256 internally). |
| `gap` | number (px) | `4` | Gap between bars / radial spokes. Clamped to ≥ 0. |
| `radius` | number (px) | `4` | Bar corner radius (capped at half the bar size). |
| `mirror` | boolean | `true` | Bars grow symmetrically around the vertical center; `false` anchors them to the bottom edge. |
| `color` | color string | `"#38bdf8"` | Solid fill/stroke when no `gradient` is set. |
| `gradient` | string[2+] | `["#38bdf8", "#818cf8", "#c084fc"]` | Left→right linear gradient (radial gradient in `radial` mode). Single entries are ignored. |
| `strokeWidth` | number (px) | `3` | Line width for `wave` / `glow-line` (per-ribbon scaled) and spoke thickness floor for `radial`. Clamped to ≥ 0.5. |
| `innerRadius` | number (px) | `50` | `radial` ring radius that spokes grow out of. |
| `minHeight` | number (px) | `4` | Amplitude floor — silent bars still draw as dots/dashes, never vanish. |
| `maxHeight` | number (px) | `height × 0.85` | Full-scale amplitude extent. |

## 3. Modes

- **bars**: `barWidth = (w − (n−1)·gap) / n` (floor 2px), `barHeight = max(minHeight, amp·maxHeight)`, mirrored around center or bottom-anchored, rounded rects. Gradient runs left→right across the whole node.
- **wave**: one sample per bar index with alternating-sign offsets (`±amp·maxHeight/2`, `0` when silent), connected with quadratic smoothing through segment midpoints, stroked with round caps/joins.
- **radial**: `angleStep = 2π/n` spokes from `innerRadius`, round-capped, thickness `max(2, 2π·innerRadius/n − gap)`, length `max(minHeight, amp·maxHeight/2)`. Gradient is radial (center → half the min dimension).
- **glow-line**: three ribbons `(phase, scale, alpha, width-scale)` = `(0, 1.0, 0.9, 1.0)`, `(1.2, 0.7, 0.5, 0.8)`, `(2.4, 0.4, 0.3, 0.6)`; `y = center + sin(progress·12 + t·6 + phase)·amp·(maxHeight/2)·sin(progress·π)·scale`, sampled every 4px. Amplitudes are linearly interpolated between adjacent bars (the TS node steps per-bar, which reads as stairs at 4px sampling — same motion, minus the aliasing).

## 4. Signal model

`pcm_envelope(clip, time, n)` reproduces the TS `AudioAnalyzer.getFrequenciesAt` PCM branch exactly: 50ms window centered on the sample (`start = floor(t·sr) − floor(0.05·sr)/2`), `floor(span/n)` stride, per-bar RMS over the first channel, silence gate below `0.005`, scaling `min(1, (rms·4.2)^0.75)`, 3-decimal rounding. Guards match too: `time < 0` and `time > duration` yield zeros.

`synthetic_frequencies(time, n)` reproduces the TS synthetic branch exactly: `h1 = sin(t·5.2 + i·0.45)`, `h2 = cos(t·3.1 − i·0.3)`, `h3 = sin(t·9.0 + i·0.8)·0.4`, `raw = |h1·h2 + h3|`, weighted by `sin(i/n·π)·0.6 + 0.4`, clamped to `[0.05, 1]`, rounded to 3 decimals. Sampling uses node-local time (`max(0, localTime)`), so motion is deterministic per timestamp.

Source gating mirrors the TS `sampleTime` logic:

| Attrs | Result |
|---|---|
| `synthetic: true` | Live synthetic values (wins over everything) |
| `audioId` → live `<audio>` node | Real RMS envelope on the audio node's clock (its local time + `offset`) |
| `audioId` unresolvable / file undecodable | Flat zeros (TS: warning + empty-analyzer zeros) |
| non-empty `src` | Real RMS envelope at node-local time; undecodable → flat zeros |
| neither | Renders nothing (TS `sampleTime < 0` clears the canvas) |

Decoding is cached per `src` (base dir = project file directory, like images/video), so scrubbing frames never re-decodes. Loop/playbackRate affect the mix, not the waveform clock (documented gap vs. the TS `currentPlaybackTime`).

## 5. Using the waveform node from the CLI

```bash
# Mid-motion frame (bars at full chatter)
./target/debug/j2v frame project.json --time 2s -o wave.png

# Contact sheet across all four modes
./target/debug/j2v strip project.json -n 7 --columns 4 -o strip.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: values are pure arithmetic on `local_time` — the same timestamp renders byte-identical pixels every run.

## 6. Authoring tips

1. **Bind, don't fake, when there's audio.** `audioId` + a real `<audio>` node gives true reactive motion (and the same file lands in the mp4 mix). `synthetic: true` is for file-less motion graphics — pick one.
2. **Size the box to the mode.** Bars/wave/glow want wide boxes (`900×220`); radial wants a square (`420×420`) so the ring stays circular.
3. **Mind `bars` vs. width.** 48 bars in 900px gives ~14px per bar+gap; 256 bars in the same box collapses toward the 2px floor and reads as noise. 36–64 is the sweet spot for bars.
4. **`maxHeight` is your headroom.** The default (`85%` of height) keeps peaks inside the box; raising it past the box height clips peaks (bars are not clipped to the rect — they just overdraw).
5. **Gradients want dark backgrounds.** The default cyan→violet ramp glows on near-black scenes and washes out on white ones — set `color` explicitly for light scenes.
6. **Silent dots are a feature.** `minHeight: 4` keeps the rhythm visible during quiet passages; set `0` only if you want true gaps.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | No `synthetic`, no `src`, no `audioId` — the node is silent-blank by design (§4). Or a zero-size style box. |
| Flat dots that never move | Clock in a silent region (past file end, or a quiet passage) — all-zero envelope renders the `minHeight` floor. Scrub to a louder timestamp to confirm. |
| `audioId` shows a flat floor | Id doesn't match any `<audio>` node (keys are plain ids — check spelling), or its file fails to decode. Falls back to zeros, never blank. |
| Ring looks elliptical | `radial` in a non-square box stretches the layout (spokes are angular, so the ring itself stays circular only if `innerRadius` fits both axes). Use a square box. |
| Glow ribbons look flat at the edges | Expected — the `sin(progress·π)` envelope pins both ends to the center line, like the TS node. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
