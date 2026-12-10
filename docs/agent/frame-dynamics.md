# J2V Frame Dynamics Reference (Embedded)

Pre-bake architecture: compile Rhai at load → resolve DAG → evaluate per active
frame sequentially into `BakedNodeFrames` → Skia workers do O(1) lookup, zero VM.

## Two modalities

### Inline `={{ expr }}`

```json
{ "tag": "span", "attrs": { "target": 250000 },
  "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), \"$\", 0) }}",
  "style": { "opacity": "={{ clamp(progress*3.0,0.0,1.0) }}",
    "transform": "={{ `translateY(${round(sin(t*3.0)*16.0,2)}px)` }}" } }
```

- Allowed only on `content`, `style.<prop>`, `attrs.<prop>` — one level deep.
  Hoisted to `frameExprs` so typed Serde never sees `={{`. Nested
  (`attrs.cfg.val`) or mixed (`translateX(={{x}}px)`) → hard error, use onFrame.
- Escape literal with `\={{`.
- Baked only for `[resolved_start, resolved_end)`. Outside window: zero cost.

### `onFrame` (string or file)

```json
{ "tag": "div", "onFrame": "if !state.contains(\"x\") { state.x = 0.0; state.v = 0.0; } let target = 120.0; let force = (target - state.x)*40.0; state.v = (state.v + force*dt)*0.94; state.x += state.v*dt; #{ style: #{ transform: `translateY(${round(state.x,2)}px)` } } }" }
```

Return contract: `#{content,style,attrs}` patches, plain String (= content),
or `()` no-op. Unknown key → `Bake` error. Caller `onFrame` replaces template
root; `frameExprs` merge (caller wins). Template `script` helpers merged into
bake AST and callable.

`file:hooks/pulse.rhai`: whole file is hook body (may define `fn`s at top).
Scene/slotted callers resolve vs project dir; template internals vs template
dir. No `..`/absolute escapes. Missing file → `Io` error. Each node gets
independent `state` even when sharing the same file — parametrize via
`attrs` (`props.phase_offset`).

```rhai
fn heartbeat(t, rate) { 0.5 + 0.5*sin(t*rate) }
let offset = get(props, "phase_offset", 0.0);
state.phase = if state.contains("phase") { state.phase + dt*2.0 } else { offset };
let pulse = 0.82 + 0.34*heartbeat(t+offset,5.2)*(0.35+0.65*ease_out_cubic(progress));
#{ style: #{ transform: `scale(${round(pulse*(1.0+0.05*sin(state.phase)),4)})`,
  opacity: `${clamp(0.35+0.65*progress,0.0,1.0)}` } }
```

## Per-frame scope

| Var | Type | Meaning |
| :--- | :--- | :--- |
| `t` | f64 | `scene_time - node_start` |
| `dt` | f64 | `1/fps` |
| `progress` | f64 | Lifespan 0..1 clamped |
| `duration` | f64 | `end-start` seconds |
| `frame` | INT | Node-local 0..N |
| `global_time` | f64 | `scene_start+scene_time` |
| `global_frame` | INT | Absolute frame |
| `fps` | FLOAT | e.g. 30.0 |
| `enter_progress` | f32 | animIn 0..1 else 1.0 |
| `exit_progress` | f32 | animOut 0..1 else 0.0 |
| `props` | Map | Node `attrs` (+ flat idents unless keyword collision) |
| `state` | Map | Mutable, carried frame→frame sequentially |
| `audio` | Map | `rms/peak/bands[8]`, zeroed unless opted in |

`state` pattern: `if !state.contains("x") { state.x = ...; }` init once, then
accumulate. Pre-baker clones state forward; workers read patches lock-free.

## Audio reactivity

Opt in per node: `"attrs": {"audioId": "narrator-voice"}` (refs `'audio'/`
`'narrator'/'video'` id) or `{"audioSrc": "assets/music.mp3"}` (project-rel).
Without either, `audio.*` are zeros (no decode).

Pipeline: 48kHz resample → 50ms RMS window at `global_time` → silence gate
<0.005 → perceptual `(rms*4.2)^0.75` → `rms/peak/bands[0..7]`.

```json
{ "tag": "div", "attrs": { "audioSrc": "assets/groove.wav", "band": 2 },
  "style": { "transformOrigin": "center bottom",
    "transform": "={{ `scaleY(${clamp(0.12+audio.bands[props.band]*1.1,0.12,1.2)})` }}" } }
```

## Limits and performance

- 10k ops per frame per node. `()`-safe, bounded loops, no recursion.
- Table internals ban: no `={{}}`/`onFrame` on
  `tr th td thead tbody tfoot caption colgroup col`. Error tells you to move to
  `'table'` or inner `'span'/'div'`.
- Paint-only (fast, reuse layout): `transform opacity backgroundColor color
  boxShadow filter zIndex visibility`, `math` state attrs (`mathState
  mathTransition`), plus `svg` diagram & SMIL attrs (`step progress reveal draw
  drawIds visibleIds highlightIds dimOpacity smil speed timeOffset time seek` —
  single-parse paint/time scrubbing, `affects_layout` untouched). For
  self-contained continuous vector motion (orbits, rotations, color shifts,
  stroke dashes), prefer declarative SVG SMIL over `onFrame` `src` rewrites;
  use `onFrame` when timing depends on `word.index`, `audio.*`, or stateful
  simulation. Layout-affecting (slow, `affects_layout`,
  re-layout + reshape): `width height margin* padding* gap top left fontSize
  lineHeight display flexDirection content`. Prefer `scaleX/scaleY/translate`
  over `width/height/top/left`.
- Active window only: `ceil(end*fps)-floor(start*fps)` frames baked.
- `baked_frames` never serialized (`skip_serializing`); `frame_exprs/on_frame`
  preserved through `j2v bundle`.

## Debug sequence

1. `j2v validate project.json --json` — syntax + hoist errors.
2. `j2v inspect project.json` — resolved times, counts.
3. `j2v frame -t <node@50%|2.0s> -o p.png` — single state.
4. `j2v strip -n 8 -c 4 -o f.png` — motion curve.
5. `j2v render -o out.mp4` — final.

## Error quick-map

- `Function not found` → define `fn` in template/file or use stdlib spelling.
- `Data type incorrect: () (expecting bool)` → wrap with `get(...,false)` or
  explicit `>0`/`==true`.
- `frame expressions ... one level deep` → move to `onFrame`.
- `onFrame returned unknown key` → only `content/style/attrs`.
- `frame scripts ... not supported on table-internal` → hoist to table/span.
- `operations/limit exceeded` → bound loops, simplify per-frame math.
- `file ... escapes its directory` → keep hook inside base dir.
