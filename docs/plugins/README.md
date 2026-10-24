# J2V Node Template & Rhai Plugin System

Reusable UI components (`<ui-card>`, `<leaderboard>`, `<spring-counter>`)
authored as **JSON + Rhai** — no Rust recompilation. Templates expand to
primitive nodes at project load time; frame-time dynamics (`={{ ... }}`,
`onFrame`) are pre-baked per active frame after timeline resolution, so the
parallel Skia render loop runs with **zero scripting overhead**.

## Contents

- [**Templates**](templates.md) — authoring reusable components: props,
  slots, fragments, discovery, namespacing, scope chaining, validation.
- [**Rhai scripts**](rhai-scripts.md) — the embedded scripting engine:
  stdlib reference, sandbox limits, `.rhai` files vs inline scripts, how
  template scripts interact with templates, quoting and typing rules.
- [**Frame dynamics**](frame-dynamics.md) — `={{ }}` reactive
  expressions and `onFrame` hooks (inline or from `.rhai` files), the
  pre-bake model, per-frame scope, persistent state, audio reactivity.
- [**How-to guides**](how-to.md) — nine worked examples (one scene each).

## Quick start

1. Create `templates/ui-card.json` next to your `project.json`
   (or register it under `"templates"` in `project.json`).
2. Use it as a custom tag: `{ "tag": "ui-card", "attrs": { "title": "Hi" } }`.
3. Run `j2v validate project.json`, then `j2v frame` / `j2v render`.

See [templates.md](templates.md) for the full authoring guide.

## The two halves

| Concern | Where it runs | Cost at render time |
| ------- | ------------- | ------------------- |
| Template expansion (`{{ }}` load-time expressions, `$for`-style loops via Rhai, `<slot>` splicing, ID namespacing) | project load, once | zero |
| Frame pre-baking (`={{ }}` / `onFrame` compiled to ASTs, evaluated per active frame) | after timeline resolution, once | zero (O(1) table lookup per node per frame) |

## Conventions used across these docs

- `{{ expr }}` — load-time expression (evaluated once during expansion).
- `={{ expr }}` — frame-time expression (compiled at load, baked per
  active frame).
- `<slot name="x">` / `"slot": "x"` — placeholder slots and slot routing.
- `fragment("name", #{ ... })` — reusable JSON sub-trees from Rhai.
