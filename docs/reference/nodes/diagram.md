# `diagram` & `flow` Node Reference

Declarative architecture diagrams and flowcharts in J2V. Instead of calculating manual `<svg>` node boxes and Bezier path coordinates, declare graph topology (`nodes`, `edges`, and optional progressive `steps`), and the engine computes a deterministic layered layout, renders it in Skia, and exposes every sub-node and edge to `<presenter>`, `<cursor>`, and `<callout>` target selectors.

- **Canonical tag**: `"diagram"`
- **Alias tag**: `"flow"` (identical parser, layout, renderer, timeline resolver, and validator)

---

## 1. Minimal Example

```json
{
  "tag": "diagram",
  "id": "arch",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "style": {
    "width": "100%",
    "height": "540px"
  },
  "attrs": {
    "direction": "LR",
    "nodeGap": 48,
    "layerGap": 96,
    "edgeStyle": "curved",
    "theme": "card",
    "nodes": [
      { "id": "client", "label": "Client App", "sublabel": "HTTPS", "icon": "lucide:smartphone", "color": "#2563EB" },
      { "id": "api", "label": "API Gateway", "icon": "lucide:server" },
      { "id": "db", "label": "Postgres", "icon": "lucide:database", "color": "#10B981" }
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

---

## 2. Top-Level Attributes (`attrs`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `nodes` | `array` | *(required)* | Non-empty array of node objects (§3). Duplicate `id`s are deduplicated at render time and flagged as errors by `j2v validate`. |
| `edges` | `array` | `[]` | Directed edges connecting nodes (§4). Edges referencing undeclared `from`/`to` IDs are ignored at layout time and flagged by `j2v validate`. |
| `steps` | `array` | `[]` | Progressive reveal and highlight beats synced to timeline expressions (§5). |
| `direction` | `string` | `"LR"` | Rank progression axis: `"LR"` (left-to-right, also `"horizontal"`) or `"TB"` (top-to-bottom, also `"TD"`, `"vertical"`). Case-insensitive. |
| `nodeGap` | `number` \| `string` | `48` | Spacing in pixels between sibling nodes within the same rank (clamped to `>= 4`). |
| `layerGap` | `number` \| `string` | `96` | Spacing in pixels between consecutive ranks/layers (clamped to `>= 8`). |
| `edgeStyle` | `string` | `"curved"` | Edge routing geometry: `"curved"` (cubic Bézier), `"orthogonal"` (90° Manhattan elbow, aliases `"ortho"`, `"elbow"`), or `"straight"` (linear segment, alias `"line"`). |
| `theme` | `string` | `"card"` | Visual surface preset for node boxes: `"card"` (slate rounded panel + colored border), `"minimal"` (subtle translucent fill + hairline border), or `"pill"` (capsule ends + tinted accent fill). |

---

## 3. Node Schema (`attrs.nodes[*]`)

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `id` | `string` | **Yes** | Unique node identifier within this diagram (used in `edges`, `steps`, and `#diagramId:nodeId` sub-target selectors). |
| `label` | `string` | Recommended | Primary node title. Falls back to `id` if omitted (validator emits a warning). |
| `sublabel` | `string` | No | Secondary muted caption rendered beneath `label` (e.g. `"HTTPS"`, `"p99 < 2ms"`). |
| `icon` | `string` | No | Icon name from `j2v-icons` (e.g. `"lucide:server"`, `"tabler:cpu"`, or bare `"database"` defaulting to `lucide`). |
| `color` | `string` | `"#3B82F6"` | Accent hex or CSS color string for the node border, icon, pill tint, and highlight ring. |

---

## 4. Edge Schema (`attrs.edges[*]`)

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `from` | `string` | **Yes** | Source node `id` declared in `attrs.nodes`. |
| `to` | `string` | **Yes** | Target node `id` declared in `attrs.nodes`. |
| `label` | `string` | No | Optional badge pill rendered at the edge midpoint (e.g. `"REST"`, `"gRPC"`, `"Retry"`). |
| `dashed` | `boolean` | `false` | Draws the edge stroke with a dashed pattern (`8px` dash / `6px` gap scaled with layout). |
| `color` | `string` | `"#94A3B8"` | Custom stroke, arrowhead, and label border color. |

---

## 5. Progressive Steps & Animation (`attrs.steps[*]`)

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `at` | `string` \| `number` | **Yes** | Timeline expression (`"0.5s"`, `"45f"`, `"vo@word:gateway"`, `"intro@end + 0.2s"`). Resolved in `j2v-timeline` into `resolved_attr_times` (`steps.{i}.at`) in scene-relative seconds; bare numbers and absolute units are node-local. |
| `reveal` | `string[]` | `[]` | Node IDs (`"api"`) and/or edge keys (`"client->api"`) to reveal at this timestamp. Leading `#` and whitespace around `->` are normalized. |
| `highlight` | `string[]` | `[]` | Node IDs and/or edge keys (`"api->db"`) to emphasize while this step is active (`local_time >= step.at`). |

### Step Timing & Entrance Rules

1. **Immediate visibility by default**: When `steps` is omitted, empty, or contains no non-empty `reveal` lists, all nodes and edges render immediately at `local_time = 0` at full opacity (`1.0`).
2. **Gated reveals**: Whenever at least one step defines a non-empty `reveal` array, each node and edge remains hidden until the earliest `step.at` that lists it.
3. **Node entrance (`0.35s`)**: Over `0.35s` from its reveal timestamp, a node animates with `easeOutCubic` from `scale: 0.88` to `1.0` and `opacity: 0.0` to `1.0` around its box center.
4. **Edge entrance (`0.45s`)**: Over `0.45s` from its reveal timestamp, an edge sweeps along its routed polyline via `StrokePath::paint_prefix` (`easeOutCubic`), fades in its arrowhead during the final 35% of the sweep, and fades in its midpoint label pill.
5. **Active highlights**: At `local_time`, the latest step with `step.at <= local_time` sets the active `highlight` set (accent outer glow ring + thicker border on nodes; `#3B82F6` / thicker stroke on edges).

---

## 6. Deterministic Layered Layout Algorithm

`compute_diagram_layout(attrs, rect, font_registry)` is a pure function memoized per render thread so both `render_diagram_node` and `target.rs` compute identical coordinates:

1. **HarfBuzz box measurement**: Each node measures its `label` (`18px` SemiBold) and optional `sublabel` (`13px` Regular) plus icon slot (`38px` if `icon` is set). Node widths clamp to `[140px, 280px]`, and heights range over `64–88px` depending on sublabel presence and wrapping.
2. **Cycle breaking**: Depth-first traversal identifies back-edges and reverses them *for ranking only*, preventing infinite loops on cyclic state machines or feedback topologies while preserving original edge direction at render time.
3. **Topological ranking**: Longest-path layering over the acyclic rank graph places sources on rank `0` and downstream dependents on monotonically increasing ranks.
4. **Crossing minimization**: Two forward/backward barycenter sweeps reorder nodes within each rank to reduce edge crossings deterministically.
5. **Rank centering & uniform fit**: Each rank is centered along the cross-axis. If the raw graph exceeds the container `rect`, the entire diagram scales down uniformly (`scale <= 1.0`) and centers inside `rect` with zero box overlap.
6. **Back-edge routing**: Forward edges attach side-to-side (`LR`) or bottom-to-top (`TB`); cyclic back-edges route cleanly beneath boxes (`LR`) or to the right (`TB`) so strokes do not cut through intermediate nodes.

**Intrinsic size**: When `style.width` or `style.height` is omitted, Taffy assigns `<diagram>` / `<flow>` a default intrinsic size of `800×480`.

---

## 7. Sub-Target Integration (`#id:node` and `#id:from->to`)

`target::resolve_target_rect` (`crates/j2v-render/src/target.rs`) resolves sub-elements inside any `<diagram>` or `<flow>` node for `<presenter>` (note: `<callout>` and `<cursor>` currently resolve whole-node `#id` rects and fall back to the diagram container bounds):

| Selector | Variant | Resolves To |
| :--- | :--- | :--- |
| `#arch:api` | `SubTarget::DiagramNode("api")` | Scene-absolute bounding rect of node `"api"` (`layout.node_rects["api"]` + diagram origin). |
| `#arch:api->db` | `SubTarget::DiagramEdge("api", "db")` | Scene-absolute bounding rect of the routed `"api->db"` edge polyline. |

Example `<presenter>` integration:

```json
{
  "tag": "presenter",
  "start": "0s",
  "duration": "until:vo@end + 0.5s",
  "attrs": {
    "tool": "pencil",
    "color": "#F97316",
    "actions": [
      { "at": "vo@word:gateway", "do": "circle", "target": "#arch:api", "padding": 10 },
      { "at": "vo@word:database", "do": "trace", "target": "#arch:api->db", "ink": "highlight", "tool": "highlighter" },
      { "at": "vo@word:thanks", "do": "rest" }
    ]
  }
}
```

---

## 8. Validation Rules (`j2v validate`)

| Condition | Severity | Pointer Path |
| :--- | :--- | :--- |
| `attrs.nodes` missing or empty | Error | `.../attrs/nodes` |
| Node `id` missing, empty, or duplicated | Error | `.../attrs/nodes/{i}/id` |
| Node `label` missing or empty | Warning | `.../attrs/nodes/{i}/label` |
| Node `icon` not found in `j2v-icons` | Warning | `.../attrs/nodes/{i}/icon` |
| Edge `from` or `to` missing or unknown node `id` | Error | `.../attrs/edges/{i}/from` or `to` |
| Unknown `direction`, `edgeStyle`, or `theme` | Warning | `.../attrs/{direction\|edgeStyle\|theme}` |
| Step `reveal` / `highlight` references unknown node or edge | Warning | `.../attrs/steps/{i}/{reveal\|highlight}/{j}` |
| Step `at` contains invalid node ref or `@word:` on non-narrator | Error | `.../attrs/steps/{i}/at` |
