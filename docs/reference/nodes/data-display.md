# Data Display Nodes Reference

This reference covers data visualization, numeric tallying, progress gauges, and text crawl nodes in J2V: `chart`, `kpi`, `counter`, `progress`, and `ticker`.

---

## 1. Architecture Overview

Data display nodes are rendered as native vector graphics directly on Google Skia surfaces without relying on WebGL, HTML canvas, or headless browser bridges:
- **Vector Precision**: Axes, bars, spline curves, pie wedges, and track rings scale sharply at 1080p, 4K, or custom resolutions.
- **Intrinsic Text Measurement**: Value counters and ticker crawls utilize HarfBuzz paragraph shaping to compute natural bounds and avoid clipping during animated sweeps.
- **Deterministic Motion**: Animations evaluate monotonically as functions of the node's local time (`local_time`), guaranteeing frame-exact determinism across scrubs and exports.

---

## 2. `chart` Node

The `chart` node renders animated vector charts: bar columns, cubic Bézier line charts, filled area graphs, and segmented donut/pie rings.

### A. Minimal Example

```json
{
  "tag": "chart",
  "attrs": {
    "type": "bar",
    "showValues": true,
    "data": [
      { "label": "Q1", "value": 45, "color": "#38bdf8" },
      { "label": "Q2", "value": 78, "color": "#818cf8" },
      { "label": "Q3", "value": 62, "color": "#c084fc" },
      { "label": "Q4", "value": 94, "color": "#34d399" }
    ]
  },
  "style": {
    "width": "640px",
    "height": "360px"
  }
}
```

### B. Chart Types (`attrs.type`)

| Type | Allowed Aliases | Description |
| :--- | :--- | :--- |
| `"bar"` | *(default)* | Vertical ascending bar columns with staggered entrance animations and rounded caps. |
| `"line"` | — | Smooth cubic Bézier spline curve connecting vertices with highlighted data dots. |
| `"area"` | — | Spline line graph with a soft vertical gradient fill beneath the curve down to the baseline. |
| `"donut"` | `"pie"`, `"ring"` | Circular proportional ring segments sweeping clockwise from 12 o'clock with central readout. |
| `"kpi"` | — | Executive metric card highlighting a primary number, label, and trend direction. |

### C. Data Series Structure (`attrs.data`)

Charts receive an array of data points inside `attrs.data`:

| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `value` | `number` | **Yes** | Numerical data value for the point or category. |
| `label` | `string` | No | Category name displayed on the X-axis baseline or legend (e.g. `"Jan"`, `"Node A"`). |
| `color` | `string` | No | Custom hex or RGB color string. If omitted, the engine cycles through a curated palette. |

### D. Attribute Reference by Chart Type

#### 1. Bar Chart Attributes (`type: "bar"`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `showGrid` | `boolean` | `true` | Draws horizontal background reference lines across the plot height. |
| `showLabels` | `boolean` | `true` | Renders bottom category labels beneath each bar. |
| `showValues` | `boolean` | `true` | Renders numerical values floating above each bar column. |
| `radius` | `number` | `8.0` | Top corner rounding radius in pixels for each bar. |
| `gap` | `number` | *auto* | Horizontal pixel spacing between adjacent bars. |
| `textColor` | `string` | `"#94a3b8"` | Font color for bottom category labels. |
| `valueColor` | `string` | `"#f8fafc"` | Font color for value numbers. |
| `gridColor` | `string` | `"rgba(255,255,255,0.08)"` | Stroke color for horizontal gridlines. |

#### 2. Line & Area Chart Attributes (`type: "line"` or `"area"`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `lineColor` | `string` | `"#38bdf8"` | Primary stroke color for the Bézier curve. |
| `lineWidth` | `number` | `3.5` | Stroke thickness in pixels. |
| `showDots` | `boolean` | `true` | Renders circular vertex dots at each data coordinate. |
| `dotSize` | `number` | `4.5` | Radius in pixels for vertex dots. |
| `showGrid` | `boolean` | `true` | Draws horizontal background reference lines. |
| `showLabels` | `boolean` | `true` | Renders X-axis category labels along the bottom baseline. |

#### 3. Donut & Pie Chart Attributes (`type: "donut"`)

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `innerRadius` | `number` | `0.65 * outerRadius` | Inner cutout radius in pixels. Controls the ring thickness. |
| `data` | `array` | `[]` | Segments proportionally divided based on their sum. |

### E. Animation Timing

Chart animations synchronize with the node's local timeline:
- **Draw timing**: `attrs.drawDuration` sets the animation length and `attrs.delay` offsets its start. Defaults are `2s` for bar/line/area/donut and `1.2s` for `kpi`.
- **Bar Charts**: Stagger column height reveals from left to right over `drawDuration` (default `2s`) using `easeOutCubic`.
- **Line & Area Charts**: Progressively draw the curve from left to right across the canvas over `drawDuration` (default `2s`).
- **Donut Charts**: Sweep segment arcs clockwise starting from 12 o'clock (`-90°`).

---

## 3. `kpi` Node

The `kpi` node displays high-impact executive metrics with a headline label, primary figure, and a trend percentage badge. `chart` with `type="kpi"` is an interchangeable alias.

### A. Minimal Example

```json
{
  "tag": "kpi",
  "attrs": {
    "label": "MONTHLY REVENUE",
    "value": "$2,845,900",
    "trend": "+18.4% MoM",
    "trendDirection": "up"
  },
  "style": {
    "width": "360px",
    "height": "180px",
    "backgroundColor": "#0f172a",
    "borderRadius": "16px",
    "border": "1px solid #1e293b",
    "boxShadow": "0 10px 25px rgba(0,0,0,0.5)"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `label` | `string` | `"KPI"` | Upper header title displayed in bold uppercase. (Alias: `title`). |
| `value` | `string` | `"0"` | The primary prominent metric string (e.g. `"$1.42M"`, `"99.98%"`). (Alias: `content`). |
| `trend` | `string` | `null` | Comparative delta text (e.g. `"+12.5%"`, `"-3.2s"`). |
| `trendDirection` | `string` | `"up"` | `"up"` renders a green indicator (`▲`); `"down"` renders a red indicator (`▼`). |
| `drawDuration` | `string` \| `number` | `"1.2s"` | Value reveal animation length. Distinct from node-level `duration`, which controls mounting. |

---

## 4. `counter` Node

The `counter` node computes and displays animated tallies, count-ups, count-downs, and multi-stage keyframed values with locale formatting.

### A. Minimal Example

```json
{
  "tag": "counter",
  "attrs": {
    "from": 0,
    "to": 142500,
    "rollDuration": "2.5s",
    "format": "currency",
    "prefix": "$"
  },
  "style": {
    "fontSize": "64px",
    "fontWeight": 800,
    "color": "#38bdf8",
    "width": "600px",
    "height": "90px"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `from` | `number` | `0` | Starting value. When `from > to`, counts down. |
| `to` | `number` | `100` | Ending value. |
| `rollDuration` | `string` \| `number` | *node lifespan* | Count-up/count-down roll duration (e.g. `"2s"`, `"90f"`, `2.0`). Distinct from node-level `duration`, which controls how long the node stays mounted. |
| `delay` | `string` \| `number` | `"0s"` | Hold time at `from` before the counter begins moving. |
| `easing` | `string` | `"easeOutCubic"` | Interpolation curve name (e.g. `"linear"`, `"easeOutCubic"`, `"easeInOut"`, `"spring"`). |
| `format` | `string` | `"standard"` | Formatting preset: `"standard"`, `"compact"`, `"timer"`, `"currency"`, `"percentage"`. |
| `decimals` | `integer` | *per format* | Number of forced decimal places (clamped to `0` – `10`). |
| `decimalSeparator` | `string` | `"."` | Character used for decimal mark (e.g. `","` for European notation). |
| `thousandSeparator`| `string` | `","` | Character used for thousands groupings (e.g. `"."`, `" "`, or `""` to disable). |
| `prefix` | `string` | `""` | String prepended before number (defaults to `"$"` in `currency` mode). |
| `suffix` | `string` | `""` | String appended after number (defaults to `"%"` in `percentage` mode). |
| `keyframes` | `array` | `[]` | Multi-stage animation keyframes: `[{ time, value, easing? }]`. Replaces `from`/`to`. |

### C. Formatting Modes (`attrs.format`)

1. **`"standard"`**: Grouped numeric value. Decimals default to `0` for integers, `1` for floats.
   - Example: `125000` $\rightarrow$ `"125,000"`.
2. **`"currency"`**: Standard formatting with `decimals` defaulting to `2` and `prefix` defaulting to `"$"`.
   - Example: `142500.5` $\rightarrow$ `"$142,500.50"`.
3. **`"compact"`**: Compact abbreviations (`k`, `M`, `B`). Thresholds at 1,000 / 1,000,000 / 1,000,000,000.
   - Example: `45200000` with `suffix: " users"` $\rightarrow$ `"45.2M users"`.
4. **`"timer"`**: Formats elapsed seconds as `MM:SS` (or `HH:MM:SS` once hours exceed zero).
   - Example: `3665` counting down $\rightarrow$ `"01:01:05"` $\rightarrow$ `"30:32"` $\rightarrow$ `"00:00"`.
5. **`"percentage"`**: Standard formatting with `suffix` defaulting to `"%"`.
   - Example: `84.6` $\rightarrow$ `"84.6%"`.

### D. Multi-Stage Keyframes

```json
{
  "tag": "counter",
  "attrs": {
    "keyframes": [
      { "time": "0s", "value": 0, "easing": "linear" },
      { "time": "1s", "value": 50, "easing": "linear" },
      { "time": "2.5s", "value": 250, "easing": "easeOutCubic" }
    ],
    "suffix": " pts"
  },
  "style": { "fontSize": "48px", "color": "#facc15" }
}
```

---

## 5. `progress` Node

The `progress` node renders animated completion meters: linear bars, circular rings, and segmented block gauges.

### A. Minimal Examples

#### Linear Gradient Bar
```json
{
  "tag": "progress",
  "attrs": {
    "mode": "linear",
    "from": 0,
    "to": 100,
    "fillDuration": "3s",
    "gradient": ["#38bdf8", "#6366f1"],
    "trackColor": "#1e293b",
    "thickness": 20,
    "radius": 10,
    "showValue": true
  },
  "style": { "width": "800px", "height": "24px" }
}
```

#### Circular Ring Gauge
```json
{
  "tag": "progress",
  "attrs": {
    "mode": "circular",
    "from": 0,
    "to": 75,
    "fillDuration": "2.5s",
    "color": "#10b981",
    "trackColor": "#1e293b",
    "thickness": 14,
    "showValue": true
  },
  "style": { "width": "180px", "height": "180px" }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `mode` | `string` | `"linear"` | Visual style: `"linear"`, `"circular"`, `"radial"`, `"segmented"`. (`"radial"` is an alias for `"circular"`). |
| `value` | `number` | `null` | Static progress value. When present, **animation attributes are bypassed** and the gauge renders statically. |
| `from` | `number` | `0` | Starting progress in data units. |
| `to` | `number` | `100` | Ending progress in data units. |
| `min` | `number` | `0` | Data minimum corresponding to 0% fill. |
| `max` | `number` | `100` | Data maximum corresponding to 100% fill. |
| `fillDuration` | `string` \| `number` | *node lifespan* | Fill animation length. Defaults to the node's on-screen time. Distinct from node-level `duration`, which controls mounting. |
| `delay` | `string` \| `number` | `"0s"` | Hold time before the progress sweep begins. |
| `easing` | `string` | `"easeInOut"` | Interpolation curve name (e.g. `"linear"`, `"easeOutCubic"`, `"spring"`). |
| `color` | `string` | `"#38bdf8"` | Solid fill color for the active indicator. |
| `gradient` | `string[]` | `null` | Array of 2+ colors forming a horizontal gradient fill across the bar. Wins over `color`. |
| `trackColor` | `string` | `"rgba(255,255,255,0.12)"` | Fill color for the uncompleted background track. |
| `thickness` | `number` | *auto* | Bar height for `linear`/`segmented`, or stroke width for `circular`. |
| `radius` | `number` | `4` | Corner rounding radius for bar edges and segment blocks. |
| `segments` | `integer` | `5` | Block count for `"segmented"` mode (clamped to `2` – `100`). |
| `gap` | `number` | `4` | Horizontal gap in pixels between blocks in `"segmented"` mode. |
| `showValue` | `boolean` | `false` | Renders a `NN%` text label (right of linear bars, or centered in circular rings). |
| `clockwise` | `boolean` | `true` | Arc sweep direction for `"circular"` rings. |
| `startAngle` | `number` | `-90` | Angular origin in degrees for `"circular"` rings (`-90` is 12 o'clock, `0` is 3 o'clock). |

---

## 6. `ticker` Node

The `ticker` node renders an infinite, seamless scrolling text crawl across the screen, commonly used for breaking news tickers, stock feeds, and loop rails.

### A. Minimal Example

```json
{
  "tag": "ticker",
  "attrs": {
    "items": ["BREAKING NEWS", "MARKETS SURGE +2.4%", "TECH RALLY CONTINUES"],
    "speed": 140,
    "direction": "left",
    "gap": 48,
    "separator": "•"
  },
  "style": {
    "width": "1920px",
    "height": "64px",
    "fontSize": "28px",
    "fontWeight": 700,
    "color": "#ffffff",
    "backgroundColor": "#0f172a"
  }
}
```

### B. Attribute Reference

| Attribute | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `items` | `string[]` | *(required)* | Array of text strings displayed in sequential order along the belt. |
| `speed` | `number` | `80` | Scrolling velocity in pixels per second. `0` freezes the belt into a static banner. |
| `direction` | `string` | `"left"` | Scroll direction: `"left"` (standard crawl) or `"right"` (reverse rail). |
| `gap` | `number` | `48` | Pixel padding after every item and after every separator. |
| `separator` | `string` | `"•"` | Delimiter symbol drawn between items at 55% text opacity. Pass `""` to disable separators. |

### C. Belt Sizing & Wrapping Model

- **Intrinsic Period Measurement**: Each loop copy width is calculated as $\sum (\text{item\_width} + \text{gap} + \text{separator\_width} + \text{gap})$ using HarfBuzz text shaping.
- **Offset at Time $t$**:
  - `direction: "left"`: $\text{offset} = -(t \times \text{speed} \pmod{\text{period}})$.
  - `direction: "right"`: $\text{offset} = (t \times \text{speed} \pmod{\text{period}}) - \text{period}$.
- **Seamless Loop**: The engine tiles sufficient copies to span across the node width from the offset, ensuring zero visual jumping or popping as items wrap.
- **Viewport Clipping**: The ticker automatically clips to its layout bounds (`style.width` and `style.height`).
