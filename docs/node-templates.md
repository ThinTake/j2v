# Node Templates & Rhai Plugin System

Reusable UI components (`<ui-card>`, `<leaderboard>`, `<spring-counter>`)
authored as **JSON + Rhai** — no Rust recompilation. Templates expand to
primitive nodes at project load time; frame-time dynamics (`={{ ... }}`,
`onFrame`) are pre-baked per active frame after timeline resolution, so the
parallel Skia render loop runs with **zero scripting overhead**.

Example project: `examples/templates-showcase/project.json`.

---

## 1. Template discovery

When a project loads, custom tags resolve in this order:

1. **Explicit `"templates"` map** in `project.json`:
   ```json
   "templates": {
     "ui-card": "components/ui-card.json",
     "leaderboard": { "src": "components/leaderboard.json", "script": "components/leaderboard.rhai" }
   }
   ```
   Paths resolve relative to the project file. `..` escapes are rejected.
2. **`<project_dir>/templates/<tag>.json`** (auto-discovered).
3. **`<j2v_binary_dir>/templates/<tag>.json`** (shipped standard library).

A companion Rhai script loads from `"script"` when declared, otherwise from
a sibling `<stem>.rhai` file when present.

## 2. Authoring a template

`templates/ui-card.json`:

```json
{
  "name": "ui-card",
  "description": "Glassmorphic metric card with header and body slots",
  "props": {
    "title": { "type": "string", "required": true },
    "subtitle": { "type": "string", "default": "" },
    "accent": { "type": "color", "default": "#38bdf8" },
    "elevated": { "type": "bool", "default": true }
  },
  "script": "ui-card.rhai",
  "inlineScript": "fn badge_bg(c) { ... }",
  "root": { "tag": "div", "...": "..." },
  "fragments": { "row_item": { "tag": "div", "...": "..." } }
}
```

- `props` types: `string`, `number`, `bool`, `color`, `array`, `object`.
  Missing required props are hard errors; unknown props warn with a
  "did you mean" hint; declared defaults are injected automatically.
- `root` is the component's node tree (`{{ ... }}` expressions allowed).
- `fragments` are named reusable sub-trees instantiated from Rhai via
  `fragment("row_item", #{ row: row, idx: idx })`.

### Calling a template

```json
{
  "tag": "ui-card",
  "id": "revenue",
  "start": "0.5s",
  "duration": "4s",
  "style": { "width": "640px" },
  "animationIn": { "preset": "fadeInUp", "duration": "0.6s" },
  "attrs": { "title": "MRR", "subtitle": "Q4 2026", "accent": "#10b981" },
  "children": [ { "slot": "body", "tag": "counter", "...": "..." } ]
}
```

Parameters go in `attrs` (or the `props` alias). Caller `id` / `start` /
`duration` / `end` / `triggerBy` / `style` / `animationIn` / `animationOut`
apply to the expanded root (`style` merges over the template base,
`animations` concatenate). Caller `attrs` also merge into the root attrs so
`props.*` stay available to frame scripts.

### ID namespacing

Internal template ids are prefixed with the instance id
(`"header_row"` inside `<ui-card id="revenue">` becomes
`"revenue__header_row"`), and relative timeline references are rewritten
(`"header_row@end + 0.2s"` -> `"revenue__header_row@end + 0.2s"`). Multiple
instances never collide in the timeline resolver. Slotted caller children
keep their author-given ids.

## 3. Slots

Template side:

```json
{ "tag": "slot", "attrs": { "name": "header" } }
{ "tag": "slot" }
```

- `{ "tag": "slot" }` is the default slot; named slots use
  `"name"` (or `"attrs.name"`, `"attrs.slot"`).
- `children` on a `<slot>` node are **fallback content**, rendered only when
  the caller provides nothing for that slot.
- Placeholders splice in place — no wrapper node is created.

Caller side — any child can target a slot:

```json
{ "slot": "header", "tag": "img", "attrs": { "src": "trend.svg" } }
{ "tag": "slot", "name": "header", "children": [ ... ] }
```

Children without a `slot` go to `"default"` (or `"body"` when the template
only declares a `body` slot). Unknown slot names warn with a suggestion and
fall back to the default/body slot.

## 4. Load-time expressions (`{{ ... }}`)

Evaluated once during expansion. A string that is *exactly one* expression
keeps its type (`"delay": "{{ idx * stagger }}s"` stays a string,
`"data": "{{ compute_series(props.items) }}"` stays an array/object/number).

```json
"border": "1px solid {{ props.accent }}",
"boxShadow": "{{ if props.elevated { \"0 20px ...\" } else { \"none\" } }}",
```

> Literal braces: `\{{` renders a literal `{{` and is never evaluated
> (e.g. shell snippets like `docker ps --format '{{.Names}}'` written as
> `"cmd": "docker ps --format '\\{{.Names}}'"`). Unparseable `{{ ... }}`
> spans also fall back to literal text with a one-time
> `template-literal-braces` warning (legacy compat); genuinely broken
> expressions that *parse* (unknown variables, type errors) still fail
> fast. Rhai strings themselves are double-quoted (or backticks) — single
> quotes are chars and multi-char `'...'` is a parse error.
>
> Note: project `${variables}` are substituted into template files too, so
> avoid a bare `` `${name}` `` inside Rhai backticks when `name` is also a
> project variable — write `` `${name + ""}` `` or rename instead.

### Data-driven generation with Rhai + fragments

**There is no `$for`/`$if` DSL** — plain Rhai control flow plus the
`fragment()` helper covers it. Inside any `"children": [...]` array, a
`"{{ expr }}"` element is spliced by result:

- `()` (e.g. a false `if`) — dropped,
- a node map — inserted,
- an array of node maps — spliced in place.

```json
"inlineScript": "fn render_rows(rows, stagger) { let out = []; for (row, idx) in rows { if row.score > 0 { out.push(fragment(\"row_item\", #{ row: row, idx: idx, rank: idx + 1, delay: `${idx * stagger}s` })); } } out }",
"children": ["{{ render_rows(props.rows, props.stagger) }}"]
```

Inside `fragment()` calls the fragment JSON interpolates with the template
scope **plus** the passed vars (`row`, `idx`, ...). Rhai strings are
double-quoted (or backticks); single quotes are chars, not strings.

## 5. Frame-time dynamics (`={{ ... }}` and `onFrame`)

Frame scripts are **compiled at load, pre-baked per active frame after
timeline resolution, and never run in the render loop**. Baking covers only
`[resolved_start, resolved_end)` — a 2s node in a 60s video bakes 60
frames, not 1800.

### Inline reactive expressions

Prefix with `={{` on `content`, `style.<prop>`, or `attrs.<prop>`:

```json
{
  "tag": "span",
  "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), props.prefix, 0) }}",
  "style": { "opacity": "={{ clamp(progress * 2.0, 0.0, 1.0) }}" }
}
```

At bake time these are hoisted into a per-node `frameExprs` map (this is
what keeps typed `style` fields parsing). Expression scope:

| Name | Meaning |
| ---- | ------- |
| `t` | seconds since this node became active |
| `dt` | frame delta (`1/fps`) |
| `progress` | normalized `0..1` lifespan progress |
| `duration` | resolved node lifespan (s) |
| `frame` | local frame index (`0, 1, ...`) |
| `global_time` / `global_frame` / `fps` | video-wide clock |
| `enter_progress` / `exit_progress` | `animationIn`/`Out` progress |
| `props` | **this node's own** attributes (thread params explicitly through `attrs`) |
| `state` | mutable map persisted across this node's frames |
| `audio` | `{ rms, peak, bands }` — zeros unless the node opts in (below) |

`state` persists because baking evaluates frames sequentially in timeline
order — spring physics and accumulators bake deterministically, and later
render out-of-order across threads from the baked table. On the `div` above,
`state.s` converges while every frame stays reproducible.

### `onFrame` hooks

For multi-property or stateful updates, return a map (or a content string):

```json
"onFrame": "if !state.contains(\"s\") { state.s = 1.0; state.v = 0.0; } let target = 1.0 + 0.06 * sin(progress * 6.2831 * 2.0); let force = (target - state.s) * 120.0; state.v = (state.v + force * dt) * 0.90; state.s += state.v * dt; #{ style: #{ transform: `scale(${round(state.s, 4)})` } }"
```

Return shapes: `#{ content, style, attrs }`, a plain string (content), or
`()` (no change this frame). Unknown keys are an error.

### Audio-reactive nodes

Opt in per node — no overhead otherwise:

```json
{ "tag": "div", "attrs": { "audioId": "voiceover_1" }, "onFrame": "... audio.rms ..." }
{ "tag": "div", "attrs": { "audioSrc": "music/bass.mp3" }, "onFrame": "... audio.bands[0] ..." }
```

`audioId` references an `<audio>`/`<narrator>`/`<video>` node id;
`audioSrc` is a direct file path. Envelopes reuse the `<waveform>` PCM
math (50ms RMS window, `(rms*4.2)^0.75` scaling, 8 spectrum bands).
Undecodable sources are a bake error, not silent zeros.

### Table internals

Frame scripts (`={{ }}`, `onFrame`) are **not** supported directly on
table-internal tags (`tr`, `td`, `th`, `thead`, `tbody`, `tfoot`,
`caption`, `colgroup`, `col`) — the custom CSS table algorithm measures
cells statically. Baking rejects them with a guidance error. Instead:

- generate cell *content* at load time with `{{ }}`/`fragment()` loops
  (fully supported — this is how data-driven tables are built);
- put dynamics on the `<table>` node itself (content/style/attrs all bake)
  or on nodes nested *inside* cells (`<counter>`, `<span>`, ...), which
  paint through the regular node path.

### Layout vs paint

Baked overrides that touch layout props (`width`, `fontSize`, `padding`,
..., or `content` which changes text measurement) recompute Taffy layout
per frame for that scene. Paint-only dynamics (`transform`, `opacity`,
`backgroundColor`, `boxShadow`, ...) keep the cached static layout —
sine-wave motion and counters-over-fixed-boxes cost nothing extra.

## 6. Rhai standard library

Formatting: `format_number(v, d)`, `format_currency(v, symbol, d)`,
`format_compact(v, d)` (`1.5M`, `42.5k`), `format_percent(v, d)`,
`format_timer(s)` (`01:15`), `pad_start(v, len, pad)`.

Math: `lerp`, `clamp`, `remap`, `smoothstep`, `spring(t, stiffness,
damping, mass)`, `noise1d(x, seed)`, `noise2d(x, y, seed)`,
`rand01(seed, idx)`, `round(x, decimals)` (2-arg overload).

Easing (parity with `j2v-animation`): `ease_in`, `ease_out`,
`ease_in_out`, `ease_out_cubic`, `ease_out_back`, `ease_out_elastic`,
`ease_out_bounce`, `cubic_bezier(x1, y1, x2, y2, t)`.

Colors: `rgba(hex, alpha)`, `mix_color(a, b, t)`, `lighten(hex, amt)`,
`darken(hex, amt)`. Numeric args accept ints, floats, or numeric strings
(JSON integers arrive as Rhai INT).

Optional data: `get(obj, key, default)` — a missing key (or `()`) yields
`default` instead of tripping `if` with a type error
(`if get(row, "highlight", false) { ... }`). Plain `== true` / `== ""`
comparisons against possibly-missing fields are equally safe.

## 7. Examples

Reusable-template examples (one scene each) live in `examples/templates/`:

| Example | Shows |
| ------- | ----- |
| `01-slotted-card` | props + defaults, named slots with fallback content, caller style merging, staggered `animationIn` |
| `02-data-leaderboard` | Rhai `for` loop + `fragment()`, `if` filtering, running ranks, `format_compact`, per-row stagger delays |
| `03-badge-row` | tiny reusable component, default prop values, multiple timed instances |
| `04-nested-dashboard` | templates composing templates, scope chaining, per-instance ID namespacing with relative timeline refs |

Rhai plugin / frame-dynamics examples (one scene each) live in `examples/plugins/`:

| Example | Shows |
| ------- | ----- |
| `01-reactive-counter` | `={{ }}` content + style expressions, easing + formatting stdlib, no `onFrame` needed |
| `02-spring-physics` | stateful `onFrame` spring integrators (soft/stiff) + sine wobble |
| `03-sine-motion` | math-driven motion from per-node params (`t`, `sin`, phase offsets, opacity pulses) |
| `04-audio-reactive` | `audioSrc` RMS pulse + 8-band spectrum bars from `examples/assets/waveform-groove.wav` |

Validate any of them with `j2v validate <dir>/project.json` and preview
with `j2v frame <dir>/project.json --time 2s -o out.png`.

## 8. CLI integration

- `j2v render/frame/strip/duration/inspect` all load templates and
  pre-bake automatically (warnings print to stderr; `--json` stays clean).
- `j2v validate` checks template usage (unknown tags/props/slots, missing
  required props, type mismatches, Rhai syntax with file/line info) and
  then validates the **expanded** tree, so custom tags never leak into
  core validation.
- `j2v bundle` inlines `$ref`s **and** expands templates into a single
  self-contained primitive project file (`onFrame`/`frameExprs` preserved
  so dynamics survive).

## 8. Safety limits

Sandboxed engine: no filesystem/network/`eval`. Limits per evaluation:
50,000 ops (expansion) / 10,000 ops (per frame), call depth 32, expression
depth 128 (64 in functions), 64KB strings, 4,096 array items, 1,024 map
entries. Template nesting depth 16 (cycle-safe), 10,000 expanded nodes per
project. Template paths cannot escape their directories.

## 9. Rules of thumb

1. Frame scripts see **only their own node's `attrs`** — thread params
   explicitly (`"attrs": { "target": "{{ props.target }}" }`).
2. Prefer paint-only dynamics (`transform`, `opacity`) for motion; they
   skip layout recomputation.
3. Keep `{{ }}` pure (no `t`/`state`/`audio` — those are frame-time only).
   Nested template calls resolve against a *chained* scope: the caller's
   params are evaluated where the call was written, so
   `{"tag": "badge", "attrs": {"text": "{{ outer_var }}"}}` sees the outer
   template's vars; each instance scope then chains parent vars underneath
   its own props (own props win on conflicts).
4. `fragment()` is available inside `{{ }}` while its template expands;
   nested custom tags inside fragments expand with their own scope.
5. `style`/`content` type errors mentioning `frameExprs` mean a `={{ }}`
   failed to hoist — check for nested placement (only one level deep is
   hoisted).
