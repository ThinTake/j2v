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
| `layout` | `"layered"` \| `"stack"` \| `"sequence"` \| `"waterfall"` \| `"mindmap"` \| `"radial"` | `"layered"` | Choose `"stack"` for OSI/tiers, `"sequence"` for actor lifelines, `"waterfall"` for ms timelines, `"mindmap"`/`"radial"` for trees. |
| `direction` | `"LR"` \| `"TB"` \| `"BT"` \| `"bilateral"` \| `"radial"` | `"LR"` | Rank/orientation axis. |
| `edgeStyle` | `"curved"` \| `"orthogonal"` \| `"straight"` | `"curved"` | Bézier curves, 90° elbows, or straight lines. |
| `theme` | `"card"` \| `"minimal"` \| `"pill"` | `"card"` | Node box styling (`pill` uses full capsule ends). |
| `nodeGap` / `layerGap` | `number` (px) | `48` / `96` | Spacing within a rank / between ranks (`12` default in `stack`). |
| `nodes[*]` | `{ id, label, sublabel?, badge?, icon?, color?, start?, duration? }` | **required** | `badge` is used by `stack`; `start`/`duration` drive `waterfall` bars. |
| `edges[*]` | `{ from, to, label?, dashed?, color? }` | `[]` | In `sequence`, edges draw top-to-bottom in array order (repeated pairs supported via `"from->to#1"`). |
| `groups[*]` | `{ label, nodes[], color? }` | `[]` | Left-rail brackets in `stack` mode. |
| `steps[*]` | `{ at, reveal?, highlight? }` | `[]` | `at` supports `vo@word:`, `1.0s`, etc. Omit `steps` to show all at `0s`. |

## Layout Recipes

Compact paste-ready `attrs` for each specialized layout (`"layered"` is shown above):

- **Stack (`"stack"` — OSI / architecture / layer cakes)**:
```json
"layout": "stack",
"groups": [{ "id": "transport", "label": "Transport", "color": "#a855f7" }],
"nodes": [
  { "id": "l7", "label": "L7 · Application", "sublabel": "HTTP/3, gRPC", "badge": "L7", "group": "app" },
  { "id": "l4", "label": "L4 · Transport", "sublabel": "TCP, QUIC", "badge": "L4", "group": "transport" }
],
"edges": [{ "from": "l7", "to": "l4", "label": "encapsulate" }]
```
- **Sequence (`"sequence"` — HTTP/RPC timelines & lifelines)**:
```json
"layout": "sequence",
"nodes": [{ "id": "client", "label": "Client" }, { "id": "api", "label": "API Gateway" }],
"edges": [
  { "from": "client", "to": "api", "label": "1. POST /auth" },
  { "from": "api", "to": "client", "label": "2. 200 OK", "style": "dashed" }
]
```
- **Waterfall (`"waterfall"` — request timing / Gantt bars)**:
```json
"layout": "waterfall", "unit": "ms", "totalDuration": 320,
"nodes": [
  { "id": "dns", "label": "DNS", "start": 0, "duration": 25, "color": "#38bdf8" },
  { "id": "tls", "label": "TLS 1.3", "start": 25, "duration": 70, "color": "#a855f7" }
]
```
- **Mindmap / Radial (`"mindmap"` or `"radial"` — central hub + branches)**:
```json
"layout": "mindmap", "root": "hub",
"nodes": [{ "id": "hub", "label": "Core" }, { "id": "b1", "label": "Branch A", "color": "#38bdf8" }],
"edges": [{ "from": "hub", "to": "b1" }]
```
Use `"layout": "radial"` with `root` to place children in equal 360° rings around the center.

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
