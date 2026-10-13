# Scene Transitions

Frame-accurate cuts between scenes in the Rust (`j2v`) engine. One cut carries exactly one effect, composited on the CPU with Skia — no browser, no GPU required.

- Example project: `examples/transition-demo.json`
- Rendered demo (45s, 720p, every preset + option, labeled on screen): `examples/assets/transition-demo.mp4`
- Quick preset tour: `examples/transition-showcase.json`

## 1. Mental model

```json
{
    "id": "scene-2",
    "duration": "4s",
    "transition": { "preset": "blinds", "duration": "0.8s", "count": 10 },
    "nodes": [ ... ]
}
```

`scene.transition` answers one question: **how does this scene arrive?** It governs the cut *from the previous scene into this scene*. There is intentionally no `in`/`out` pair — two different effects fighting over the same pixels is incoherent, so the model forbids it.

Two related concepts complete the picture:

| Field | Governs | Plays over |
|---|---|---|
| `scene.transition` (scene 2+) | cut from previous scene | shared overlap window (see §3) |
| `scene.transition` (scene 1) | entrance | head of scene 1, from the project background |
| `project.outro` | end of video | tail of the last scene, into the project background |

```json
{
    "meta": { "background": "#000000", "...": "..." },
    "outro": { "preset": "fadeToBlack", "duration": "0.6s" },
    "scenes": [ ... ]
}
```

## 2. Transition object reference

```json
"transition": {
    "preset": "diagonalWipe",
    "duration": "0.8s",
    "easing": "easeInOut",
    "angle": 45,
    "feather": 0.25,
    "count": 8,
    "direction": "horizontal",
    "intensity": 0.7,
    "seed": 1234
}
```

| Field | Type | Default | Meaning |
|---|---|---|---|
| `preset` | enum (see §4) | `"fade"` | Which effect. Unknown names are a **hard parse error** — use `"cut"` for a hard cut. |
| `duration` | time string | `"0.5s"` | Cut length. Same grammar as everywhere: `"0.8s"`, `"500ms"`, `"24f"`. Clamped (see §3). |
| `easing` | string | per preset | `linear`, `ease`, `easeIn`, `easeOut`, `easeInOut`, `cubic-bezier(x1,y1,x2,y2)`. Applied to the 0→1 cut progress. |
| `count` | integer | per preset | `blinds` slats, `paintBrush` strokes, `liquidDrops` droplets, `glitch`/`glitchReveal` slices. Clamped to a sane range. |
| `angle` | degrees | `45` | `diagonalWipe` travel direction. |
| `feather` | 0–1 | `0.15` | Soft-edge width of the `diagonalWipe` mask, as a fraction of the frame's smaller side. `0` ≈ hard edge. |
| `direction` | string | `"horizontal"` | `blinds`: `"horizontal"` (bands stack vertically, open from center) or `"vertical"` (bands stack horizontally, open left→right). |
| `intensity` | 0–1 | `0.7` | Strength of `glitch`, `glitchReveal`, `liquidStreaks`. |
| `seed` | integer | hash of scene id | Deterministic seed for all procedural noise (slat stagger, bristle jitter, drop positions, glitch slices). Same project + same frame = byte-identical pixels, every run. Set it explicitly only if you want two cuts to share (or deliberately differ in) their noise pattern. |

## 3. Timing semantics

Cut time is **shared, not added**. A `0.8s` transition into scene B means B starts `0.8s` before A ends — the last 0.8s of A plays underneath the arriving B:

```
scene A:  |================|
scene B:          |================|
                   ^^^^^^^^^
                   0.8s overlap (the cut)
```

Consequences:

- **Total duration** = Σ scene durations − Σ overlaps. Check it with `j2v duration project.json --json` (per-scene `transition` + `outro` are reported).
- **Leave handles.** Important content (a punchline, a chart reveal, a title) must not sit exactly on a boundary — it will be covered, sliced, or distorted by the incoming effect. Extend the scene or move the key frame earlier.
- **Overlap is clamped** to half of the shorter adjacent scene, so a long cut can never swallow a whole scene or rewind into earlier scenes: `overlap = min(duration, 0.5 × prev, 0.5 × current)`.
- **`cut` has no overlap.** The next scene starts exactly when the previous ends.

## 4. Preset catalog

### Basic cuts

| Preset | Look | Notes |
|---|---|---|
| `cut` | Instant switch | No overlap; `duration` ignored. |
| `fade` (alias `crossfade`, the default) | A dissolves into B | The safe default. |
| `dissolve` | Film-style dissolve | Slightly softer curve than `fade`. |
| `fadeToBlack` | A → black → B | Dips through black mid-cut; great between acts. |
| `slideLeft` / `slideRight` / `slideUp` / `slideDown` | Push: A slides out, B slides in behind it | Both scenes fully opaque throughout. Try `"easing": "linear"` for a constant-velocity push (default `easeInOut` eases both ends). |
| `wipeLeft` / `wipeRight` / `wipeUp` / `wipeDown` | Hard-edge reveal | `wipeLeft` reveals B growing from the left edge. For soft edges use `diagonalWipe`. |
| `zoomIn` | A holds while B settles down from 1.5× with a fade | Punchy entrance. |
| `zoomOut` | A shrinks away while B grows from 0.5× | Gentle pull-back. |

### Wipes, blinds, mosaic

| Preset | Options in action |
|---|---|
| `diagonalWipe` | `"angle": 45` travels bottom-left → top-right; `"angle": 135` takes the other diagonal. `"feather": 0.5` gives a wide soft band; `0` is nearly hard. |
| `blinds` | `"count": 4` wide slats, `"count": 16` narrow slats. `"direction": "vertical"` stacks the slats horizontally (they open left→right). Slats open staggered top→bottom (or left→right). |
| `pixelate` | No options. Both scenes go coarse, then blocks flip from A to B in a stable hashed order — crisp even on flat colors. |

### Paint & liquid

| Preset | Options in action |
|---|---|
| `paintBrush` | `"count": 2` two broad bands, `"count": 6` fine strokes. Strokes sweep left→right with staggered timing and a jittered bristle fringe along each head. |
| `liquidStreaks` | `"intensity": 0.4` gentle wobble, `1.0` full turbulence. B arrives as wobbling vertical strips that settle; the effect is zero at both ends so endpoints are pixel-clean. |
| `liquidDrops` | `"count": 3` three big discs, `"count": 12` many small ones. Droplets pop in staggered and grow until their union covers the frame; crisp rims read as surface tension. |

### Glitch & page

| Preset | Options in action |
|---|---|
| `glitch` | `"intensity": 0.5` light tear, `1.0` heavy displacement. Slice offsets + red/cyan channel ghosts + scanline bars ramp up and **snap** to clean B at the end — the punch is the point. |
| `glitchReveal` | Same machinery under a mid-peaking envelope: chaos at 50%, clean frames at both ends. Use `"count": 40` for finer slices. |
| `pageTurn` | No options. Corner curl with a soft fold shadow and gray backface flap (2D approximation — reads as a page, not true 3D perspective). |

## 5. Easing

Easing reshapes the 0→1 cut progress before the effect reads it:

- **Defaults**: `easeInOut` for wipes, masks, slides, page; `linear` for `glitch`/`glitchReveal` (easing a glitch looks wrong); `easeOut` for `pixelate`/`dissolve`.
- **Override** per cut: `"easing": "linear"` is the most useful — constant-velocity slides and wipes.
- `cubic-bezier(0.42,0,0.58,1)` etc. reuse the same solver as node animations.

## 6. Using transitions from the CLI

```bash
# Timeline math: starts, overlaps, outro
./target/debug/j2v duration project.json --json

# Inspect a cut midpoint: cut into scene B starts at B.start,
# midpoint = B.start + duration/2
./target/debug/j2v frame project.json --time 3.4s -o cut-mid.png

# Full render (transitions add ~2 scene renders + a 5–90ms blend per cut frame)
./target/debug/j2v render project.json -o out.mp4
```

To find cut windows, read `start` + `transition.duration` per scene from the `--json` output. For deterministic checks, render the same timestamp twice — pixels must be byte-identical (there is a regression test enforcing this for every preset).

## 7. Authoring tips

1. **One idea per cut.** A 0.6–1.0s effect over a 2s+ scene reads best. Cuts longer than the surrounding content get clamped — keep cuts under half your shortest scene.
2. **Match energy.** `glitch`/`pageTurn`/`paintBrush` are loud — reserve them for act breaks; use `fade`/`wipe`/`blinds` for routine flow.
3. **Mind the text.** Centered titles survive most effects; edge-anchored text gets clipped first by wipes and slides. Pixelate dissolves thin text into nothing mid-cut — that is the effect working, not a bug.
4. **Entrances and outros are free.** Scene 1's `transition` fades/rises from the project background; `outro: { "preset": "fadeToBlack" }` is the standard ending. Both reuse the full preset catalog.
5. **Performance.** Blends cost 5–90ms/frame at 1080p on CPU; only cut frames pay it (steady frames use the direct path). `pixelate`/`glitch` do the most per-frame allocation; `fade`/`wipe`/`slide` are cheapest. If a cut stutters, shorten it before changing the preset.

## 8. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| `unknown variant "swirl"` parse error | Preset names are a closed enum (see §4). Check spelling/case (`slideLeft`, not `slideleft`). |
| Cut shorter than authored | Clamped to half the shorter scene (§3). Lengthen the scenes or shorten the cut. |
| `cut` seems to do nothing special | Correct — it is a hard cut by design; `duration` is ignored and no overlap is created. |
| Important frame hidden mid-cut | Expected overlap behavior (§3): add handles. |
| Same timestamp renders differently across runs | Should never happen — every effect is seeded. If you see it, it's a bug: file it with the project JSON and timestamp. |
| `frame` PNG export feels slow on detailed cuts | That's the debug-build PNG encoder (`image` crate), not the transition — the MP4 path streams raw pixels and is unaffected. |
