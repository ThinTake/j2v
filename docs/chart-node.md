# Chart & KPI Nodes (`<chart>`, `<kpi>`)

The `<chart>` and `<kpi>` nodes provide high-performance data visualizations rendered directly with Skia vector graphics. They support bar charts, line graphs, area charts, donut/pie charts, and executive KPI summary cards with automatic entrance animations, gradients, labels, and customizable color schemes.

- **Implementation**: [`crates/j2v-render/src/chart_node.rs`](../crates/j2v-render/src/chart_node.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs) (`"chart"` and `"kpi"` arms)
- **Zero-Dependency Vector Drawing**: Does not rely on DOM canvas libraries or WebGL. Grid lines, curves, gradients, and typography are shaped natively.

---

## 1. Quick Start

### Minimal Bar Chart
```json
{
  "tag": "chart",
  "attrs": {
    "type": "bar",
    "data": [
      { "label": "Q1", "value": 45 },
      { "label": "Q2", "value": 78 },
      { "label": "Q3", "value": 62 },
      { "label": "Q4", "value": 94 }
    ]
  },
  "style": { "width": "640px", "height": "360px" }
}
```

### Minimal KPI Metric Card
```json
{
  "tag": "kpi",
  "attrs": {
    "label": "TOTAL REVENUE",
    "value": "$1.42M",
    "trend": "+18.4%",
    "trendDirection": "up"
  },
  "style": { "width": "340px", "height": "180px", "backgroundColor": "#1e293b", "borderRadius": "16px" }
}
```

---

## 2. Data Structure (`attrs.data`)

Every chart type consumes an array of data objects under `attrs.data`:

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `label` | string | Optional | Category label displayed on the X-axis or legend (e.g. `"Jan"`, `"Server 1"`). |
| `value` | number | **Required** | The numerical value for the data point. |
| `color` | color string | Optional | Custom fill/stroke color for this specific item (hex, rgb, rgba). If omitted, an automatic vibrant palette is used. |

```json
"data": [
  { "label": "TypeScript", "value": 64.2, "color": "#3178c6" },
  { "label": "Rust", "value": 88.5, "color": "#f97316" },
  { "label": "Python", "value": 52.1, "color": "#38bdf8" }
]
```

---

## 3. Chart Modes & Attributes

Set the chart visual type via `attrs.type`: `"bar"` (default), `"line"`, `"area"`, `"donut"` (or `"pie"`, `"ring"`), or `"kpi"`.

### A. Bar Chart (`type: "bar"`)

Renders vertically ascending bar columns with subtle vertical lighting gradients, rounded caps, staggered entrance reveals, and numerical values.

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `showGrid` | boolean | `true` | Draws horizontal reference gridlines across the plot area. |
| `showLabels` | boolean | `true` | Renders category labels beneath each bar. |
| `showValues` | boolean | `true` | Renders value numbers floating above each bar. |
| `radius` | number | `8.0` | Top corner rounding radius in pixels for each bar column. |
| `gap` | number | dynamic | Horizontal pixel spacing between adjacent bars. |
| `textColor` | color string | `"#94a3b8"` | Font color for bottom category labels. |
| `valueColor` | color string | `"#f8fafc"` | Font color for top value numbers. |
| `gridColor` | color string | `rgba(255,255,255,0.08)` | Stroke color for horizontal gridlines. |

```json
{
  "tag": "chart",
  "attrs": {
    "type": "bar",
    "radius": 12.0,
    "gap": 24.0,
    "showValues": true,
    "data": [
      { "label": "Desktop", "value": 1420, "color": "#38bdf8" },
      { "label": "Mobile", "value": 2890, "color": "#818cf8" },
      { "label": "Tablet", "value": 680, "color": "#c084fc" }
    ]
  },
  "style": { "width": "500px", "height": "320px" }
}
```

---

### B. Line & Area Charts (`type: "line"` or `type: "area"`)

Plots smooth cubic Bézier curves connecting data points with progressive line-drawing entrance animation, interactive data dots, and optional soft gradient area fills under the curve.

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `lineColor` | color string | `"#38bdf8"` | Primary stroke color of the line. |
| `lineWidth` | number | `3.5` | Stroke thickness in pixels. |
| `showDots` | boolean | `true` | Draws highlighted circular vertices at each data point coordinate. |
| `dotSize` | number | `4.5` | Radius in pixels for data point circles. |
| `showGrid` | boolean | `true` | Draws horizontal background reference lines. |
| `showLabels` | boolean | `true` | Draws X-axis category labels along the bottom baseline. |

```json
{
  "tag": "chart",
  "attrs": {
    "type": "area",
    "lineColor": "#10b981",
    "lineWidth": 4.0,
    "showDots": true,
    "dotSize": 6.0,
    "data": [
      { "label": "00:00", "value": 12 },
      { "label": "04:00", "value": 18 },
      { "label": "08:00", "value": 45 },
      { "label": "12:00", "value": 85 },
      { "label": "16:00", "value": 72 },
      { "label": "20:00", "value": 38 }
    ]
  },
  "style": { "width": "720px", "height": "320px" }
}
```

---

### C. Donut / Pie Chart (`type: "donut"`)

Renders a circular segmented ring chart. Segments sweep into place clockwise starting from 12 o'clock, with a central metric readout displaying the aggregated total.

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `innerRadius` | number | `0.65 * outerRadius` | Inner cut-out radius in pixels. Controls the ring thickness. |
| `data` | array | `[]` | Segments proportionally divided based on their sum. |

```json
{
  "tag": "chart",
  "attrs": {
    "type": "donut",
    "innerRadius": 90.0,
    "data": [
      { "label": "Engineering", "value": 45, "color": "#0ea5e9" },
      { "label": "Product", "value": 25, "color": "#6366f1" },
      { "label": "Design", "value": 15, "color": "#ec4899" },
      { "label": "Marketing", "value": 15, "color": "#10b981" }
    ]
  },
  "style": { "width": "300px", "height": "300px" }
}
```

---

### D. KPI Metric Card (`<kpi>` or `<chart type="kpi">`)

The KPI card highlights a major business or operational metric with an animated numerical typewriter counter, an upper category header, and a trending status badge.

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `label` / `title` | string | `"KPI"` | Upper header text in bold uppercase. |
| `value` / `content` | string | `"0"` | The primary large highlighted statistic (e.g. `"$248.5K"`, `"99.98%"`). |
| `trend` | string | `null` | Trend percentage or comparative label (e.g. `"+24.8%"`, `"-1.2s"`). |
| `trendDirection` | string | `"up"` | `"up"` (green tint with `▲`) or `"down"` (red tint with `▼`). |

```json
{
  "tag": "kpi",
  "attrs": {
    "label": "MONTHLY ACTIVE USERS",
    "value": "2,845,920",
    "trend": "+12.3% MoM",
    "trendDirection": "up"
  },
  "style": {
    "width": "360px",
    "height": "190px",
    "backgroundColor": "#0f172a",
    "border": "1px solid #1e293b",
    "borderRadius": "16px",
    "boxShadow": "0 10px 25px rgba(0,0,0,0.4)"
  }
}
```

---

## 4. Animation Timing

All chart types synchronize with the node's local timeline:
- **Bar Charts**: Stagger their reveal from left to right over the first `1.5s` using cubic easing (`easeOutCubic`).
- **Line & Area Charts**: Progressively draw their Bézier curves across the frame over `1.6s`.
- **Donut Charts**: Sweep their segment arcs clockwise starting from 12 o'clock (`-90°`).
- **KPI Cards**: Typewrite the large numeric string in synchronization with the trend badge pop-in.
