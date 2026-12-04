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
| `layout` | `string` | `"layered"` | Diagram layout family (§6): `"layered"` (Sugiyama `LR`/`TB` DAG), `"stack"` (OSI / vertical layer bars, aliases `"osi"`, `"layers"`), `"sequence"` (UML actor lifelines + chronological messages, aliases `"seq"`, `"uml"`), `"waterfall"` (calibrated time-axis latency bars, aliases `"timeline"`, `"gantt"`), `"mindmap"` (bilateral left/right tree), or `"radial"` (360° polar tree). |
| `nodes` | `array` | *(required)* | Non-empty array of node objects (§3). Duplicate `id`s are deduplicated at render time and flagged as errors by `j2v validate`. |
| `edges` | `array` | `[]` | Directed edges connecting nodes (§4). Edges referencing undeclared `from`/`to` IDs are ignored at layout time and flagged by `j2v validate`. |
| `groups` | `array` | `[]` | Optional bracket groups for `"stack"` layout: `[{ "label": "Host Layers", "nodes": ["l7", "l6", "l5", "l4"], "color": "#38BDF8" }]`. |
| `steps` | `array` | `[]` | Progressive reveal and highlight beats synced to timeline expressions (§5). |
| `direction` | `string` | `"LR"` | Axis / orientation: `"LR"`, `"TB"` (`"TD"`, `"vertical"`), `"BT"` (reverses `"stack"` order), `"bilateral"`, or `"radial"` (switches `"mindmap"` to 360° polar). Case-insensitive. |
| `root` | `string` | *auto* | Explicit root node `id` for `"mindmap"` / `"radial"` layouts (defaults to the first zero-in-degree node). |
| `unit` | `string` | `"ms"` | Time-axis unit suffix for `"waterfall"` layouts (e.g. `"ms"`, `"s"`). |
| `totalDuration` | `number` | *auto* | Explicit max axis extent for `"waterfall"` layouts (alias `maxTime`). |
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
| `badge` | `string` | No | Optional left tag pill in `"stack"` layout (e.g. `"L7"`). |
| `icon` | `string` | No | Icon name from `j2v-icons` (e.g. `"lucide:server"`, `"tabler:cpu"`, or bare `"database"` defaulting to `lucide`). |
| `color` | `string` | `"#3B82F6"` | Accent hex or CSS color string for the node border, icon, pill tint, and highlight ring. |
| `start` | `number` \| `string` | *chained* | Start offset for `"waterfall"` phases (defaults to the end of the previous phase). |
| `duration` / `end` | `number` \| `string` | `10` | Phase duration (or explicit end timestamp) for `"waterfall"` bars. |
| `value` | `string` | *auto* | Custom duration label override for `"waterfall"` bars (defaults to formatted `duration + unit`). |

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
| `reveal` | `string[]` | `[]` | Node IDs (`"api"`) and/or edge keys (`"client->api"`, or `"client->api#1"` / `"client->api#2"` to disambiguate repeated pairs in `"sequence"`) to reveal at this timestamp. |
| `highlight` | `string[]` | `[]` | Node IDs and/or edge keys (`"api->db"`) to emphasize while this step is active (`local_time >= step.at`). |

### Step Timing & Entrance Rules

1. **Immediate visibility by default**: When `steps` is omitted, empty, or contains no non-empty `reveal` lists, all nodes and edges render immediately at `local_time = 0` at full opacity (`1.0`).
2. **Gated reveals**: Whenever at least one step defines a non-empty `reveal` array, each node and edge remains hidden until the earliest `step.at` that lists it.
3. **Node entrance (`0.35s`)**: Over `0.35s` from its reveal timestamp, a node animates with `easeOutCubic` from `scale: 0.88` to `1.0` and `opacity: 0.0` to `1.0` around its box center.
4. **Edge entrance (`0.45s`)**: Over `0.45s` from its reveal timestamp, an edge sweeps along its routed polyline via `StrokePath::paint_prefix` (`easeOutCubic`), fades in its arrowhead during the final 35% of the sweep, and fades in its midpoint label pill.
5. **Active highlights**: At `local_time`, the latest step with `step.at <= local_time` sets the active `highlight` set (accent outer glow ring + thicker border on nodes; `#3B82F6` / thicker stroke on edges).

---

## 6. Supported Layout Modes (`attrs.layout`)

`compute_diagram_layout(attrs, rect, font_registry)` is a pure function memoized per render thread so both `render_diagram_node` and `target.rs` compute identical coordinates across all 6 layout families:

- **`"layered"` (default)**: Deterministic Sugiyama-style DAG layout (`LR` or `TB`) with HarfBuzz box measurement (`[140px, 280px]` × `64–88px`), DFS back-edge reversal for cycle breaking, longest-path topological ranking, 2-pass barycenter crossing minimization, rank centering, and uniform downscaling to fit `rect`.
- **`"stack"` (aliases `"osi"`, `"layers"`)**: Full-width horizontal layer bars stacked top-to-bottom (or bottom-to-top with `direction: "BT"`), supporting `badge` pills (`"L7"`), left-rail `groups` brackets (`Host Layers` / `Media Layers`), and vertical right-margin encapsulation arrows.
- **`"sequence"` (aliases `"seq"`, `"uml"`)**: Actors arranged across the top with vertical dashed lifelines and `edges` rendered chronologically top-to-bottom (including repeated back-and-forth pairs and self-calls).
- **`"waterfall"` (aliases `"timeline"`, `"gantt"`)**: Calibrated time axis (`0..max_val` in `attrs.unit`) with vertical gridlines, left row labels, left-to-right animated phase bars (`start`, `duration`/`end`), and duration readouts.
- **`"mindmap"`**: Bilateral horizontal tree placing `root` in the center, distributing top-level branches evenly left and right, allocating collision-free subtree heights, and propagating branch colors to descendants.
- **`"radial"` (or `layout: "mindmap", direction: "radial"`)**: 360° polar layout radiating child rings outward from the centered `root` weighted by subtree leaf count.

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
