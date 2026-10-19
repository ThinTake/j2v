# Layout Containers & Box Styling (`<div>`, `<flex>`, `<row>`, `<grid>`, `<hr>`, `<ul>`, `<ol>`, `<li>`)

The container nodes structure scene hierarchies and control spatial geometry in the J2V engine. Layout is computed by the Rust **Taffy** engine (implementing W3C Flexbox and CSS Grid algorithms), and painted onto the Skia canvas with full support for borders, backgrounds, gradients, shadows, and clipping.

- **Implementation**: [`crates/j2v-layout/src/taffy_bridge.rs`](../crates/j2v-layout/src/taffy_bridge.rs), [`crates/j2v-render/src/layout_bridge.rs`](../crates/j2v-render/src/layout_bridge.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs)
- **Showcase Example**: [`examples/css-styles-showcase.json`](../examples/css-styles-showcase.json)

---

## 1. Container Tag Vocabulary

| Tag | Intended Role | Default Semantics |
| :--- | :--- | :--- |
| `<div>` | Generic container | Block or flex container according to `style.display`. |
| `<flex>` | Flexbox container | Explicit flex container shorthand. |
| `<row>` | Horizontal row | Flex container with default horizontal orientation (`flexDirection: "row"`). |
| `<grid>` | CSS Grid container | Grid container shorthand (`display: "grid"`). |
| `<hr>` | Horizontal divider rule | Renders a full-width separator bar honoring border and background styling. |
| `<ul>`, `<ol>` | Unordered / Ordered list | Vertical block layout container for list items. |
| `<li>` | List item | Individual block item inside lists. |

---

## 2. Flexbox Layout

J2V supports W3C Flexbox layout via Taffy. All properties are camelCase in the node's `style` object:

### Flexbox Container Properties

| Property | Allowed Values | Default | Description |
| :--- | :--- | :--- | :--- |
| `display` | `"flex"`, `"grid"`, `"block"`, `"none"` | `"flex"` on containers | Activates the layout engine. `"none"` skips rendering. |
| `flexDirection` | `"row"`, `"column"`, `"row-reverse"`, `"column-reverse"` | `"column"` on root scenes | Direction of the main layout axis. |
| `justifyContent` | `"flex-start"`, `"center"`, `"flex-end"`, `"space-between"`, `"space-around"`, `"space-evenly"` | `"flex-start"` | Alignment along the main axis. |
| `alignItems` | `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"`, `"baseline"` | `"stretch"` | Alignment along the cross axis. |
| `flexWrap` | `"nowrap"`, `"wrap"`, `"wrap-reverse"` | `"nowrap"` | Whether children wrap onto multiple lines. |
| `gap` | length / percentage | `0` | Uniform spacing between adjacent child items (e.g. `"16px"`, `24`). |
| `rowGap` / `columnGap`| length / percentage | `gap` | Independent vertical and horizontal spacing. |

### Flexbox Child Properties

| Property | Allowed Values | Default | Description |
| :--- | :--- | :--- | :--- |
| `flexGrow` | number | `0` | Proportion of remaining free space this child should consume. |
| `flexShrink` | number | `1` | Shrink factor when children exceed container bounds. |
| `flexBasis` | length / `"auto"` | `"auto"` | Initial main size before space distribution. |
| `alignSelf` | `"auto"`, `"flex-start"`, `"center"`, `"flex-end"`, `"stretch"` | `"auto"` | Overrides container `alignItems` for this specific child. |

```json
{
  "tag": "div",
  "style": {
    "display": "flex",
    "flexDirection": "row",
    "justifyContent": "space-between",
    "alignItems": "center",
    "gap": "20px",
    "padding": "32px",
    "backgroundColor": "#0f172a",
    "borderRadius": "16px"
  },
  "children": [
    { "tag": "h2", "content": "Dashboard", "style": { "color": "#f8fafc" } },
    { "tag": "div", "style": { "display": "flex", "gap": "12px" }, "children": [ ... ] }
  ]
}
```

---

## 3. CSS Grid Layout

J2V supports 2D grid placement with track definitions:

| Property | Values | Example | Description |
| :--- | :--- | :--- | :--- |
| `gridTemplateColumns` | string | `"repeat(3, 1fr)"`, `"200px 1fr 100px"` | Column track definitions. |
| `gridTemplateRows` | string | `"auto 1fr"`, `"100px 200px"` | Row track definitions. |
| `gridColumn` | string | `"span 2"`, `"1 / 3"` | Column span or placement for child nodes. |
| `gridRow` | string | `"span 2"`, `"2 / 4"` | Row span or placement for child nodes. |

```json
{
  "tag": "grid",
  "style": {
    "display": "grid",
    "gridTemplateColumns": "repeat(3, 1fr)",
    "gap": "24px",
    "width": "100%",
    "padding": "40px"
  },
  "children": [
    { "tag": "div", "style": { "backgroundColor": "#1e293b", "padding": "20px" }, "children": [...] },
    { "tag": "div", "style": { "backgroundColor": "#1e293b", "padding": "20px" }, "children": [...] },
    { "tag": "div", "style": { "backgroundColor": "#1e293b", "padding": "20px" }, "children": [...] }
  ]
}
```

---

## 4. Positioning & Coordinate Space

| Property | Allowed Values | Description |
| :--- | :--- | :--- |
| `position` | `"relative"`, `"absolute"` | `"relative"` stays in document flow; `"absolute"` removes from flow and positions relative to the nearest positioned ancestor or scene origin. |
| `top`, `right`, `bottom`, `left` | length / percentage | Offsets from the respective edges of the reference container. |
| `zIndex` | integer | Stacking order layer. Higher values render on top of lower values. |

---

## 5. Box Model & Visual Styling

### A. Dimensions & Spacing
- `width`, `height`, `minWidth`, `maxWidth`, `minHeight`, `maxHeight`: Supports `px`, `%`, or raw numbers.
- `padding`, `margin`: Supports 1, 2, 3, or 4-value CSS shorthands (e.g. `"16px 24px"`), or explicit directional fields (`paddingTop`, `paddingRight`, `paddingBottom`, `paddingLeft`).

### B. Backgrounds & Gradients
- `backgroundColor`: Solid hex, rgb, or rgba color.
- `background`: CSS gradients:
  - Linear: `"linear-gradient(135deg, #38bdf8 0%, #6366f1 100%)"`
  - Radial: `"radial-gradient(circle at center, #1e293b 0%, #0b0f19 100%)"`
  - Conic: `"conic-gradient(from 45deg, #06b6d4, #3b82f6, #06b6d4)"`

### C. Borders & Outlines
- `borderRadius`: Uniform or directional corner radius (e.g. `"16px"` or `"16px 16px 0 0"`).
- `border`, `borderTop`, etc.: Standard CSS shorthand (e.g. `"2px solid #334155"`).
- `outline`, `outlineOffset`: Outlines drawn outside the border box.

### D. Shadows & Effects
- `boxShadow`: Multi-layer drop shadows (e.g. `"0 20px 25px -5px rgba(0, 0, 0, 0.5), 0 8px 10px -6px rgba(0, 0, 0, 0.5)"`).
- `opacity`: Alpha multiplier (`0.0` – `1.0`).
- `filter`: Chain of CSS filters: `"blur(10px) brightness(1.2) contrast(1.1) drop-shadow(0 10px 20px rgba(0,0,0,0.5))"`.
- `mixBlendMode`: Blending modes (`"screen"`, `"multiply"`, `"overlay"`, `"plus-lighter"`, etc.).
- `clipPath`: Vector clipping shapes: `"circle(50% at 50% 50%)"`, `"inset(10px round 20px)"`, `"polygon(50% 0%, 100% 100%, 0% 100%)"`.
- `overflow`: `"hidden"` clips child content strictly to the container border-box and border-radius.

---

## 6. Dividers & Lists (`<hr>`, `<ul>`, `<ol>`, `<li>`)

### Horizontal Divider (`<hr>`)
Renders a full-width thematic break:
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

### Lists (`<ul>`, `<ol>`, `<li>`)
Lists act as structured vertical layout blocks:
```json
{
  "tag": "ul",
  "style": {
    "display": "flex",
    "flexDirection": "column",
    "gap": "12px",
    "padding": "0"
  },
  "children": [
    { "tag": "li", "content": "• Native Skia 2D & 3D rendering pipeline", "style": { "color": "#cbd5e1", "fontSize": "20px" } },
    { "tag": "li", "content": "• Zero browser reflow overhead", "style": { "color": "#cbd5e1", "fontSize": "20px" } },
    { "tag": "li", "content": "• Sample-accurate offline audio mixing", "style": { "color": "#cbd5e1", "fontSize": "20px" } }
  ]
}
```
*Note: In the native offline renderer, automatic bullet points and numbers are omitted; specify your preferred marker symbol directly in content or use custom child icon nodes.*
