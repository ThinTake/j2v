# Progress Node

Animated progress indicator in the Rust (`j2v`) engine: linear bars, circular/radial rings, and segmented step blocks. Behavioral port of the TypeScript `<progress>` node — same attrs, same evaluation math, drawn with Skia primitives.

- Example project: `examples/progress-counter-ticker-demo.json` (scene `progress`: gradient linear bar, 8-segment block, circular ring)
- Implementation: `crates/j2v-render/src/progress_node.rs` (`evaluate_progress_ratio`, `render_progress_node`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"progress"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "progress",
    "attrs": { "mode": "linear", "from": 0, "to": 100, "duration": "3s" },
    "style": { "width": "800px", "height": "24px" }
}
```

Position and size come from `style` like every other node. When `style.width`/`height` are omitted the engine supplies defaults instead of collapsing to zero: `linear`/`segmented` bars fill the offered parent width (300px fallback) with `attrs.thickness` (20px default) as height; `circular`/`radial` rings default to 120×120. Explicit `width`/`height` always win when set. A static gauge is one attr away:

```json
{
    "tag": "progress",
    "attrs": { "mode": "circular", "value": 68, "showValue": true },
    "style": { "width": "180px", "height": "180px" }
}
```

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `mode` | `"linear"` \| `"circular"` \| `"radial"` \| `"segmented"` | `"linear"` | Visual style. `circular` and `radial` render identically (a ring). |
| `value` | number | — | Static fill. When present, **all animation attrs are ignored** and the ratio is `(value − min) / (max − min)`, clamped to 0–1. |
| `from` / `to` | number | `0` / `100` | Animated endpoints in data units (not 0–1). |
| `min` / `max` | number | `0` / `100` | Data range the ratio is normalized against. Lets a `from 20 → to 80` sweep fill the whole bar, or a `value` sit on a custom scale. Span is floored at `0.0001` (no division by zero when `min == max`). |
| `duration` | time string | node duration − `delay` | Sweep length. Falls back to the resolved node lifespan so a bare `from`/`to` fills exactly over the node's time on screen. |
| `delay` | time string | `"0s"` | Hold `from` before the sweep starts. |
| `easing` | string | `"easeInOut"` | Easing curve for the sweep (§3). Unknown names fall back to `easeInOut`. |
| `color` | color string | `"#38bdf8"` | Fill color. Any `#rgb` / `#rrggbb` / `rgb()` / `rgba()` the engine parses. |
| `gradient` | string[2+] | — | Horizontal gradient stops (`["#38bdf8", "#6366f1"]`), evenly spaced left→right. Wins over `color` for the fill. Needs ≥ 2 valid colors. |
| `trackColor` | color string | `rgba(255,255,255,0.12)` | Unfilled-track color. |
| `thickness` | number (px) | `height` (linear) / `8` (ring/segmented) | Bar height for `linear`/`segmented`, ring stroke width for `circular`. Clamped to ≥ 1. |
| `radius` | number (px) | `4` | Corner radius for bars and segments. Clamped to ≥ 0 (and to half the bar height / segment width, so pills never invert). |
| `segments` | int | `5` | Block count for `segmented`. Clamped to 2–100. |
| `gap` | number (px) | `4` | Gap between `segmented` blocks. Clamped to ≥ 0. |
| `showValue` | bool | `false` | Draw a `NN%` label: right of the bar for `linear`/`segmented`, centered in the ring for `circular`. |
| `clockwise` | bool | `true` | Ring sweep direction (`circular` only). `false` sweeps counter-clockwise from `startAngle`. |
| `startAngle` | number (deg) | `-90` | Ring sweep origin (`circular` only). `-90` = 12 o'clock, `0` = 3 o'clock. |

Time strings reuse the timeline grammar: `"2s"`, `"500ms"`, `"90f"` (frames at 30 fps), bare numbers are seconds.

## 3. Animation model

`ratio(t)` in 0–1, evaluated on node-local time (`local_time`, seconds since the node became active):

- `t <= delay` → `from` ratio; `t >= delay + duration` → `to` ratio (settles, never overshoots).
- In between: `from + (to − from) · ease((t − delay) / duration)`, normalized by `(min, max)`.

Named easings (same curves as the TS `getEasing`): `linear`, `easeIn`, `easeOut`, `easeInOut` (also `ease`), `easeInCubic`, `easeOutCubic`, `easeInOutCubic`, `easeInBack`, `easeOutBack`, `easeInOutBack`, `easeInElastic`, `easeOutElastic`, `easeInBounce`, `easeOutBounce`, `easeInOutBounce`, `spring` — plus CSS `cubic-bezier(a,b,c,d)` and `steps(n[, start|end])`. Anything else resolves to `easeInOut`, exactly like the TS node (typos never crash, they just ease quadratically).

```json
{ "tag": "progress", "attrs": {
    "mode": "linear", "from": 0, "to": 100,
    "delay": "0.5s", "duration": "2s", "easing": "easeOutCubic"
} }
```

## 4. Modes

**Linear** (default). Track is a rounded rect spanning the full node width; fill grows left→right. `thickness` defaults to the node `height`, so a `24px`-tall node is a `24px` bar; set `thickness: 8` inside a taller node for a slim centered bar. Gradient (when given) spans the full bar width, so the visible hue shifts as the fill grows.

```json
{ "tag": "progress", "attrs": {
    "mode": "linear", "from": 0, "to": 100, "duration": "3s", "easing": "linear",
    "gradient": ["#38bdf8", "#6366f1"], "trackColor": "#1e293b",
    "thickness": 18, "radius": 9, "showValue": true
}, "style": { "width": "800px", "height": "24px" } }
```

**Circular / radial.** A ring inscribed in `min(width, height)`: outer diameter minus half the stroke on each side (`r = size/2 − thickness/2`, floored at 2px). Progress is a stroked arc from `startAngle` with round caps; at ≥ 99.9% a complete ring is drawn instead of a 360° arc (no seam). The `%` label is set in the node `color` at `size × 0.22`, centered on the ring.

```json
{ "tag": "progress", "attrs": {
    "mode": "circular", "from": 0, "to": 100, "duration": "3s", "easing": "linear",
    "color": "#f59e0b", "trackColor": "#1e293b", "thickness": 16, "showValue": true
}, "style": { "width": "180px", "height": "180px" } }
```

**Segmented.** `segments` blocks share the width evenly after gaps (`segW = (w − (n−1)·gap) / n`, floored at 2px). Block `i` (0-based) is filled when `ratio · n > i` — i.e. the fill count is `ceil(ratio · n)`. A gradient fill spans the whole row so blocks read as one continuous sweep.

```json
{ "tag": "progress", "attrs": {
    "mode": "segmented", "segments": 8, "gap": 8,
    "from": 0, "to": 100, "duration": "3s", "easing": "linear",
    "color": "#10b981", "trackColor": "#1e293b", "thickness": 20, "radius": 5
}, "style": { "width": "800px", "height": "24px" } }
```

## 5. Using the progress node from the CLI

```bash
# Scrub the sweep (mid-fill, settling, showValue label)
./target/debug/j2v frame project.json --time 1.5s -o progress-mid.png

# Contact sheet across the whole animation
./target/debug/j2v strip project.json -n 6 --columns 3 -o strip.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: evaluation is pure arithmetic on `local_time` — the same timestamp renders byte-identical pixels every run.

## 6. Authoring tips

1. **Size the node, not the bar.** `thickness`/`radius`/`segments` are paint details; layout only sees `style.width`/`height`. A `showValue` label draws ~12px past the bar's right edge — leave room or let it bleed into padding.
2. **Omit `duration` for fire-and-forget sweeps.** It defaults to the node's on-screen lifespan, so the bar fills exactly while the node is live.
3. **`value` is for HUD gauges**, `from`/`to` for storytelling sweeps. Mixing them is pointless — `value` always wins.
4. **Rings want square boxes.** A `300×120` node still draws a `120px` ring (inscribed in the smaller side); the leftover width is empty.
5. **`min`/`max` rescale, `from`/`to` animate.** Download bars (`from 20 → to 80` on `min 0/max 100`) vs. full-sweep drama (`from 0 → to 100`) are independent choices.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | No `style.width`/`height` (node collapses to 0 — §1), or zero-size rect. Give an explicit rect. |
| Bar jumps to full instantly | `duration` shorter than expected, or `delay` past the node's end — the ratio clamps at `to` past the window. Check node `start`/`duration` vs. attr `delay`/`duration`. |
| `value: 50` fills halfway on a 0–200 scale | Correct: ratio is normalized by `min`/`max` (`50/200 = 25%`). Set `max` to match your data range. |
| Unknown `mode` string | Renders as `linear` (match falls through to the default arm) — check spelling. |
| Gradient looks solid | Needs ≥ 2 *valid* color strings; one bad stop disables the gradient and falls back to `color`. |
| `%` label clipped at the frame edge | `linear`/`segmented` labels draw outside the bar box (§6.1). Widen the node or move it off the edge. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
