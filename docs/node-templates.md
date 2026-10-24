# Node Templates & Rhai Plugins (overview)

Reusable UI components (`<ui-card>`, `<leaderboard>`, `<spring-counter>`)
authored as **JSON + Rhai** — no Rust recompilation. The full guides now
live in [`docs/plugins/`](plugins/README.md):

- [Templates](plugins/templates.md) — authoring reusable components:
  props, slots, fragments, discovery, namespacing, scope chaining.
- [Rhai scripts](plugins/rhai-scripts.md) — engine, stdlib reference,
  sandbox limits, `.rhai` files vs inline scripts, quoting/typing rules.
- [Frame dynamics](plugins/frame-dynamics.md) — `={{ }}`,
  `onFrame` (inline or from `.rhai` files), pre-baking, per-frame scope,
  persistent state, audio reactivity.
- [How-to guides](plugins/how-to.md) — nine one-scene worked examples.

## 30-second example

`templates/ui-card.json` declares `props` (`title` required, `accent`
with a default) and a `root` tree with `<slot name="body">`. Scenes use
it as a custom tag:

```json
{ "tag": "ui-card", "id": "revenue",
  "attrs": { "title": "MRR", "accent": "#10b981" },
  "children": [{ "slot": "body", "tag": "counter", "...": "..." }] }
```

Frame-time behavior needs no recompilation either:

```json
{ "tag": "span",
  "content": "={{ format_currency(lerp(0, props.target, ease_out_cubic(progress)), \"$\", 0) }}" }
```

Scripts are compiled at load, pre-baked per active frame after timeline
resolution, and never executed in the render loop. See the
[plugins guides](plugins/README.md) for everything else.
