# Reusable Node Templates

Templates let scene authors use custom tags (`<ui-card>`,
`<device-mockup>`, `<leaderboard>`) built from existing primitives
(`div`, `text`, `image`, animations). No Rust recompilation: templates
are JSON files (plus optional Rhai scripts) loaded at project start.

## 1. Discovery — how a custom tag resolves

When a project loads, custom tags resolve in this order (highest first):

1. **Explicit `"templates"` map** in `project.json` (paths relative to
   the project file; `..` escapes are rejected):
   ```json
   "templates": {
     "ui-card": "components/ui-card.json",
     "leaderboard": { "src": "components/leaderboard.json", "script": "components/leaderboard.rhai" }
   }
   ```
2. **`<project_dir>/templates/<tag>.json`** (auto-discovered; a sibling
   `<tag>.rhai` or `<tag>/template.json` + `script.rhai` layout also works).
3. **`<j2v_binary_dir>/templates/<tag>.json`** (standard library shipped
   with the binary).

A companion Rhai script loads from the `"script"` field when declared,
otherwise from a sibling `<stem>.rhai` file when present. See
[rhai-scripts.md](rhai-scripts.md#template-scripts) for what those scripts
can do.

## 2. Template file schema

```json
{
  "name": "ui-card",
  "description": "Glassmorphic metric card with header and body slots.",
  "props": {
    "title": { "type": "string", "required": true },
    "subtitle": { "type": "string", "default": "" },
    "accent": { "type": "color", "default": "#38bdf8" },
    "elevated": { "type": "bool", "default": true },
    "padding": { "type": "string", "default": "28px" }
  },
  "script": "ui-card.rhai",
  "inlineScript": "fn badge_bg(c) { ... }",
  "root": { "tag": "div", "...": "..." },
  "fragments": { "row_item": { "tag": "div", "...": "..." } }
}
```

- `name` defaults to the file stem; `description` is documentation-only.
- `props` types: `string`, `number`, `bool`, `color`, `array`, `object`.
  Missing required props are hard errors; type mismatches are hard errors
  (except values still holding `{{ }}` — those validate after chained
  scope resolution); unknown props warn with a "did you mean" hint;
  declared defaults are injected automatically.
- `root` is the component's node tree (`{{ }}` and `<slot>` allowed).
- `fragments` are named reusable sub-trees instantiated from Rhai via
  `fragment("row_item", #{ row: row, idx: idx })`.

## 3. Calling a template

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

- Parameters go in `attrs` (or the `props` alias; both merge, `props`
  wins on conflicts, `slot` excluded).
- Caller `id` / `start` / `duration` / `end` / `triggerBy` apply to the
  expanded root. The root id **is** the instance identity (never
  namespaced).
- Caller `style` merges over the template base; caller `animationIn` /
  `animationOut` override, `animations` concatenate.
- Caller `attrs` also merge into root attrs so `props.*` remain available
  to frame scripts at bake time; caller `onFrame` replaces the root's,
  caller `frameExprs` merge (caller wins).

## 4. Slots

Template side:

```json
{ "tag": "slot", "attrs": { "name": "header" } }
{ "tag": "slot" }
```

- `{ "tag": "slot" }` is the default slot; named slots use `"name"` (or
  `"attrs.name"` / `"attrs.slot"`).
- `children` on a `<slot>` node are **fallback content**, rendered only
  when the caller provides nothing for that slot.
- Placeholders splice in place — no wrapper node is created.

Caller side — any child can target a slot:

```json
{ "slot": "header", "tag": "img", "attrs": { "src": "trend.svg" } }
{ "tag": "slot", "name": "header", "children": [ ... ] }
```

Children without a `slot` go to `"default"` (or `"body"` when the template
only declares a `body` slot). Unknown slot names warn with a suggestion
and fall back to the default/body slot. A `slot` designation on a child
whose parent is **not** a template instance warns (`Slot ... has no
effect`) — as do top-level `slot` designations.

## 5. Data-driven generation (Rhai loops, not `$for`)

There is no `$for`/`$if` DSL. Inside any `"children": [...]` array, a
`"{{ expr }}"` element is spliced by result:

- `()` (e.g. a false `if`) — dropped,
- a node map — inserted,
- an array of node maps — spliced in place.

Combined with `fragment()` this covers loops, filtering, and running
counters:

```json
"inlineScript": "fn render_rows(rows, stagger) { let out = []; let rank = 0; for (row, idx) in rows { if get(row, \"score\", 0) > 0 { rank += 1; out.push(fragment(\"row_item\", #{ row: row, idx: idx, rank: rank, delay: `${idx * stagger}s` })); } } out }",
"children": ["{{ render_rows(props.rows, props.stagger) }}"]
```

Inside `fragment()` calls the fragment JSON interpolates with the template
scope **plus** the passed vars (`row`, `idx`, ...). Nested custom-tag
subtrees inside fragments are deferred to the nested template's own
expansion (own scope). Optional data fields use `get(obj, key, default)`
— a missing key yields `()` which would otherwise trip `if`.

## 6. ID namespacing

Internal template ids are prefixed with the instance id (`"header_row"`
inside `<ui-card id="revenue">` becomes `"revenue__header_row"`), and
relative timeline references are rewritten (`"header_row@end + 0.2s"` →
`"revenue__header_row@end + 0.2s"`; `until:` targets too). Multiple
instances never collide in the DAG resolver, and staggered/sequenced
internal timelines keep working per instance. Nodes injected via `<slot>`
keep their caller-given ids, so scene-level references to slotted
children keep working.

## 7. Scope chaining (nested templates)

When a template instance appears inside another template (or fragment),
the caller's params resolve against a **chained scope**: the parent scope
underneath the instance's own props (own props win). So an inner call
like `{"tag": "badge", "attrs": {"text": "{{ outer_var }}"}}` sees
`outer_var` from where it was written, while `{{ props.x }}` always means
the innermost template's props. Type checks skip values still holding
`{{ }}` (they validate after chained resolution).

## 8. Validation and bundling

- `j2v validate` checks template *usage* (unknown tags with suggestions,
  missing required props, type mismatches, unknown props/slots, dead slot
  routings, Rhai syntax with file/line info) and then validates the
  **expanded** tree, so custom tags never leak into core validation.
- `j2v bundle` inlines `$ref`s **and** expands templates into a single
  self-contained primitive project file (`onFrame`/`frameExprs` preserved
  so dynamics survive re-baking).
- All CLI commands (`render`, `frame`, `strip`, `duration`, `inspect`)
  load, expand, resolve, and pre-bake automatically.
