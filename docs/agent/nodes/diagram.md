# Diagrams & Flowcharts (`diagram`, `flow`) — Cheatsheet

For architecture topologies, pipelines, and state machines, **prefer `<diagram>` (or alias `<flow>`) over hand-calculated `<svg>` boxes**. Declare `nodes`, `edges`, and word-synced `steps` — Rust computes the layered layout, animations, and `#arch:node` / `#arch:from->to` sub-targets automatically.

## Minimal

```json
{
  "tag": "diagram",
  "id": "arch",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "style": { "width": "100%", "height": "520px" },
  "attrs": {
    "direction": "LR",
    "edgeStyle": "curved",
    "theme": "card",
    "nodes": [
      { "id": "client", "label": "Client App", "sublabel": "HTTPS", "icon": "lucide:smartphone", "color": "#2563EB" },
      { "id": "api", "label": "API Gateway", "sublabel": "Auth + Rate Limit", "icon": "lucide:server", "color": "#F97316" },
      { "id": "db", "label": "Postgres", "sublabel": "Primary Store", "icon": "lucide:database", "color": "#10B981" }
    ],
    "edges": [
      { "from": "client", "to": "api", "label": "REST" },
      { "from": "api", "to": "db", "label": "SQL", "dashed": false }
    ],
    "steps": [
      { "at": "vo@word:client", "reveal": ["client"] },
      { "at": "vo@word:gateway", "reveal": ["client->api", "api"] },
      { "at": "vo@word:database", "reveal": ["api->db", "db"], "highlight": ["db"] }
    ]
  }
}
```

## Options

| Attr | Values | Default | Notes |
|---|---|---|---|
| `direction` | `"LR"` \| `"TB"` | `"LR"` | Rank axis (`LR` left-to-right, `TB` top-to-bottom). |
| `edgeStyle` | `"curved"` \| `"orthogonal"` \| `"straight"` | `"curved"` | Bézier curves, 90° elbows, or straight lines. |
| `theme` | `"card"` \| `"minimal"` \| `"pill"` | `"card"` | Node box styling (`pill` uses full capsule ends). |
| `nodeGap` / `layerGap` | `number` (px) | `48` / `96` | Spacing within a rank / between ranks. |
| `nodes[*]` | `{ id, label, sublabel?, icon?, color? }` | **required** | Boxes auto-measure `[140..280]px` × `64..88px` and scale down uniformly to fit. |
| `edges[*]` | `{ from, to, label?, dashed?, color? }` | `[]` | Cycles and back-edges are handled cleanly without infinite loops. |
| `steps[*]` | `{ at, reveal?, highlight? }` | `[]` | `at` supports `vo@word:`, `1.0s`, etc. Omit `steps` to show all at `0s`. |

## Presenter Targeting (`#id:node` & `#id:from->to`)

- **Sub-node**: `"#arch:api"` resolves to the `"api"` node rect in scene space (`circle`, `box`, `point`).
- **Directed edge**: `"#arch:api->db"` resolves to the `"api->db"` edge bounds (`trace`, `point`).
*(Note: `<callout>` and `<cursor>` currently anchor to the whole `#arch` container rect.)*

```json
{
  "tag": "presenter",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "attrs": {
    "tool": "pencil",
    "actions": [
      { "at": "vo@word:gateway + 0.5s", "do": "circle", "target": "#arch:api", "padding": 10 },
      { "at": "vo@word:database + 0.5s", "do": "trace", "target": "#arch:api->db", "ink": "highlight", "tool": "highlighter" }
    ]
  }
}
```

## Do / Don't

- DO keep diagrams to **3–15 nodes** with concise 1–3 word `label`s and short `sublabel`s so boxes stay readable without heavy scaling.
- DO set `"duration": "until:vo@end + 0.5s"` so the diagram stays visible through the narration tail.
- DO space `steps[*].at` anchors **~3–5 words apart** (nodes animate in `0.35s`, edges sweep in `0.45s`), and wait ~0.5s after a step reveals a node before pointing `<presenter>` at `#arch:node`.
- DO use `"direction": "TB"` inside narrow vertical columns or `9:16` scenes, and `"LR"` for wide `16:9` stages.
- DON'T hand-code SVG `<rect>`/`<path>` boxes and arrow coordinates for node-edge graphs when `<diagram>` / `<flow>` fits the topology.
