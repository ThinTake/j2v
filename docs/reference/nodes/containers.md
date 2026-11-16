# Container Nodes Reference

Containers structure scene hierarchies, manage spatial layout, and provide coordinate frames in the J2V engine. Layout is computed natively by the Rust **Taffy** engine (implementing W3C Flexbox and CSS Grid algorithms) and rasterized onto the Skia canvas with full support for borders, gradients, box shadows, backdrop filters, vector clip paths, and overflow clipping.

---

## 1. Tag Vocabulary & Default Roles

| Tag | Intended Role | Default Display | Main Layout Direction | Child Flow |
| :--- | :--- | :--- | :--- | :--- |
| `div` | Generic container | `flex` | `row` (or `column` if `display: "block"`) | Hierarchical `children` |
| `flex` | Flexbox shorthand | `flex` | `row` | Hierarchical `children` |
| `row` | Horizontal row container | `flex` | `row` | Left-to-right flex children |
| `grid` | 2D CSS Grid container | `grid` | Grid tracks | Track-placed `children` |
| `hr` | Horizontal divider rule | `block` | N/A | Leaf node (no children) |
| `ul` | Unordered list container | `flex` | `column` | List item `children` |
| `ol` | Ordered list container | `flex` | `column` | List item `children` |
| `li` | List item block | `flex` | `row` | Item content or children |

---

## 2. Container Semantics & Architecture

### Hierarchy via `children`
Containers organize elements into a tree structure via the `children` array:
```json
{
  "tag": "div",
  "style": { "display": "flex", "flexDirection": "column" },
  "children": [
    { "tag": "h2", "content": "Section Title" },
    { "tag": "p", "content": "Descriptive body copy" }
  ]
}
```

### Mutual Exclusivity: `content` vs `children`
In J2V, a node represents either a **leaf text/content node** (`content`) or a **layout branch node** (`children`):

> [!WARNING]
> If a node declares both non-empty `content` and a non-empty `children` array, the J2V validator emits a warning diagnostic. The engine renders the `children` array and ignores the inline `content` string.

---

## 3. Flexbox Layout Reference

Flexbox layout is enabled by default on `div`, `flex`, `row`, `ul`, `ol`, and `li`, or explicitly via `"style": { "display": "flex" }`.

### Container Flex Properties

| Property | Type | Allowed Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `display` | string | `"flex"`, `"grid"`, `"block"`, `"none"` | `"flex"` | Activates layout subsystem. `"none"` skips layout and paint. |
| `flexDirection` | string | `"row"`, `"column"`, `"row-reverse"`, `"column-reverse"` | `"row"` (root scenes: `"column"`) | Primary axis direction for child item flow. |
| `justifyContent` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"space-between"`, `"space-around"`, `"space-evenly"` | `"flex-start"` | Distribution of child elements along the main axis. |
| `alignItems` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"`, `"baseline"` | `"stretch"` | Alignment of child elements along the cross axis. |
| `alignContent` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"space-between"`, `"space-around"`, `"stretch"` | `"stretch"` | Multi-line cross axis alignment when wrapping occurs. |
| `flexWrap` | string | `"nowrap"`, `"wrap"`, `"wrap-reverse"` | `"nowrap"` | Whether items wrap onto multiple track rows/columns. |
| `gap` | length | length / percentage | `0` | Uniform spacing between adjacent child items. |
| `rowGap` | length | length / percentage | `gap` | Independent spacing between vertical rows. |
| `columnGap` | length | length / percentage | `gap` | Independent spacing between horizontal columns. |

### Child Flex Properties

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `flexGrow` | number | `0.0` | Proportion of available free space this item absorbs. |
| `flexShrink` | number | `1.0` | Shrink factor when container bounds are exceeded. |
| `flexBasis` | length / `"auto"` | `"auto"` | Initial main size before flex growth or shrinkage is calculated. |
| `flex` | string / number | `null` | Shorthand: `"1"` (flex-grow: 1), `"1 0 auto"`, `"none"`. |
| `alignSelf` | string | `"auto"` | Overrides container `alignItems` for this specific child. |
| `order` | integer | `0` | Ordinal position used to re-order child items before layout. |

---

## 4. CSS Grid Layout Reference

2D grid layouts are activated via `"style": { "display": "grid" }` or using the `grid` tag.

### Grid Container Properties

| Property | Type | Example Values | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `gridTemplateColumns` | string | `"repeat(3, 1fr)"`, `"240px 1fr 2fr"`, `"minmax(100px, 1fr) 1fr 1fr"`, `"repeat(auto-fit, minmax(280px, 1fr))"` | `null` | Defines column track sizing list. Supports `px`, `%`, `fr`, `repeat(n, track)`, `minmax(min, max)`, and `repeat(auto-fit\|auto-fill, track-list)`. |
| `gridTemplateRows` | string | `"auto 1fr auto"`, `"100px 200px"` | `null` | Defines row track sizing list (same track grammar as columns). |
| `gridAutoFlow` | string | `"row"`, `"column"`, `"row-dense"`, `"column-dense"` | `"row"` | Placement algorithm for auto-placed child items. |
| `gridAutoColumns` | string | `"200px"`, `"minmax(100px, auto)"` | `null` | Track size for auto-generated implicit columns. |
| `gridAutoRows` | string | `"80px"`, `"auto"` | `null` | Track size for auto-generated implicit rows. |
| `gridTemplateAreas` | string \| string[] | `["header header", "sidebar main"]` | `null` | Named grid area definitions. |
| `justifyItems` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"` | `"stretch"` | Default horizontal alignment of items inside their grid cells. |
| `alignItems` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"` | `"stretch"` | Default vertical alignment of items inside their grid cells. |

### Grid Child Placement Properties

| Property | Type | Example Values | Description |
| :--- | :--- | :--- | :--- |
| `gridColumn` | string | `"span 2"`, `"1 / 3"`, `"2 / -1"` | Column start and end line placement or span. |
| `gridRow` | string | `"span 1"`, `"2 / 4"` | Row start and end line placement or span. |
| `gridColumnStart` | number \| string | `1`, `"span 2"` | Explicit column start grid line index (1-based). |
| `gridColumnEnd` | number \| string | `3`, `"span 1"` | Explicit column end grid line index. |
| `gridRowStart` | number \| string | `1`, `"span 2"` | Explicit row start grid line index. |
| `gridRowEnd` | number \| string | `4`, `"span 1"` | Explicit row end grid line index. |
| `gridArea` | string | `"sidebar"`, `"1 / 1 / 3 / 2"` | Named area target matching `gridTemplateAreas` or 4-line shorthand. |
| `justifySelf` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"` | Overrides container `justifyItems` for this item. |
| `alignSelf` | string | `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"` | Overrides container `alignItems` for this item. |

### Responsive tracks (`minmax()` / `auto-fit` / `auto-fill`)

`gridTemplateColumns` / `gridTemplateRows` (and `gridAutoColumns` / `gridAutoRows`) accept `minmax(<min>, <max>)` where each side is `px`, `%`, `fr`, `auto` (plus `min-content` / `max-content`). `fr` is CSS-invalid as a *minimum* and falls back to `1fr` for the whole track. Malformed forms (missing comma, empty arg, unknown unit) degrade to `fr(1.0)` — never a panic or layout abort.

`repeat(auto-fit, <track-list>)` and `repeat(auto-fill, <track-list>)` resolve against the definite container size at layout time:

```json
{ "tag": "div", "style": {
  "display": "grid",
  "width": "1200px",
  "gridTemplateColumns": "repeat(auto-fit, minmax(280px, 1fr))",
  "gap": "24px"
}}
```

Fixed-column `repeat(N, 1fr)` stays the recommended pattern: video is a fixed canvas, so the track count is deterministic across renders. Reach for `auto-fit` only when the child count varies and you want the engine to fit as many `≥280px` columns as the container holds. Empty auto-fit/auto-fill tracks collapse; every child still lands inside the container with positive size (covered by a layout unit test).

---

## 5. Dividers (`hr`)

The `hr` tag renders a thematic horizontal rule or divider line. In J2V, `hr` is a styled block container that supports border and background customizations:

```json
{
  "tag": "hr",
  "style": {
    "width": "100%",
    "border": "none",
    "borderTop": "1px solid #334155",
    "margin": "24px 0"
  }
}
```

### Styling Variations for `hr`
1. **Thin hairline rule**: Set `height: "0px"`, `border: "none"`, and `borderTop: "1px solid #334155"`.
2. **Solid accent bar**: Set `height: "4px"`, `borderRadius: "2px"`, and `backgroundColor: "#38bdf8"`.
3. **Gradient glowing rule**: Set `height: "2px"`, `background: "linear-gradient(90deg, transparent 0%, #38bdf8 50%, transparent 100%)"`.

---

## 6. Lists (`ul`, `ol`, `li`)

Lists act as structured vertical layout blocks in the native offline renderer:

```json
{
  "tag": "ul",
  "style": {
    "display": "flex",
    "flexDirection": "column",
    "gap": "14px",
    "padding": "0px"
  },
  "children": [
    {
      "tag": "li",
      "content": "• Deterministic sub-millisecond Skia frame rendering",
      "style": { "fontSize": "20px", "color": "#e2e8f0" }
    },
    {
      "tag": "li",
      "content": "• Zero browser DOM overhead or Chromium dependencies",
      "style": { "fontSize": "20px", "color": "#e2e8f0" }
    }
  ]
}
```

> [!NOTE]
> **List Marker Behavior**: Because J2V does not execute a browser DOM, automatic list bullet symbols or sequential counter numbers (`1.`, `2.`) are **not** synthesized automatically. Author your desired bullet glyph (`• `, `- `) or numbers directly inside `content`, or embed dedicated custom icon child nodes.

---

## 7. Positioning & Coordinate System

| Property | Values | Description |
| :--- | :--- | :--- |
| `position` | `"relative"`, `"absolute"` | `"relative"` keeps the node in normal layout flow. `"absolute"` removes the node from layout flow and offsets it relative to the nearest positioned ancestor (or scene root). |
| `top`, `bottom` | length / percentage | Vertical offset from reference container edges. |
| `left`, `right` | length / percentage | Horizontal offset from reference container edges. |
| `x`, `y` | length / percentage | Shorthand equivalents for `left` and `top`. Specifying `x` or `y` implicitly defaults `position` to `"absolute"`. |
| `zIndex` | integer | Stacking layer index. Nodes with higher `zIndex` render on top of lower siblings. |

---

## 8. Box Model & Visual Styling

### Dimensions & Sizing
- `width`, `height`: Explicit container dimensions (`"100%"`, `"400px"`, `400`).
- `minWidth`, `maxWidth`, `minHeight`, `maxHeight`: Sizing constraints.
- `aspectRatio`: Aspect ratio enforcement (e.g. `1.7777`, `"16/9"`, `"4:3"`).
- `boxSizing`: `"content-box"` (default) or `"border-box"`.

### Spacing
- `padding`: Uniform or multi-value shorthand (`"24px"`, `"16px 32px"`, `"10px 20px 10px 20px"`).
- `paddingTop`, `paddingRight`, `paddingBottom`, `paddingLeft`: Directional overrides.
- `margin`: Multi-value shorthand or directional overrides (`marginTop`, etc.). Supports `"auto"` for automatic margin centering.

### Backgrounds & Gradients
- `backgroundColor`: Solid color hex or rgba (`"#0f172a"`, `"rgba(15, 23, 42, 0.85)"`).
- `background`: Shorthand supporting multi-stop gradients:
  - Linear: `"linear-gradient(135deg, #1e293b 0%, #0b0f19 100%)"`
  - Radial: `"radial-gradient(circle at center, #1e293b 0%, #020617 100%)"`
  - Conic: `"conic-gradient(from 45deg, #06b6d4, #3b82f6, #06b6d4)"`

### Borders & Outlines
- `border`: Uniform shorthand (e.g. `"1px solid #334155"`).
- `borderTop`, `borderRight`, `borderBottom`, `borderLeft`: Directional borders.
- `borderRadius`: Corner rounding radius (e.g. `"16px"`, `16`, `"16px 16px 0 0"`).
- `outline`, `outlineWidth`, `outlineColor`, `outlineOffset`: Outlines drawn outside the border box.

### Visual Effects & Clipping
- `boxShadow`: Multi-stop drop shadow (e.g. `"0 20px 25px -5px rgba(0, 0, 0, 0.5)"`).
- `backdropFilter`: Frosted glassmorphism blur applied to pixels underneath (e.g. `"blur(12px)"`).
- `filter`: CSS filter chain applied to this node (e.g. `"blur(4px) brightness(1.2)"`).
- `opacity`: Alpha multiplier (`0.0` to `1.0`).
- `clipPath`: Vector clipping path (e.g. `"inset(0 round 16px)"`, `"circle(50% at 50% 50%)"`).
- `overflow`: Set to `"hidden"` to clip all child contents and text strictly to the container border box and border radius.

---

## 9. Complete Realistic JSON Examples

### Example 1: Glassmorphic Metric Dashboard Card (Flexbox)
```json
{
  "tag": "div",
  "id": "kpi_card",
  "style": {
    "display": "flex",
    "flexDirection": "column",
    "width": "420px",
    "padding": "28px",
    "gap": "16px",
    "backgroundColor": "rgba(30, 41, 59, 0.7)",
    "backdropFilter": "blur(16px)",
    "border": "1px solid rgba(255, 255, 255, 0.1)",
    "borderRadius": "20px",
    "boxShadow": "0 20px 40px rgba(0, 0, 0, 0.4)"
  },
  "children": [
    {
      "tag": "div",
      "style": {
        "display": "flex",
        "flexDirection": "row",
        "justifyContent": "space-between",
        "alignItems": "center",
        "width": "100%"
      },
      "children": [
        { "tag": "h4", "content": "Active Throughput", "style": { "color": "#94a3b8", "fontSize": "16px" } },
        { "tag": "span", "content": "LIVE", "style": { "color": "#22c55e", "fontSize": "12px", "fontWeight": 700 } }
      ]
    },
    {
      "tag": "h1",
      "content": "842.6 MB/s",
      "style": { "fontSize": "44px", "fontWeight": 800, "color": "#ffffff" }
    },
    {
      "tag": "hr",
      "style": { "width": "100%", "border": "none", "borderTop": "1px solid rgba(255, 255, 255, 0.1)" }
    },
    {
      "tag": "p",
      "content": "+18.4% compared to prior deployment epoch",
      "style": { "color": "#38bdf8", "fontSize": "14px" }
    }
  ]
}
```

### Example 2: 3-Column Responsive Feature Grid (CSS Grid)
```json
{
  "tag": "grid",
  "id": "features_grid",
  "style": {
    "display": "grid",
    "gridTemplateColumns": "repeat(3, 1fr)",
    "gap": "24px",
    "width": "100%",
    "padding": "40px"
  },
  "children": [
    {
      "tag": "div",
      "style": { "backgroundColor": "#1e293b", "padding": "24px", "borderRadius": "14px" },
      "children": [
        { "tag": "h3", "content": "Sub-millisecond Rust", "style": { "color": "#f8fafc" } },
        { "tag": "p", "content": "Compiled directly to native binary code.", "style": { "color": "#94a3b8" } }
      ]
    },
    {
      "tag": "div",
      "style": { "backgroundColor": "#1e293b", "padding": "24px", "borderRadius": "14px" },
      "children": [
        { "tag": "h3", "content": "Google Skia 2D", "style": { "color": "#f8fafc" } },
        { "tag": "p", "content": "Industrial-grade anti-aliased vector rendering.", "style": { "color": "#94a3b8" } }
      ]
    },
    {
      "tag": "div",
      "style": { "backgroundColor": "#1e293b", "padding": "24px", "borderRadius": "14px" },
      "children": [
        { "tag": "h3", "content": "Autonomous DAG", "style": { "color": "#f8fafc" } },
        { "tag": "p", "content": "Speech-driven timeline reconciliation.", "style": { "color": "#94a3b8" } }
      ]
    }
  ]
}
```

### Example 3: Bento Dashboard (built-in templates, no Rust changes)

For dashboard-style bento grids prefer the built-in `<bento-grid>` / `<bento-card>` templates over hand-written grid styles. They expand to the same primitives above (`div` + `display: grid`, `repeat(N, 1fr)`, `span N`) and are discoverable via `j2v templates list` and MCP `list_templates`. Full example: `examples/bento-grid-demo.json`.

```json
{
  "tag": "bento-grid",
  "id": "dashboard",
  "attrs": { "columns": 3, "gap": "24px" },
  "style": { "width": "1600px", "height": "800px" },
  "children": [
    {
      "tag": "bento-card",
      "attrs": { "span": 2, "rowSpan": 2, "title": "Revenue", "accent": "#FF4F00" },
      "animationIn": { "preset": "popIn", "duration": "0.7s", "easing": "spring(220, 14)" },
      "children": [{ "tag": "counter", "attrs": { "from": 0, "to": 128400 } }]
    },
    {
      "tag": "bento-card",
      "attrs": { "title": "Latency" },
      "children": [{ "tag": "counter", "attrs": { "from": 0, "to": 42 } }]
    },
    {
      "tag": "bento-card",
      "attrs": { "span": 3, "title": "Live" },
      "children": [{ "tag": "text", "content": "Streaming metrics" }]
    }
  ]
}
```

Raw-CSS equivalent (no templates): use `"tag": "grid"` with `"gridTemplateColumns": "repeat(3, 1fr)"` and per-child `"gridColumn": "span 2"`. Fixed-column `repeat(N, 1fr)` is the recommended video pattern (the canvas size is fixed and deterministic); `minmax()` / `repeat(auto-fit|auto-fill, …)` are supported as an opt-in escape hatch — see “Responsive tracks” below.

Data-driven variant: `<bento-cards>` maps an `items` array to cards — same grid container, `span`/`rowSpan`/`title`/`text`/`accent` per item, missing keys use card defaults. Prefer it when cards come from data; prefer hand-authored `bento-grid` + `bento-card` when bodies hold counters, charts, or progress nodes:

```json
{ "tag": "bento-cards", "attrs": { "columns": 2, "items": [
  { "span": 2, "title": "Revenue", "text": "$1.2M", "accent": "#FF4F00" },
  { "title": "Latency", "text": "42ms" }
]}}
```

Flex helpers: `<stack gap="12px">` (vertical column) and `<cluster gap="8px" justify="center">` (wrapping row) are thin `div` + flex-style wrappers with default slots. Full example: `examples/bento-cards-demo.json`.

Cards are ordinary timeline nodes: each `<bento-card>` accepts `animationIn`/`animationOut`, `start`/`triggerBy`, and `duration`/`until:`. A card with a later `start` mounts mid-scene with a spring pop — see the `alerts-card` in `examples/bento-grid-demo.json` (`start: "2s"`, `popIn` + `spring(220, 10)`). Only the affected cards move: the grid gaps settle once at load and stay fixed, so hero/latency/uptime are pixel-static through the mount (verified: identical runs across frames).

No blank reserved cell: the `Live` card fills the full row (`span 3`) until the alerts card lands, then snaps to `span 2` on the exact same frame a spring `scaleX` cover starts — both driven by the card's own `progress`, i.e. one clock, so they agree by construction (two clocks can disagree by a frame; one clock cannot):

```json
"style": {
  "gridColumn": "={{ if progress < 0.5 { \"span 3\" } else { \"span 2\" } }}",
  "transform": "={{ `scaleX(${1 + (if progress < 0.5 { 0 } else { 0.5114 * (1 - spring(clamp((progress - 0.5) / 0.1944, 0, 1), 220, 14, 1)) })})` }}",
  "transformOrigin": "left center"
}
```

At the handoff the cell is ~1059px while the scale reads 1.5114, so the painted width is continuous (~1600px) and then squeezes with spring overshoot. Verified pixel-level on extracted frames: 1596 → 1594 → 1488 → 1282 → 982 (elastic dip) → ~1059 settle, monotonic, no blowout frame. (Constant assumes the 24px settled gap; recompute it if you change columns/gap: `1600 / ((1600 − 2·gap) / 3 · 2 + gap) − 1`.)

Entrance transforms propagate to children through the canvas, but a fast spring + linear fade can still read as "box animates, text appears late." Standard fix, also in the demo: stagger the content — the alerts body text rides `fadeInUp` (`0.45s`, `delay: 0.1s`, `distance: 16`) so it flows up as the card lands.

Layout-affecting `={{ }}` patches set `affects_layout`, so Taffy recomputes per frame; mount timing itself never reflows siblings (layout is built once from the full tree), so choreograph the shrink explicitly as above.
