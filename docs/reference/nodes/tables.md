# Table Nodes Reference

J2V implements the full W3C HTML table model (CSS 2.1 §17.5) natively inside the Skia rendering engine. Tables support auto and fixed column sizing algorithms, row and column spanning, cell padding, both collapsed and separated border models, vertical cell alignment, safe inline formatting markup, nested block content, and per-row keyframe animations.

---

## 1. Tag Vocabulary & Roles

The table subsystem consists of 10 structural tags:

| Tag | Intended Role | Key Styling & Attributes | Children |
| :--- | :--- | :--- | :--- |
| `<table>` | Root table grid container | `width`, `height`, `tableLayout`, `borderCollapse`, `borderSpacing`, `captionSide` | `caption`, `colgroup`, `col`, `thead`, `tbody`, `tfoot`, `tr` |
| `<caption>` | Table header or footer label | `captionSide`, `textAlign`, `padding`, typography | Text content |
| `<colgroup>` | Column grouping container | `style.width` | `<col>` |
| `<col>` | Column definition track | `style.width` | None (leaf node) |
| `<thead>` | Table header row group | Background, border, typography cascade | `<tr>` |
| `<tbody>` | Table body row group | Background, border, zebra-striping | `<tr>` |
| `<tfoot>` | Table footer/summary row group | Background, border, typography cascade | `<tr>` |
| `<tr>` | Table row container | `height`, `backgroundColor`, `animationIn`, `start`, `end` | `<th>`, `<td>` |
| `<th>` | Header cell | `attrs.colspan`, `attrs.rowspan`, `padding`, `textAlign` | Inline `content`, child blocks |
| `<td>` | Data cell | `attrs.colspan`, `attrs.rowspan`, `padding`, `textAlign` | Inline `content`, child blocks |

---

## 2. Table Architecture & Processing Model

The native table layout algorithm operates in sequential geometric passes:

```
[Row & Cell Parsing] ➔ [Grid Matrix Mapping] ➔ [Column Sizing Pass] ➔ [Row Height Pass] ➔ [Cell Rasterization]
```

1. **Section Grouping**: `thead` rows are positioned first, followed by `tbody` rows, and finally `tfoot` rows, regardless of their authored order in the JSON tree. Direct `<tr>` children under `<table>` are treated as implicit `<tbody>` rows.
2. **Matrix Slot Occupancy**: Cells are mapped into a 2D occupancy matrix from left to right. Cells with `attrs.colspan > 1` occupy multiple adjacent column slots. Cells with `attrs.rowspan > 1` reserve their column slot across subsequent rows.
3. **Dynamic Staggered Height**: Rows with a future `start` timestamp do not occupy grid space. As rows activate over time, the table expands dynamically without leaving empty vertical gaps.

---

## 3. User-Agent Defaults

J2V matches W3C user-agent defaults:

| Property | UA Value | Description |
| :--- | :--- | :--- |
| `th`, `td` padding | `1px` | Cells require explicit `style.padding` (e.g. `"12px 18px"`) for readable card layouts. |
| `table` border-collapse | `"separate"` | HTML default model. Adjacent cells are separated by `borderSpacing`. |
| `table` border-spacing | `2px` | Gutter distance between adjacent cells in `separate` mode. |
| `th` font-weight | `700` (Bold) | Header cells are bold by default; overridden by explicit `fontWeight`. |
| `th` text-align | `"center"` | Header cells center text by default, while `td` inherits `"left"`. |
| `th`, `td` vertical-align | `"middle"` | Cell content centers vertically within the row. |
| Root font size | `16px` | Inherited from `meta.rootFontSize` or container unless overridden. |

---

## 4. Column Sizing Algorithms (`tableLayout`)

### A. Auto Sizing (`tableLayout: "auto"`, default)
Auto sizing computes optimal column widths from the natural shaped metrics of cell text:
1. For each column, the engine measures:
   - **`min-content`**: Width of the longest unbroken word (the minimum width the column cannot shrink past).
   - **`max-content`**: Width of the entire text on a single unwrapped line (the desired width).
2. Padding and border thicknesses are added to the measured metrics.
3. `colspan` cells share their width requirements across the columns they span, and `<col>` widths raise the minimum track constraint.
4. Width distribution logic:
   - **Table wider than sum of `max-content` widths**: The surplus width is distributed among columns that can grow in proportion to $(max - min)$.
   - **Table narrower than sum of `max-content` widths**: Columns shrink proportionally down to their `min-content` width.
   - **`width: auto`**: The table hugs its content, clamped to the parent container width.

> [!NOTE]
> **"Why is my other column so narrow in auto layout?"**
> If a column contains single unbroken words (such as IDs, dates, or prices without spaces), its `min-content` equals its `max-content` ($max - min = 0$). Under the W3C table algorithm, columns with zero expansion headroom receive **no surplus width**.
>
> To resolve this:
> - Assign explicit widths via `<colgroup>` / `<col>`.
> - Use `tableLayout: "fixed"`.
> - Insert spaces into the cell text so it can wrap.

### B. Fixed Sizing (`tableLayout: "fixed"`)
Fixed sizing delivers deterministic layout unaffected by dynamic cell content:
1. Column widths are derived strictly from `<colgroup>` / `<col>` widths, or from cells in the first row.
2. Remaining available width is distributed evenly across unconstrained columns.
3. Subsequent row content is wrapped or clipped to fit pre-allocated column boundaries.
4. **Ideal for Dashboards & Animated Numbers**: Prevents column widths from shifting frame-by-frame when numerical figures change.

---

## 5. Cell Spanning (`colspan` & `rowspan`)

Spanning is configured via attributes on `<th>` and `<td>` cells:

```json
{
  "tag": "td",
  "content": "Consolidated Group Revenue",
  "attrs": {
    "colspan": 3,
    "rowspan": 1
  },
  "style": { "textAlign": "left", "fontWeight": 700 }
}
```

### Supported Attribute Format
- `attrs.colspan`: Integer (or numeric string) $\ge 1$. Clamped to available column count.
- `attrs.rowspan`: Integer (or numeric string) $\ge 1$. Spans across successive rows.

> [!IMPORTANT]
> **`<col span="...">` is Inert**:
> In the native J2V engine, the `span` attribute on `<col>` tags (e.g. `<col attrs="{\"span\": 2}">`) is inert and triggers a validation warning. Column spanning **must** be declared using `attrs.colspan` directly on `<th>` and `<td>` cells. To set widths for multiple columns without cell spans, define individual `<col>` nodes.

---

## 6. The Two Border Models (`borderCollapse`)

### 1. Separated Borders (`borderCollapse: "separate"`)
- Default HTML model.
- Every cell paints its own isolated border.
- The gutter between adjacent cells is governed by `style.borderSpacing` (default: `"2px"`), with half a gap around the outer perimeter of the grid.
- Best suited for spreadsheet-style tables with visible gridlines.

### 2. Collapsed Borders (`borderCollapse: "collapse"`)
- Gaps between cells are eliminated (`borderSpacing` = 0).
- Borders of adjacent cells touch.
- **Modern Card Styling**: Combine `"borderCollapse": "collapse"` with `"borderRadius": "16px"`, `"overflow": "hidden"`, and an outer `border` on the `<table>` to clip the table grid to smooth rounded corners.
- **Border Conflict Note**: Each cell paints its own borders in document order (the classic CSS "wider border wins" conflict resolution algorithm is not implemented). Maintain consistent border widths and colors on adjacent cell edges.

---

## 7. Cell Content & Nesting

### Inline Formatting Tags
Cell `content` strings support 12 safe inline HTML tags. Non-allowlisted tags are stripped, preserving inner text:
- `<strong>`, `<b>`: Bold font weight.
- `<em>`, `<i>`: Italic slant.
- `<u>`: Underline.
- `<s>`, `<del>`, `<strike>`: Strikethrough.
- `<mark>`: Golden pill highlight.
- `<small>`: `0.75×` point size.
- `<sup>`, `<sub>`: Superscript and subscript.
- `<span>`: Text color tinting via `<span color="#38bdf8">` or `style="color: ..."`.
- `<code>`: Monospace badge pill.
- `<br>`: Hard line break.

### Block Children & Nested Tables
Cells support nested child nodes within their `children` array:
- Block nodes (such as `<div>` or `<img>`) are stacked vertically under the cell's text in document order.
- A cell can contain a child `<table>`. The nested grid calculates its own geometry and expands the host column accordingly.

---

## 8. Style Reference

### Properties on `<table>`

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `width` | length / percentage | `"auto"` | Total grid width. Definite widths drive column distribution; `"auto"` shrink-wraps content. |
| `height` | length / percentage | `"auto"` | Minimum grid height. Surplus vertical space distributes across rows. |
| `tableLayout` | string | `"auto"` | Algorithm: `"auto"` (content-driven) or `"fixed"` (deterministic tracks). |
| `borderCollapse`| string | `"separate"` | Border model: `"collapse"` or `"separate"`. |
| `borderSpacing` | length | `"2px"` | Gutter between cells in `"separate"` mode. |
| `captionSide` | string | `"top"` | Placement of `<caption>`: `"top"` or `"bottom"`. |
| `borderRadius` | length | `0` | Outer table corner radius (requires `overflow: "hidden"`). |
| `overflow` | string | `"visible"` | Set to `"hidden"` to clip grid corners to `borderRadius`. |
| `backgroundColor`, `background`, `border`, `boxShadow` | visual | `null` | Outer table container chrome. |

### Properties on `<tr>` and Sections (`<thead>`, `<tbody>`, `<tfoot>`)

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `height` | length | `"auto"` | Minimum row height constraint. |
| `backgroundColor` | color string | `null` | Full-width row background color (used for zebra striping). |
| `borderBottom`, `borderTop` | string | `null` | Horizontal divider line painted across the row. |
| `start`, `duration`, `end` | time string | `null` | Controls when the row appears in the video timeline. |
| `animationIn`, `animationOut`| object | `null` | Keyframe entrance/exit animation applied to the entire row. |

### Properties on `<th>` and `<td>`

| Property | Type | Default | Description |
| :--- | :--- | :--- | :--- |
| `padding` | length shorthand | `"1px"` | Cell content padding (e.g. `"14px 20px"`). |
| `textAlign` | string | `"center"` for `th`, `"left"` for `td` | Text alignment within cell content-box. |
| `verticalAlign` | string | `"middle"` | Vertical positioning: `"top"`, `"middle"`, `"bottom"`, `"baseline"`. |
| `backgroundColor` | color string | `null` | Individual cell background fill (e.g. for status chips). |
| `border` | string | `null` | Individual cell border line. |
| `borderRadius` | length | `0` | Cell corner radius. |
| `color`, `fontSize`, `fontWeight`, `fontFamily` | typography | Inherited | Typography overrides for this specific cell. |

---

## 9. Complete Financial Table Example

Below is a complete, production-grade project snippet rendering an institutional quarterly earnings table with zebra striping, numerical alignments, and status badges:

```json
{
  "version": "1.0",
  "meta": {
    "title": "Quarterly Performance Table",
    "width": 1920,
    "height": 1080,
    "fps": 30,
    "rootFontSize": 16,
    "background": "#0b0f19"
  },
  "scenes": [
    {
      "id": "earnings_scene",
      "duration": "6s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex",
            "flexDirection": "column",
            "justifyContent": "center",
            "alignItems": "center",
            "width": "100%",
            "height": "100%",
            "padding": "60px"
          },
          "children": [
            {
              "tag": "table",
              "style": {
                "width": "1200px",
                "tableLayout": "fixed",
                "borderCollapse": "collapse",
                "backgroundColor": "#131b2e",
                "borderRadius": "16px",
                "overflow": "hidden",
                "border": "1px solid #1e293b",
                "boxShadow": "0 25px 50px -12px rgba(0, 0, 0, 0.5)",
                "color": "#f8fafc",
                "fontSize": "18px"
              },
              "children": [
                {
                  "tag": "caption",
                  "content": "Q3 2026 Consolidated Operating Results (USD Millions)",
                  "style": {
                    "padding": "18px 24px",
                    "fontSize": "22px",
                    "fontWeight": 700,
                    "textAlign": "left",
                    "color": "#38bdf8",
                    "backgroundColor": "#0f172a"
                  }
                },
                {
                  "tag": "colgroup",
                  "children": [
                    { "tag": "col", "style": { "width": "35%" } },
                    { "tag": "col", "style": { "width": "20%" } },
                    { "tag": "col", "style": { "width": "20%" } },
                    { "tag": "col", "style": { "width": "25%" } }
                  ]
                },
                {
                  "tag": "thead",
                  "children": [
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "#1e293b", "borderBottom": "2px solid #334155" },
                      "children": [
                        { "tag": "th", "content": "Business Division", "style": { "padding": "16px 24px", "textAlign": "left" } },
                        { "tag": "th", "content": "Q3 Actual", "style": { "padding": "16px 24px", "textAlign": "right" } },
                        { "tag": "th", "content": "Q3 Forecast", "style": { "padding": "16px 24px", "textAlign": "right" } },
                        { "tag": "th", "content": "Variance Status", "style": { "padding": "16px 24px", "textAlign": "center" } }
                      ]
                    }
                  ]
                },
                {
                  "tag": "tbody",
                  "children": [
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "rgba(255, 255, 255, 0.02)", "borderBottom": "1px solid #1e293b" },
                      "children": [
                        { "tag": "td", "content": "Cloud & Edge Infrastructure", "style": { "padding": "16px 24px" } },
                        { "tag": "td", "content": "$4,280.4", "style": { "padding": "16px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "$4,100.0", "style": { "padding": "16px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "<span style=\"color:#4ade80;\">+4.4% Beats</span>", "style": { "padding": "16px 24px", "textAlign": "center" } }
                      ]
                    },
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "transparent", "borderBottom": "1px solid #1e293b" },
                      "children": [
                        { "tag": "td", "content": "Autonomous Video Systems", "style": { "padding": "16px 24px" } },
                        { "tag": "td", "content": "$1,842.1", "style": { "padding": "16px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "$1,750.0", "style": { "padding": "16px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "<span style=\"color:#4ade80;\">+5.3% Beats</span>", "style": { "padding": "16px 24px", "textAlign": "center" } }
                      ]
                    },
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "rgba(255, 255, 255, 0.02)", "borderBottom": "1px solid #1e293b" },
                      "children": [
                        { "tag": "td", "content": "Enterprise AI Platforms", "style": { "padding": "16px 24px" } },
                        { "tag": "td", "content": "$912.8", "style": { "padding": "16px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "$950.0", "style": { "padding": "16px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "<span style=\"color:#fbbf24;\">-3.9% Inline</span>", "style": { "padding": "16px 24px", "textAlign": "center" } }
                      ]
                    }
                  ]
                },
                {
                  "tag": "tfoot",
                  "children": [
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "#0f172a", "fontWeight": 700 },
                      "children": [
                        { "tag": "td", "content": "Total Operating Revenue", "style": { "padding": "18px 24px" } },
                        { "tag": "td", "content": "$7,035.3", "style": { "padding": "18px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums", "color": "#38bdf8" } },
                        { "tag": "td", "content": "$6,800.0", "style": { "padding": "18px 24px", "textAlign": "right", "fontVariantNumeric": "tabular-nums" } },
                        { "tag": "td", "content": "<span style=\"color:#4ade80;\">+3.5% Overall</span>", "style": { "padding": "18px 24px", "textAlign": "center" } }
                      ]
                    }
                  ]
                }
              ]
            }
          ]
        }
      ]
    }
  ]
}
```

---

## 10. Troubleshooting Reference

| Symptom | Underlying Cause | Concrete Solution |
| :--- | :--- | :--- |
| **Table is completely invisible or collapses to zero height** | Table has `width: "auto"` and contains no measurable text or child elements. | Provide an explicit `style.width` on `<table>` (e.g. `"800px"`) or ensure cells contain non-empty `content` or sized block children. |
| **Cells look crammed against borders** | W3C user-agent stylesheet specifies default cell padding of `1px`. | Set explicit cell `padding` on `<th>` and `<td>` (e.g. `"14px 20px"`). |
| **2px gaps appear between cells unexpectedly** | Default HTML table model is `borderCollapse: "separate"` with `borderSpacing: "2px"`. | Set `"borderCollapse": "collapse"` on `style` of `<table>`. |
| **Header text is not aligned with cell data** | W3C defaults dictate `th` is centered by default, while `td` inherits left alignment. | Explicitly configure `"style": { "textAlign": "left" }` (or `"right"`) on `th` nodes. |
| **A column is much narrower than its siblings in auto layout** | Column content consists of single unbroken words ($min == max$), so it gets zero surplus width from the table. | Set explicit track width via `<colgroup>` / `<col>`, use `tableLayout: "fixed"`, or insert spaces into text. |
| **An extra unintended column appears in subsequent rows** | A row positioned under a cell with `rowspan > 1` specified the full column count. | Rows under an active `rowspan` must omit the occupied column slot (they contain fewer child cells). |
| **Empty gaps appear on the right side of a row** | A row defines fewer cells than the table's total column count. Missing cells leave unpainted grid slots. | Add an empty `{ "tag": "td" }` node to fill out the row matrix. |
| **`colspan` or `rowspan` has no effect** | Span attribute was passed as an invalid string, or defined on a `<col>` tag where it is inert. | Declare `colspan` and `rowspan` directly on `<th>` or `<td>` nodes using integers $\ge 1$. |
| **Rounded corners on table do not clip cell headers** | Outer borders are unclipped unless `overflow: "hidden"` is active. | Combine `"borderCollapse": "collapse"`, `"borderRadius": "16px"`, and `"overflow": "hidden"` on `<table>`. |
| **Empty space where rows should appear** | Rows have a future `start` timestamp and have not reached their active window. | Table staggered growth is working as designed. To show rows immediately, remove or synchronize `start`. |
| **Validation error: unit "ch" or "cm" not supported** | Engine strictly enforces supported units: `px`, `%`, `em`, `rem`, `vw`, `vh`, `vmin`, `vmax`. | Replace unsupported typographical units (`ch`, `ex`, `pt`, `pc`, `cm`, `mm`, `in`) with standard pixels or `rem`. |
| **`<span style="font-weight: bold">` ignored inside cell** | Inline formatting parses only the `color` attribute from `<span>` tags. | Use semantic tags `<strong>` or `<b>` inside cell `content`. |
| **Child `<div>` elements inside a cell do not align side-by-side** | Block elements within cells form a simple vertical stack. Flexbox and Grid layout are not evaluated inside cells. | Keep cell children in vertical stacking order, or embed a nested `<table>` with `<tr>` and `<td>` for multi-column cell layouts. |
