---
name: j2v-rhai-templates
description: Build reusable J2V video templates and reactive Rhai frame plugins. Use this skill whenever the user mentions J2V templates, reusable components, custom tags like ui-card or leaderboard, slots, fragments, props, onFrame hooks, baked frames, reactive expressions with {{ }} or ={{ }}, Rhai scripting, data-driven video from arrays, counters, springs, sine motion, or audio-reactive visuals — even if they don't say the word template. Triggers on any data-to-video list/grid/card task or animation logic task for the j2v CLI.
---

# J2V Rhai Templates & Frame Plugins

You generate **reusable J2V templates** (JSON + Rhai) and **reactive frame plugins**
(`={{ }}` / `onFrame`) for the compiled `j2v` CLI. The agent using this skill has
**no repo access** — only the `j2v` binary and the project directory. Everything
needed is embedded here; do not depend on remote docs or source code.

Read the bundled references as needed — do not guess APIs:

- `references/rhai-language.md` — complete Rhai 1.27 syntax usable in J2V
  (variables, types, strings, arrays, maps, operators, control flow, functions).
  Read before writing any Rhai expression.
- `references/j2v-stdlib.md` — every J2V-registered Rhai function with exact
  signatures and examples (`format_*`, `lerp`, `clamp`, easings, colors, `get`,
  `fragment`). Prefer these over hand-rolled math.
- `references/templates.md` — template file layout, discovery, props schema,
  caller overrides, slots, `fragment()` loops, ID namespacing, bundling.
  Read before creating or editing any `templates/*.json`.
- `references/frame-dynamics.md` — frame scope (`t`, `progress`, `state`,
  `audio`), `={{ }}` vs `onFrame` rules, `file:` hooks, audio opt-in,
  layout-vs-paint performance, table ban. Read before writing any animation.

## Operating context

- You work inside a J2V project directory containing `project.json` and
  optionally `templates/` and `hooks/` or `scripts/`.
- Available CLI (only interface to engine): `j2v validate`, `j2v frame`,
  `j2v strip`, `j2v duration`, `j2v inspect`, `j2v bundle`, `j2v render`.
- Never execute Rhai yourself. Write it into JSON; the engine pre-bakes it.
- Never invent helper functions. Only use functions listed in
  `references/j2v-stdlib.md`, `references/rhai-language.md` built-ins
  (`sin`, `cos`, `len`, `contains`, `type_of`, `to_float`, `to_int`,
  `to_string`), or `fn` helpers you define in the same template's
  `inlineScript`, companion `.rhai`, or top of a `file:` hook.

## Mandatory workflow

Follow these 5 steps for every task. Keep it guided but flexible — improvise
layout and content, never improvise the two-phase rules or validation gate.

### 1. Decide template vs inline

- Need reuse across scenes, typed props, slots, or data loops → create a
  template in `templates/<tag>.json` (+ optional `templates/<tag>.rhai`).
- One-off motion, counter, spring, wave, audio pulse → use inline
  `={{ expr }}` or `onFrame` directly in `project.json` nodes.
- Complex multi-property or stateful logic → use `"onFrame": "file:hooks/x.rhai"`.

### 2. Author the template definition

Create `templates/<tag>.json` with this exact shape:

```json
{
  "name": "<tag>",
  "description": "What it renders and its slot contract.",
  "props": {
    "title": { "type": "string", "required": true },
    "accent": { "type": "color", "default": "#38bdf8" },
    "count": { "type": "number", "default": 0 },
    "rows": { "type": "array" }
  },
  "inlineScript": "fn helper(x) { x + 1 }",
  "root": {
    "tag": "div",
    "id": "card_root",
    "style": { "padding": "{{ props.padding }}", "border": "1px solid {{ props.accent }}" },
    "children": [
      { "tag": "h2", "content": "{{ props.title }}" },
      { "tag": "slot", "attrs": { "name": "body" } }
    ]
  },
  "fragments": {
    "row_item": { "tag": "div", "children": [{ "tag": "text", "content": "{{ row.name }}" }] }
  }
}
```

Rules:

- `root` is required and must be a primitive tag (`div`, `text`, `span`, etc.).
  Never use a custom tag as `root`.
- `props` types: `string | number | bool | boolean | color | array | object | map`.
  Never set `required: true` together with `default` — it is a hard error.
- Companion script: explicit `"script": "ui-card.rhai"` or implicit sibling
  `<stem>.rhai`. Helpers must be pure `fn` definitions. Top-level statements
  are ignored at load time.
- Discovery priority: `project.templates.<tag>` path → `<project>/templates/<tag>.json`
  (or `<tag>/template.json`) → binary-adjacent `templates/`. Register in
  `project.json` under `"templates": { "<tag>": "templates/<tag>.json" }`
  for portability.
- Paths in `script` and `file:` hooks must stay inside their base dir.
  No absolute paths, no `..` escapes — the engine rejects them.

### 3. Instantiate correctly

```json
{
  "tag": "ui-card",
  "id": "revenue",
  "start": "0.2s",
  "animationIn": { "preset": "fadeInUp", "duration": "0.6s" },
  "attrs": { "title": "MRR", "accent": "#10b981" },
  "children": [{ "slot": "body", "tag": "counter", "attrs": { "from": 0, "to": 142500 } }]
}
```

Rules:

- Pass params under `attrs` (or `props` alias; `props` wins on collision).
  `slot` key is excluded from props.
- Caller `id` becomes the expanded root identity (never namespaced).
  Internal IDs auto-prefix as `<instance>__<internal>` (e.g. `rev__badge`).
  Never hardcode prefixed IDs; write `badge@end + 0.3s` and let the engine rewrite.
- Caller `style` deep-merges over root; `start/end/duration/triggerBy`,
  `animationIn/Out`, `onFrame` replace; `animations` concatenate;
  `attrs`/`frameExprs` merge (caller wins).
- Slots: template declares `{ "tag": "slot", "attrs": { "name": "body" } }`
  with optional fallback `children`. Caller routes via `"slot": "body"` per node
  or `{ "tag": "slot", "name": "body", "children": [...] }` grouping.
  Unlabelled children go to `default`, or to `body` if no `default` exists.
  Unknown slots warn and fall back leniently — fix the name.

### 4. Choose the correct dynamic phase

This is the most common failure. Memorize this table:

| Syntax | When it runs | What it sees | Use for |
| :--- | :--- | :--- | :--- |
| `{{ expr }}` | Load time, once | `props`, flat props, loop vars, helper `fn`s, `fragment()` | Text, styles, ids, delays, data loops, conditionals |
| `={{ expr }}` | Every active frame, pre-baked | `t/dt/progress/duration/frame/global_time/global_frame/fps/enter_progress/exit_progress`, `props`, `state`, `audio` | Single-property motion, counters, opacity, transforms |
| `onFrame` string or `file:` | Every active frame, pre-baked | Same frame scope, mutable `state` | Multi-property, springs, accumulators, audio |

Constraints:

- `={{ }}` allowed only on `content`, `style.<prop>`, `attrs.<prop>` — exactly
  one level deep. Never nest (`attrs.config.val`) or mix
  (`translateX(={{x}}px)`). Move those to `onFrame`.
- **NEVER write `transition` or `animation` CSS properties — omit the keys
  entirely, not even `"none"`.** Any value warns; the engine silently ignores
  them — motion authored that way never renders. Grow effects use the skill's
  scaleInX recipe (`animationIn: {preset: scaleInX, ...}` + `transformOrigin`
  inside `style`, staggered via `delay`); progress-driven growth uses reactive
  `transform: ={{ scaleX(...) }}`. Likewise omit `pointerEvents`/`cursor`:
  video has no pointer. See `references/templates.md`.
- Whole-string `{{ }}` preserves JSON type (numbers stay numbers);
  embedded `{{ }}` produces a string. Whole-string `{{ }}` in `children`
  splices: `()` drops, Map inserts, Array splices inline.
- `onFrame` must return `#{content,style,attrs}`, a plain String (= content),
  or `()` (no-op). Any other key is a bake error.
- `onFrame`/`={{ }}` are banned on `tr/th/td/thead/tbody/tfoot/caption/colgroup/col`.
  Put dynamics on the `<table>` or on inner `<span>`/`<div>` instead.
- Escape literals: `\{{` renders `{{`, `\={{` renders `={{`.
  Unparseable braces fall back to literal with a warning; parseable-but-wrong
  fails fast — fix the expression.

### 5. Validate before declaring success

Never hand back unvalidated JSON. Run at minimum:

```bash
j2v validate project.json
j2v frame project.json -t 2.0s -o preview.png
```

Use `j2v strip project.json -n 8 -c 4 -o film.png` for motion,
`j2v duration project.json` for timeline, `j2v bundle project.json -o out.json`
for distribution. Fix every error using the catalogs in the references —
especially `template-missing-prop`, `template-prop-type`,
`template-unknown-slot`, `template-script-limit`, `template-recursion-limit`,
`template-node-limit`, and bake errors.

## Rhai gotchas checklist

Apply these on every expression. Details in `references/rhai-language.md`:

- **IDs, scenes, and styles (engine-verified):**
  - Fragment-loop ids must embed loop vars (`bar_fill_{{ idx }}`).
  - Scenes use `nodes: [...]` — never `root`. `version` is `"1.0"` (string).
    Every scene needs a unique string `id`.
  - `transformOrigin` lives INSIDE `style` (it is not a node attribute).
  - Omit web-only keys entirely (`transition`/`animation` in any value,
    `pointerEvents`, `cursor`): unknown style keys only warn or no-op.
  - `fontWeight` is a number (`400`–`900`) or
    `normal|bold|bolder|lighter` — never `"600"`.
  - No CSS `transition`/`animation` properties — motion only via presets,
    `={{ }}`, `onFrame`. Ship zero-warning `j2v validate` output only.

- Double quotes `"..."` or backticks for strings. Single quotes `'x'` are a
  single `char` — `'active'` is a compile error.
- `if` conditions must be `bool`. Never test `if row.score` or
  `if row.highlight`. Use `if row.score > 0` or `if get(row, "highlight", false)`.
- Integers stay integers: `10 / 4 == 2`. Write `10.0 / 4.0` for floats.
  J2V stdlib coerces automatically; your own helpers must coerce with
  `type_of()` + `to_float()`.
- Loop parens (parse-error trap): `for bar in bars` and `for i in 0..n` take
  NO parens — `for (bar in bars)` fails with `Expecting ',' after the
  iteration variable`. Parens are ONLY for the two-variable form
  `for (bar, idx) in bars`. Copy this canonical data-loop shape:
  `for b in items { ... }` then `for (it, idx) in items { ... }`.
- No `props` inside helper `fn` bodies — thread values through params into
  `fragment(name, #{...})` vars. `props` exists only in `{{ }}` expressions.
- Backtick interpolation `` `scale(${x}px)` `` is Rhai-internal. Do not confuse
  with `{{ }}` / `={{ }}`.
- `${var}` inside backticks collides with project `"variables"` substitution.
  Rename locals or write `` `${var + ""}` ``.
- Prefer `get(obj, "key", default)` over `obj.key` for optional JSON fields.
- Keep loops bounded (`for x in arr`, `0..n`), arrays ≤ 4096, maps ≤ 1024 keys,
  strings ≤ 64KB, ops under limits (50k expand, 10k/frame). No `eval`.
- `for (item, idx) in arr` gives index; bare vars from `props` shadow outer scope.

## Performance rule

Prefer paint-only `transform` and `opacity` over layout-affecting `width`,
`height`, `fontSize`, `content`, margins, or flex props. Paint-only reuses
cached layout; layout-affecting forces re-layout every frame. Scale bars with
`scaleX` + `transformOrigin`, never by animating `width`.

## Output contract

- Hand back complete files: `templates/<tag>.json`, optional `*.rhai` /
  `hooks/*.rhai`, and a `project.json` that references them.
- Every `project.json` must include `version`, `meta {width,height,fps}`,
  `scenes[]`, and `templates{}` registration when custom tags are used.
- State which validation you ran and the result. If you could not run `j2v`,
  say so explicitly and list the unchecked risks.
