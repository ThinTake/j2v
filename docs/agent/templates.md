# J2V Templates Reference (Embedded)

## Discovery (priority order)

1. `project.json` → `"templates": { "<tag>": "path.json" | {"src": "...", "script": "..."} }`
   Paths relative to project file. No `..` escapes, no absolute paths.
2. Auto-discovery: `<project>/templates/<tag>.json` (+ optional sibling
   `<tag>.rhai`) or `<project>/templates/<tag>/template.json`
   (+ `script.rhai`). Lexicographically sorted; explicit wins.
3. Binary-adjacent `templates/` stdlib. Use explicit registration for portability.

Companion script: explicit `"script"` field wins, else sibling `<stem>.rhai`
auto-loads. Both compile with `inlineScript` (concatenated) into template AST
of pure `fn`s. Top-level statements ignored.

## Definition schema

```json
{
  "name": "leaderboard",
  "description": "...",
  "category": "layout",
  "props": {
    "title": { "type": "string", "required": true },
    "accent": { "type": "color", "default": "#38bdf8" },
    "count": { "type": "number", "default": 0 },
    "flag": { "type": "bool", "default": true },
    "rows": { "type": "array" },
    "cfg": { "type": "object" }
  },
  "script": "leaderboard.rhai",
  "inlineScript": "fn f(x) { x }",
  "root": { "tag": "div", "id": "board", "children": [] },
  "fragments": { "row_item": { "tag": "div" } }
}
```

- `name` defaults to file stem. `description` documents slots.
- `category` (optional for your own templates, defaults `general`):
  `devices` = device mockup with a screen slot, `layout` = grid/flex
  primitive, `scenes` = full-viewport narrative scene shell, `general` = anything else. Drives `--category` filtering.
- `props` values: full `{type, required, default}` or shorthand `"string"`.
  Types: `string|number|bool|boolean|color|array|object|map`.
  `required:true` + `default` together → `InvalidDefinition`.
  Missing required → `template-missing-prop` with RFC6902 path.
  Wrong JSON type → `template-prop-type` (deferred if value holds `{{ }}`).
  Undeclared prop → `template-unknown-prop` warning + did-you-mean.
- `root` required, must be primitive tag. Never a custom tag.
- `fragments` map of reusable subtrees callable via `fragment()`.

## Invocation and overrides

```json
{ "tag": "ui-card", "id": "rev", "start": "0.2s", "duration": "4s",
  "style": { "width": "640px" },
  "animationIn": { "preset": "fadeInUp", "duration": "0.6s" },
  "attrs": { "title": "MRR" }, "children": [{ "slot": "body", "tag": "text", "content": "hi" }] }
```

- `attrs` + `props` alias merged (`props` wins). `slot` excluded.
- `id`: caller replaces root id (instance identity, never namespaced).
  No id → `_tpl_<n>`.
- `start/end/duration/triggerBy`: replace. `style`: deep merge (caller wins).
  `animationIn/Out`: replace. `animations`: concat (root then caller).
  `attrs`: merge. `onFrame`: replace. `frameExprs`: merge (caller wins).
- Params reach frame scope as `props.*` plus flat identifiers.

## Load-time scope (`{{ }}`)

- `props` Map + flat identifiers (valid ident, non-keyword) + spec defaults.
- Parent template scope chains underneath (inner wins). `props.x` is always
  immediate template; bare names may resolve outward.
- Helper `fn`s merged. `fragment(name,vars)` available via TLS stack.
- Whole-string → typed JSON; embedded → string. `children` whole-string:
  `()` drop, Map insert, Array splice. Escapes `\{{`, `\={{`.
  Unparseable → literal + `template-literal-braces` warning; parseable-but-bad
  → `Expression` error.

## Slots

Template: `{ "tag": "slot", "attrs": {"name": "body"} }` or bare
`{"tag":"slot"}` (= `default`). Children inside `'slot'` are fallback (render
only when caller supplies nothing). Slots splice inline, no wrapper.

Caller: per-node `"slot":"header"` or grouping
`{"tag":"slot","name":"header","children":[...]}` (unwrapped).
Unlabelled → `default`; if no `default` but `body` exists → `body`.
Unknown → `template-unknown-slot` warning + lenient fallback. Top-level `slot`
→ `Slot has no effect` warning.

## Fragments and data loops (no $for/$if)

```json
{ "root": { "tag": "div", "children": ["{{ render_rows(props.rows, 0.12) }}"] },
  "fragments": { "row_item": {
    "tag": "div", "id": "row_{{ idx }}",
    "animationIn": { "preset": "slideInLeft", "duration": "0.5s", "delay": "{{ delay }}" },
    "style": { "backgroundColor": "{{ if idx == 0 { \"#1e293b\" } else { \"#0f172a\" } }}" },
    "children": [
      { "tag": "span", "content": "#{{ rank }} {{ row.name }}" },
      { "tag": "span", "content": "{{ format_compact(row.score, 1) }}" } ] } } }
```

Rules: `fragment()` merges `vars` over `props`. Use `get(row,"score",0)`.
Nested custom tags inside fragments defer expansion with isolated scope.
Keep arrays bounded (pagination/`take`) — 10k node cap.
**No `props` inside helper `fn` bodies.** Rhai functions do not capture the
calling scope — `props`, loop vars, and `fragment()` exist only in
`{{ }}` expressions, not inside `fn` definitions. Thread every value through
function params and into the fragment vars map:
`fn render(bars, accent, stagger) { ... fragment("row", #{ accent: accent, ... }) }`.
Referencing `props` inside an `fn` fails with `Variable not found: props`.
**Fragment-loop ID rule (critical):** namespacing prefixes ids once per
template *instance*, NOT once per `fragment()` call. Every `id` inside a
fragment instantiated in a loop MUST embed a loop-unique variable
(`"id": "bar_track_{{ idx }}"`) — static inner ids duplicate across rows.
Data-proportional bars: compute the max in `inlineScript`, pass it as a
fragment var (`maxV`), and scale fills with
`"width": "{{ `${round(remap(value, 0, maxV, 4, 100), 1)}%` }}"`.

## ID namespacing and DAG safety

- Internal ids → `<instance>__<id>` (`badge` in `rev` → `rev__badge`).
- Root id never prefixed. Old root refs rewritten to instance id.
- Relative timeline refs rewritten longest-first (`badge@end` →
  `rev__badge@end`, `until:footer@start` scoped). Write short refs; engine fixes.
- Slotted caller children keep caller ids (anchorable from scene timeline).

## Nesting and limits

`dashboard → metric-card → stat-badge` allowed; scope chains, inner wins.
Limits: `MAX_TEMPLATE_DEPTH 16` (cycle `A->B->A` → `RecursionLimit`),
`MAX_EXPANDED_NODES 10000` (→ `NodeLimit`). Sandbox: 50k ops expand,
call 32, expr 128/64, string 64KB, array 4096, map 1024.

## Bundled template catalog — use these FIRST (never hand-build)

Before building any device frame, bento grid, or row/column layout from
primitive `div`s, call `list_templates` (MCP) or `j2v templates list` (CLI) —
a bundled template almost certainly exists. Then `get_template <tag>`
(`j2v templates show <tag>`) for the exact props, slots, and snippet.

Templates are grouped by `category` (each with a description in list output).
Filter while browsing: `list_templates { "category": "devices" }` /
`j2v templates list --category devices`.

| Need | Use | Why |
| :--- | :--- | :--- |
| Phone frame | `<iphone>` / `<android>` (`devices`) | Titanium bezel / punch-hole camera, status bar, `screen` slot |
| Laptop / desktop on stage | `<laptop>` / `<desktop>` / `<computer>` (`devices`) | Lid + hinge + chassis, monitor + stand, tower; `screen` slot |
| Tablet / web window | `<tablet>` / `<browser>` (`devices`) | Slim bezels, traffic lights + URL bar, viewport slot |
| Dashboard / stat grid | `<bento-grid>` + `<bento-card>` (`layout`) | `repeat(columns, 1fr)` grid, `span N` feature cells |
| Data-driven card grid | `<bento-cards items={...}>` (`layout`) | Array-driven via `cells()`/`fragment()` — no `$for` needed |
| Vertical stack / row | `<stack>` / `<cluster>` (`layout`) | Flex column / wrapping flex row, gap + alignment props |

### Narrative Scene Shells (`category: "scenes"`)

Use `list_templates { "category": "scenes" }` / `j2v templates list --category scenes`. Every scene shell sets `width: "100%"`, `height: "100%"`, `boxSizing: "border-box"`, safe-zone `72px 112px` padding, props (`kicker`, `title`, `accent`), and named slots (`copy`, `visual`, `footer`).

| Template | Layout & Components | Slots | Key Props |
| :--- | :--- | :--- | :--- |
| `<scene-split-explainer>` | 40% narrative column + framed 60% visual stage | `copy`, `visual`, `footer` | `kicker`, `title`, `lead`, `bullets`, `footerText`, `footerIcon`, `visualLabel`, `visualBadge`, `accent` |
| `<scene-metric-monument>` | Framed hero `<counter>` + delta pill + proof strip | `copy`, `visual`, `footer` | `kicker`, `title`, `from`, `value`, `decimals`, `prefix`, `suffix`, `delta`, `sublabel`, `proof`, `proofTag`, `accent` |
| `<scene-code-walkthrough>` | `<rich-code>` + pinned `<terminal>` + presenter hook | `copy`, `visual`, `footer`, `presenter` | `kicker`, `title`, `badge`, `takeaway`, `language`, `code`, `codeTitle`, `terminalTitle`, `commands`, `accent` |
| `<scene-comparison-cards>` | 2- or 3-column comparative cards + verdict bar | `copy`, `visual`, `footer` | `kicker`, `title`, `subtitle`, `verdict`, `columns`, `cards` (`{badge,icon,title,subtitle,metric,metricLabel,points,highlight,accent}`), `accent` |
| `<scene-news-chyron>` | Full-bleed `<camera>` photo + legibility scrim + 2-tier chyron | `copy`, `visual`, `footer` | `kicker`, `title`, `subheadline`, `dateline`, `src`, `credit`, `zoom`, `accent` |
| `<scene-quote-proof>` | Editorial pull-quote + monogram attribution + framed proof panel | `copy`, `visual`, `footer` | `kicker`, `title`, `attribution`, `role`, `initials`, `visualTitle`, `visualBadge`, `accent` |

- `devices`: realistic device mockups with a customizable screen slot. Put
  your app UI in the `screen` slot — never recreate bezels, notches, or
  traffic lights from `div`s. Example: any `promo-launch` product shot.
- `layout`: composable layout primitives (`bento-grid`, `bento-card`,
  `bento-cards`, `stack`, `cluster`). They expand to plain `div` grid/flex
  primitives — no new render node. Examples: `examples/bento-grid-demo.json`,
  `examples/bento-cards-demo.json`.
- `general`: fallback for project/user templates that declare no `category`.
  Bundled templates always declare one explicitly.
- `j2v templates list [--category <name>]` / `search` / MCP `list_templates`
  (supports `category`) show props and slots grouped by category.

## Validate and bundle

- Zero-warning gate: ship only output where `j2v validate` reports valid with
  no warnings. Warnings are deferred failures — `transition` (unrecognized,
  silently ignored) and `root`-on-scene (content silently dropped) both
  "validate" and then mis-render.
- **Scenes vs templates:** scene content lives ONLY in `"nodes": [...]`.
  There is no `root` key on scenes — it is ignored, producing an empty scene
  with just a warning. `root` exists only inside template definitions.
  `"version"` is always the string `"1.0"`, never a number (frame/strip paths
  reject numeric versions even when validate passes). Every scene requires a
  unique string `"id"` (`"scenes": [{ "id": "main", ... }]`).
- **Style shapes:** `fontWeight` is a JSON number (`400`, `600`, `700`, `800`)
  or one of `"normal" | "bold" | "bolder" | "lighter"`. Numeric strings like
  `"600"` fail deserialization. There is no CSS `transition` or `animation`
  shorthand in J2V — all motion comes from `animationIn`/`animationOut`,
  `animations`, `={{ }}`, or `onFrame`.
- **Grow-on-enter recipe (use instead of `transition`):** for bars, fills, or
  any element that should grow from an edge, set the final size statically and
  animate the entrance with a full node shape like this (`transformOrigin`
  lives INSIDE `style`, never as a sibling of it):
  ```json
  { "tag": "div", "id": "bar_fill_{{ idx }}",
    "animationIn": {"preset": "scaleInX", "duration": "0.8s",
      "delay": "{{ delay }}", "easing": "easeOutCubic"},
    "style": { "width": "{{ `${pct}%` }}",
      "transformOrigin": "left center", "backgroundColor": "#38bdf8" } }
  ```
  (For vertical grow use `scaleInY` + `"transformOrigin": "center bottom"`.)
  Entrance presets are matched case-insensitively:
  `fadeIn fadeInUp fadeInDown fadeInLeft fadeInRight slideInLeft slideInRight
  slideInUp slideInDown scaleInX scaleInY zoomIn bounceIn popIn rotateIn
  spin bounce blur typing`. For progress-driven growth instead, use a reactive
  transform: `"transform": "={{ `scaleX(${round(pct * ease_out_cubic(progress), 4)})` }}"`.
- **Omit web-only keys entirely.** J2V is a video renderer: there is no mouse,
  no CSS cascade engine, no declarative time-based animation. NEVER emit
  `transition` or `animation` keys — not even `"transition": "none"` (any
  value warns). NEVER emit `pointerEvents`, `cursor`, or other interactivity
  keys (unsupported by the native engine). When a web-CSS property has no
  documented J2V meaning, leave it out: unknown style keys can only warn or
  silently no-op, never help.

- `j2v validate project.json [--json]`: pre-expansion (required props, types,
  unknown props/slots) + post-expansion (schema, CSS, DAG). Custom tags never
  leak into core schema. Fix RFC6902 paths exactly.
- `j2v bundle project.json -o bundled.json`: inline `$ref`, expand customs to
  primitives, strip `templates`, preserve `onFrame`/`frameExprs`/`state`.
  Output renders standalone.

## Minimal project shell

```json
{ "version": "1.0", "meta": { "title": "T", "width": 1920, "height": 1080, "fps": 30, "background": "#080c14" },
  "templates": { "ui-card": "templates/ui-card.json" },
  "scenes": [{ "id": "s1", "duration": "4s", "background": "#080c14", "nodes": [] }] }
```
