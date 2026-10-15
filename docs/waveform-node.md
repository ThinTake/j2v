# Waveform Node

Audio-reactive visuals in the Rust (`j2v`) engine: spectrum bars, a smooth wave line, a radial voice ring, and Siri-style glow ribbons, all driven by a deterministic synthetic voice signal. Behavioral port of the TypeScript `<waveform>` node — same attrs, same synthetic-wave math, drawn with Skia primitives.

- Example project: `examples/waveform-captions-demo.json` (scenes `wave-bars`, `wave-wave`, `wave-radial`, `wave-glow`, plus the `podcast-combo` pairing)
- Implementation: `crates/j2v-render/src/waveform_node.rs` (`synthetic_frequencies`, `waveform_values`, `waveform_mode`, `render_waveform_node`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"waveform"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "waveform",
    "attrs": { "mode": "bars", "synthetic": true, "bars": 48 },
    "style": { "width": "900px", "height": "220px" }
}
```

The signal comes from attrs — never `content` or `children`. The node has **no intrinsic size**: always give an explicit `width`/`height`, otherwise it collapses to zero.

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `mode` | `"bars"` \| `"wave"` \| `"radial"` \| `"glow-line"` | `"bars"` | Visual style (§3). Unknown strings fall back to `bars`. |
| `synthetic` | boolean | `false` | Animate with the deterministic synthetic voice wave sampled at node-local time. |
| `src` | string | — | Audio URL/path. Renders the flat `minHeight` floor (the TS node with undecodable audio: active clock, zero amplitudes). |
| `audioId` | string | — | Narrator binding is **unsupported** in the offline renderer (no instance registry) — renders nothing. Use `synthetic: true`. |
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

`synthetic_frequencies(time, n)` reproduces the TS `AudioAnalyzer` synthetic branch exactly: `h1 = sin(t·5.2 + i·0.45)`, `h2 = cos(t·3.1 − i·0.3)`, `h3 = sin(t·9.0 + i·0.8)·0.4`, `raw = |h1·h2 + h3|`, weighted by `sin(i/n·π)·0.6 + 0.4`, clamped to `[0.05, 1]`, rounded to 3 decimals. Sampling uses node-local time (`max(0, localTime)`), so motion is deterministic per timestamp.

Source gating mirrors the TS `sampleTime` logic:

| Attrs | Result |
|---|---|
| `synthetic: true` | Live animated values |
| non-empty `src` (only) | All-zero values → flat `minHeight` floor still draws |
| neither / `audioId` only | Renders nothing (TS `sampleTime < 0` clears the canvas) |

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

1. **`synthetic: true` is the motion switch.** Without it (and without `src`) the node is transparent — if your waveform is invisible, this attr is the first thing to check.
2. **Size the box to the mode.** Bars/wave/glow want wide boxes (`900×220`); radial wants a square (`420×420`) so the ring stays circular.
3. **Mind `bars` vs. width.** 48 bars in 900px gives ~14px per bar+gap; 256 bars in the same box collapses toward the 2px floor and reads as noise. 36–64 is the sweet spot for bars.
4. **`maxHeight` is your headroom.** The default (`85%` of height) keeps peaks inside the box; raising it past the box height clips peaks (bars are not clipped to the rect — they just overdraw).
5. **Gradients want dark backgrounds.** The default cyan→violet ramp glows on near-black scenes and washes out on white ones — set `color` explicitly for light scenes.
6. **Silent dots are a feature.** `minHeight: 4` keeps the rhythm visible during quiet passages; set `0` only if you want true gaps.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | No `synthetic`, no `src` — the node is silent-blank by design (§4). Or a zero-size style box. |
| Flat dots that never move | `src` set without `synthetic` renders the zero-amplitude floor. Add `"synthetic": true` for motion. |
| `audioId` shows nothing | Narrator binding is unsupported offline — renders nothing by design. Use `synthetic: true`. |
| Ring looks elliptical | `radial` in a non-square box stretches the layout (spokes are angular, so the ring itself stays circular only if `innerRadius` fits both axes). Use a square box. |
| Glow ribbons look flat at the edges | Expected — the `sin(progress·π)` envelope pins both ends to the center line, like the TS node. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
