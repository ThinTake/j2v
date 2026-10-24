# SVG & Shape Nodes (`<svg>`, `<shape>`)

The `<svg>` and `<shape>` nodes provide vector graphics rendering in the J2V engine. `<svg>` loads, parses, and scales complete standalone or inline SVG vector documents using `usvg` and Skia. `<shape>` provides lightweight geometric drawing primitives (`rect`, `circle`, `ellipse`, `line`, and raw SVG `<path>` data) directly within the scene layout.

- **Implementation**: [`crates/j2v-render/src/svg.rs`](../crates/j2v-render/src/svg.rs) and [`crates/j2v-render/src/shapes.rs`](../crates/j2v-render/src/shapes.rs)
- **Wiring**: [`crates/j2v-render/src/painter.rs`](../crates/j2v-render/src/painter.rs) (`"svg"` and `"shape"` arms)
- **Showcase Example**: [`examples/svg-test.json`](../examples/svg-test.json)

---

## Part 1: The `<svg>` Node

Renders full SVG 1.1 / 2.0 documents with complete support for gradients, group hierarchies, clipping masks, dash arrays, and vector curves.

### 1. Minimal Usage

#### From a Local File
```json
{
  "tag": "svg",
  "attrs": {
    "src": "assets/illustration.svg"
  },
  "style": {
    "width": "400px",
    "height": "400px"
  }
}
```

#### From Inline SVG Content
```json
{
  "tag": "svg",
  "content": "<svg viewBox='0 0 100 100'><circle cx='50' cy='50' r='40' fill='#38bdf8'/></svg>",
  "style": {
    "width": "200px",
    "height": "200px"
  }
}
```

#### From a Data URI

```json
{
  "tag": "svg",
  "attrs": {
    "src": "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAxMDAgMTAwIj48Y2lyY2xlIGN4PSI1MCIgY3k9IjUwIiByPSI0MCIgZmlsbD0iIzM4YmRmOCIvPjwvc3ZnPg=="
  },
  "style": {
    "width": "200px",
    "height": "200px",
    "objectFit": "contain",
    "objectPosition": "right center"
  }
}
```

Percent-encoded SVG data URIs work too (`data:image/svg+xml,%3Csvg...`). The shared parser accepts base64 or percent-encoded payloads, uppercase scheme/MIME types, and MIME parameters such as `charset=utf-8`.

---

### 2. SVG Attribute & Style Reference

| Property | Target | Type | Default | Description |
| :--- | :--- | :--- | :--- | :--- |
| `src` | `attrs` | string | `null` | File path relative to project root, remote URL (`http://`/`https://`), inline SVG markup, or a `data:image/svg+xml` URI (base64 or percent-encoded). A data URI whose raw payload starts with `<` is also treated as SVG. |
| `content` | node | string | `null` | Raw inline SVG markup string (alternative to `attrs.src`). |
| `objectFit` | `style` | string | `"contain"` | How the SVG `viewBox` maps into the node box: `"contain"`, `"cover"`, `"fill"`, `"none"`. |
| `objectPosition` | `style` | string | `"center"` | CSS `object-position` for `"contain"`, `"cover"`, and `"none"`: keywords or percentages. Ignored by `"fill"`. |
| `width` / `height` | `style` | length | `auto` | Bounding dimensions for layout and scaling. When omitted, the node uses the SVG's intrinsic `width`/`height`/`viewBox` size (shrunk to fit the parent, aspect preserved); explicit values still win, with one dimension derived from the other via the aspect ratio. |

---

### 3. Supported SVG Features

- **Gradients**: Linear (`<linearGradient>`) and Radial (`<radialGradient>`) with arbitrary color stops, offsets, opacity, and spread methods (`pad`, `reflect`, `repeat`).
- **Paths & Shapes**: `<path>`, `<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`.
- **Stroke Styling**: `stroke-width`, `stroke-linecap` (`butt`, `round`, `square`), `stroke-linejoin` (`miter`, `round`, `bevel`), `stroke-dasharray`, and `stroke-dashoffset`.
- **Clipping**: `<clipPath>` clipping boundaries with arbitrary nested child paths.
- **Transforms**: Nested `<g transform="...">` groups with `translate`, `scale`, `rotate`, `skewX`, `skewY`, and `matrix`.

---

## Part 2: The `<shape>` Node

The `<shape>` node draws geometric primitives and SVG path strings without the parsing overhead of full XML documents. It is ideal for background cards, dividing lines, badges, and icon paths.

### 1. Attribute Reference

| Attribute | Type | Default | Allowed Values | Description |
| :--- | :--- | :--- | :--- | :--- |
| `kind` | string | `"rect"` | `"rect"`, `"circle"`, `"ellipse"`, `"line"`, `"path"` | The geometric primitive type to draw. |
| `fill` | color string | `null` | Hex, RGB, RGBA | The interior fill color. If omitted, the shape is not filled. |
| `stroke` | color string | `null` | Hex, RGB, RGBA | The outline stroke color. |
| `strokeWidth` | number | `0.0` | Positive number in px | The stroke border thickness. |
| `d` | string | `null` | SVG path string | Path data string (commands like `M`, `L`, `C`, `Z`). Required when `kind: "path"`. |

---

### 2. Supported Shapes & Examples

When `style.width`/`height` are omitted, shapes default to 100×100 (explicit dimensions always win).

#### A. Circle / Ellipse (`kind: "circle"` or `kind: "ellipse"`)
```json
{
  "tag": "shape",
  "attrs": {
    "kind": "circle",
    "fill": "#38bdf8",
    "stroke": "#0284c7",
    "strokeWidth": 4.0
  },
  "style": {
    "width": "120px",
    "height": "120px"
  }
}
```

#### B. Diagonal / Connecting Line (`kind: "line"`)
Draws a vector line from the top-left coordinate `(0, 0)` to the bottom-right `(width, height)` of the bounding box:
```json
{
  "tag": "shape",
  "attrs": {
    "kind": "line",
    "stroke": "#64748b",
    "strokeWidth": 2.0
  },
  "style": {
    "width": "300px",
    "height": "100px"
  }
}
```

#### C. Custom SVG Path (`kind: "path"`)
Draws standard SVG path strings scaled and positioned relative to the node origin:
```json
{
  "tag": "shape",
  "attrs": {
    "kind": "path",
    "d": "M12 2L2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5",
    "fill": "transparent",
    "stroke": "#a855f7",
    "strokeWidth": 3.0
  },
  "style": {
    "width": "64px",
    "height": "64px"
  }
}
```

---

## 3. High-Performance Caching

All external and data-URI SVG documents are cached in the engine's `SvgCache`. Parsed `usvg::Tree` abstract syntax trees are memoized once in memory and re-rendered directly onto the Skia raster surface per frame, preventing CPU-intensive XML re-parsing during video playback.
