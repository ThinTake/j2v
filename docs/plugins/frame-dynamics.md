# Frame Dynamics: `={{ }}`, `onFrame`, and Pre-baking

Frame scripts animate nodes across the video timeline: dynamic counters,
math-driven motion (sine waves, springs), and audio-reactive visuals.
They are **compiled at load, pre-baked once per active frame after
timeline resolution, and never executed in the render loop** — workers do
an O(1) table lookup per dynamic node per frame.

## 1. Two ways to author frame logic

**Inline reactive expressions** — prefix with `={{` on `content`,
`style.<prop>`, or `attrs.<prop>` (one level deep; nested placement is
rejected with guidance):

```json
{
  "tag": "div",
  "style": {
    "transform": "={{ `translateY(${round(sin(t * 3.0 + props.phase * 0.9) * props.amp, 2)}px)` }}",
    "opacity": "={{ 0.45 + 0.55 * (0.5 + 0.5 * sin(t * props.speed + props.phase)) }}"
  },
  "children": [
    { "tag": "span", "attrs": { "target": 250000 },
      "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), props.prefix, 0) }}" }
  ]
}
```

**`onFrame` hooks** — for multi-property or stateful updates:

```json
"onFrame": "if !state.contains(\"s\") { state.s = 1.0; state.v = 0.0; } let target = 1.0 + 0.06 * sin(progress * 12.566); let force = (target - state.s) * 120.0; state.v = (state.v + force * dt) * 0.90; state.s += state.v * dt; #{ style: #{ transform: `scale(${round(state.s, 4)})` } }"
```

Return shapes: `#{ content, style, attrs }` (any subset), a plain string
(content), or `()` (no change this frame). Unknown keys are an error.

## 2. `onFrame` from a `.rhai` file

Inline hooks work, but non-trivial logic belongs in a file:

```json
{ "tag": "div", "attrs": { "audioSrc": "../../assets/waveform-groove.wav" },
  "onFrame": "file:hooks/pulse.rhai" }
```

- The **whole file is the hook body**, evaluated once per active frame
  with the node frame scope. Helpers may live in the same file (they are
  re-defined per evaluation — cheap) or come from the template `script`.
- Paths resolve against the **project directory** at scene level (and in
  caller-provided slot content) or the **template directory** inside
  template definitions (including fragments). `..` escapes are rejected;
  missing files are load-time errors naming the file.
- Each referencing node gets an **independent `state`**; sharing one file
  across nodes is safe and encouraged (per-node tuning still flows through
  `props`, e.g. `attrs: { "phase_offset": 2.4 }`).

## 3. The per-frame scope

Scripts see **only their own node** — never the scene tree:

| Name | Meaning |
| ---- | ------- |
| `t` | seconds since this node became active |
| `dt` | frame delta (`1/fps`) |
| `progress` | normalized `0..1` node lifespan progress |
| `duration` | resolved node lifespan in seconds |
| `frame` | local frame index (`0, 1, ...`) |
| `global_time` / `global_frame` / `fps` | video-wide clock |
| `enter_progress` / `exit_progress` | `animationIn`/`Out` progress |
| `props` | this node's attributes (template params included — thread params explicitly through `attrs`) |
| `state` | mutable map persisted across this node's frames |
| `audio` | `{ rms, peak, bands }` — zeros unless opted in (below) |

`state` persists because baking evaluates frames sequentially in timeline
order — spring physics and accumulators bake deterministically, and later
render out-of-order across threads from the baked table.

## 4. How pre-baking works

1. After DAG timeline resolution, every node carrying `={{ }}` (hoisted
   into `frameExprs` at expansion, so typed `Style` fields keep parsing)
   or `onFrame` is baked for **exactly its active window**
   (`[resolved_start, resolved_end)` — a 2s node in a 60s video bakes 60
   frames, not 1800).
2. Each baked frame is a `FrameOverride` (`content` + style/attr patches)
   stored in `BakedNodeFrames` on the node, with an `affects_layout`
   flag.
3. At render time, layout and paint look up `baked.for_progress(progress)`
   in O(1) — no Rhai VM, no locks, in any thread order.

Content rewrites participate in text measurement, so dynamic text
re-flows layout per frame (correct); transform/opacity-only dynamics keep
the cached static layout (fast). There is deliberately **no**
`evaluate-at-render** path: what you bake is what every frame renders,
including in `render_frames_parallel` workers.

## 5. Audio reactivity (opt-in)

```json
{ "tag": "div", "attrs": { "audioId": "voiceover_1" }, "onFrame": "... audio.rms ..." }
{ "tag": "div", "attrs": { "audioSrc": "music/bass.mp3" }, "onFrame": "... audio.bands[i] ..." }
```

- `audioId` references an `<audio>`/`<narrator>`/`<video>` node id;
  `audioSrc` is a direct file path (resolved like any asset).
- Envelopes reuse the `<waveform>` PCM math: 50ms RMS window, 0.005
  silence gate, `(rms*4.2)^0.75` scaling, 8 spectrum bands.
- `audio` exposes `rms` (`0..1`), `peak`, and the `bands` array
  (`audio.bands[i]`). Undecodable sources are a bake error, never silent
  zeros. Nodes without `audioId`/`audioSrc` pay nothing.

## 6. Limits and restrictions

- Frame scripts are node-scoped: **table internals** (`tr`, `td`, `th`,
  `thead`, `tbody`, `tfoot`, `caption`, `colgroup`, `col`) reject
  `frameExprs`/`onFrame` with guidance (the CSS table algorithm measures
  cells statically). Put dynamics on the `<table>` itself (fully
  supported: content/style/attrs bake) or on regular nodes nested inside
  cells (`<counter>`, `<span>`, …), and generate cell *content* at load
  time with `{{ }}`/fragments.
- Layout-affecting baked props (`width`, `fontSize`, `content`, …) force
  per-frame Taffy layout for that scene; prefer paint-only dynamics
  (`transform`, `opacity`) for motion.
- Baked tables are `skip_serializing` (derivable by re-baking), so
  `j2v inspect --json` stays readable; `frameExprs`/`onFrame` serialize so
  bundled files re-bake identically.
