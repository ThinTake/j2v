# Table Node

Real HTML tables in the Rust (`j2v`) engine. You write `table` / `thead` / `tr` / `td` exactly as you would in HTML, set `colspan`, `rowspan`, `borderCollapse`, `tableLayout`, captions and column widths, and the engine runs the real CSS table algorithm — column sizing, row heights, spanning, both border models, per-row animation.

The TypeScript version of this node is a thin wrapper that creates actual `HTMLTableElement`s and lets the browser do the layout; this port reimplements that algorithm (CSS 2.1 §17.5) with Skia so it renders offline, frame by frame.

- Example project: `examples/table-node-demo.json` (scenes `benchmark`, `spans`, `separate-spacing`, `fixed-layout`, `auto-width`, `cell-content`, `alignment-and-sections`, `staggered-rows`)
- Implementation: `crates/j2v-render/src/table_node.rs` (`layout_table`, `measure_table`, `render_table_node`, `sanitize_content`, `measure_text`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"table"` arm + shared `eval_node_anim`), `crates/j2v-render/src/layout_bridge.rs` (table measure callback), `crates/j2v-types` (`padding` shorthand + table style properties)

---

## 1. Quick start

Copy this whole file to `my-table.json` and run the last line. It renders a rounded "card" table with a colored header, zebra stripes and colored status text:

```json
{
  "version": "1.0",
  "meta": { "title": "My first table", "width": 960, "height": 540, "fps": 30, "background": "#0f172a" },
  "scenes": [
    {
      "id": "first-table",
      "duration": "4s",
      "background": "#0f172a",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex", "flexDirection": "column",
            "alignItems": "center", "justifyContent": "center",
            "width": "100%", "height": "100%", "gap": "28px"
          },
          "children": [
            { "tag": "h2", "content": "Release checklist", "style": { "color": "#f8fafc", "fontSize": "36px" } },
            {
              "tag": "table",
              "style": {
                "width": "820px",
                "borderCollapse": "collapse",
                "backgroundColor": "#1e293b",
                "borderRadius": "14px",
                "overflow": "hidden",
                "border": "1px solid #334155",
                "color": "#f8fafc",
                "fontSize": "20px"
              },
              "children": [
                {
                  "tag": "thead",
                  "children": [
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "#0284c7" },
                      "children": [
                        { "tag": "th", "content": "Step", "style": { "padding": "14px 20px", "textAlign": "left" } },
                        { "tag": "th", "content": "Status", "style": { "padding": "14px 20px", "textAlign": "left" } }
                      ]
                    }
                  ]
                },
                {
                  "tag": "tbody",
                  "children": [
                    {
                      "tag": "tr",
                      "style": { "backgroundColor": "rgba(56, 189, 248, 0.12)" },
                      "children": [
                        { "tag": "td", "content": "<strong>Build</strong>", "style": { "padding": "14px 20px" } },
                        { "tag": "td", "content": "<span style=\"color:#4ade80;\">done</span>", "style": { "padding": "14px 20px" } }
                      ]
                    },
                    {
                      "tag": "tr",
                      "children": [
                        { "tag": "td", "content": "Tests", "style": { "padding": "14px 20px" } },
                        { "tag": "td", "content": "<span style=\"color:#fbbf24;\">running</span>", "style": { "padding": "14px 20px" } }
                      ]
                    }
                  ]
                },
                {
                  "tag": "tfoot",
                  "children": [
                    {
                      "tag": "tr",
                      "children": [
                        { "tag": "td", "content": "2 steps", "attrs": { "colspan": 2 }, "style": { "padding": "12px 20px", "textAlign": "center", "color": "#94a3b8" } }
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

```bash
./target/debug/j2v frame my-table.json --time 2s -o table.png   # one frame → PNG
```

Four things in that snippet are doing most of the work, and each is explained below:

| Snippet | Why |
|---|---|
| `"width": "820px"` on the table | Without a width the table shrink-wraps to its content; a width gives you control over column sizes. |
| `"borderCollapse": "collapse"` | Removes the 2px gaps between cells (HTML's default is `separate`). |
| `"borderRadius"` + `"overflow": "hidden"` | The "card" look: rounded corners that clip the grid. |
| `"padding": "14px 20px"` on every cell | The HTML default is **1px**. Cells look cramped without padding. |

## 2. The mental model (30 seconds)

A table is a **grid of columns** derived from its rows:

```
table
├── caption          (optional) — a title above or below the grid
├── colgroup / col   (optional) — column widths
├── thead            (optional) — header rows
│   └── tr
│       └── th / td
├── tbody            (optional) — body rows
│   └── tr
│       └── th / td
└── tfoot            (optional) — footer rows
    └── tr
        └── th / td
```

Rules that explain almost everything:

1. **Columns come from rows, not the other way round.** The first cell of a row lands in column 1, the next in column 2, and so on. A cell with `colspan: 2` takes two of them; a cell above it with `rowspan: 3` keeps its column busy for three rows.
2. **Sections are optional and only organize rows.** `thead` always draws first and `tfoot` always draws last, wherever you put them in the JSON. Rows may also sit directly under `table`.
3. **Cell text lives in `content`; other nodes are block content** and stack below the text.
4. **The browser's defaults apply.** `td`/`th` get 1px padding, cells are 2px apart, `th` is bold and centered, and everything is vertically centered in its row.

## 3. HTML user-agent defaults

Reproduced exactly, so a project looks the same here as in the JS (browser) renderer:

| Property | UA value | Consequence |
|---|---|---|
| `th, td` padding | `1px` | Set `padding` per cell for anything readable. |
| `border-collapse` | `separate` | ⇒ `border-spacing: 2px`: half a gap outside the grid, a full gap between cells. |
| `th` font-weight | `700` (bold) | Overridden by an explicit `fontWeight` on the cell. |
| `th` text-align | `center` | **Headers center by default** while `td` cells follow the inherited `text-align` (left, or the table/ancestor's value). Set `textAlign` on the `th` to match your data. |
| `vertical-align` | `middle` | Cell content is centered in its row. |
| font size / color / weight | inherited | Inherited from the nearest ancestor: `table → section → row → cell`. The root is 16px / 400 / white (or `meta.rootColor`). A table is a cascade boundary: it inherits from its parent and then passes its computed text style down to its cells. |

## 4. Structure rules

| Tag | Role |
|---|---|
| `table` | The grid container. Owns `width`, `height`, `borderCollapse`, `borderSpacing`, `tableLayout`, `captionSide`, background/border/radius/shadow. |
| `thead` / `tbody` / `tfoot` | Row groups. Can set a background or border; rows inherit typography from them. |
| `tr` | One row. Owns `height`, background/border, animation and timing. |
| `th` / `td` | One cell. `th` is bold + centered by default. |
| `caption` | Table title. `captionSide: top` (default) or `bottom`. |
| `colgroup` / `col` | Column widths. They are never painted. |

**What is ignored:** a node that is not one of those ten tags and not a cell's block child is skipped, and so are its children (there are no anonymous table objects — put rows inside a section or directly under `table`).

## 5. Cell content

`content` is sanitized inline HTML. These twelve tags survive, everything else is stripped (text is kept):

`strong` `em` `b` `i` `u` `br` `code` `sub` `sup` `mark` `small` `span`

```json
{ "tag": "td", "content": "<strong>Bold</strong> <em>italic</em> <code>x()</code> <mark>hi</mark><br>second line" }
```

- `<span style="color: #4ade80;">…</span>` is the way to color part of a cell. Only `color` is read from the inline `style` attribute — use `<strong>` / `<em>` for weight and slant.
- `<br>` starts a new line inside the cell.
- A cell may also contain **block nodes** (`div`, `img`, …). They are measured and stacked under the cell's text, in document order, and they may nest:

```json
{ "tag": "td", "style": { "padding": "14px" }, "children": [
    { "tag": "div", "content": "Title", "style": { "fontSize": "18px", "color": "#38bdf8" }, "children": [
        { "tag": "div", "content": "sub-line", "style": { "fontSize": "16px", "color": "#94a3b8" } }
    ]}
]}
```

Inside a cell, blocks form a simple vertical stack: give them `width`/`height` if you need specific sizes (flex/grid layout inside a cell is not run — it just stacks).

A cell may also hold **another `<table>`**. The nested grid runs the same algorithm, sizes itself from its own `width` (or its content), and makes the parent column wide enough to hold it:

```json
{ "tag": "td", "style": { "padding": "10px" }, "children": [
    { "tag": "table", "style": { "width": "200px", "borderCollapse": "collapse" }, "children": [
        { "tag": "tr", "children": [
            { "tag": "td", "content": "in1", "style": { "padding": "8px" } },
            { "tag": "td", "content": "in2", "style": { "padding": "8px" } }
        ]}
    ]}
]}
```

## 6. Style reference

### Units

Every length accepts **pixels** (`"18px"` or `18`), a **percentage** (`"50%"` on properties that document length/percent), or a **relative unit**:

| Unit | Resolves against |
| :--- | :--- |
| `em` | The cell's computed `fontSize` (inherited from the table unless overridden) |
| `rem` | `meta.rootFontSize`, default **16px** |
| `vh` / `vw` | Project canvas height / width |
| `vmin` / `vmax` | The smaller / larger canvas dimension |

Relative units are resolved before table layout, so column sizing and cell padding see pixels. `ch`, `ex`, `pt`, `pc`, `cm`, `mm`, and `in` are **not** supported and fail fast with the exact property path:

```
Project parsing error: Validation error: scenes[0].nodes[0].children[1].style.padding:
  "1ch" uses "ch", which the engine cannot resolve — use px, %, em, rem, vh, vw, vmin, vmax, or a plain number
```

Set `meta.rootFontSize` (number or pixel string) when your design uses a root size other than 16px, and `meta.rootColor` to change the inherited base text color (default white).

### On `<table>`

| Style | Values | Effect |
|---|---|---|
| `width` | length / percent / auto | A definite width drives the column distribution; `auto` shrink-wraps to the content (never wider than the parent). |
| `height` | length / percent | Minimum height — the extra space is spread over the rows. Omit it and the grid hugs its rows. |
| `borderCollapse` | `collapse` \| `separate` | See §8. |
| `borderSpacing` | length | Gutter between cells (and half outside the grid). Default `2px`. |
| `tableLayout` | `auto` \| `fixed` | See §7. |
| `captionSide` | `top` \| `bottom` | Where `<caption>` sits. Default `top`. |
| `padding`, `border`, `borderRadius`, `backgroundColor`, `background` (gradient), `boxShadow`, `overflow` | — | The table box around the grid. |
| `color`, `fontFamily`, `fontSize`, `fontWeight`, `textAlign`, `verticalAlign`, `lineHeight`, … | — | Inherited by every cell unless the cell overrides it. |

### On `<tr>` and on sections

| Style / attr | Effect |
|---|---|
| `height` (style or `height` attr) | Row height floor. |
| `backgroundColor`, `background`, `border` (e.g. `borderBottom`) | Painted behind the cells across the full grid width — the zebra-stripe / rule pattern. |
| `animationIn` / `animationOut` / `start` / `end` | Row animation and timing (§9). |

### On `<th>` / `<td>`

| Style | Values | Effect |
|---|---|---|
| `width` (or `width` attr) | length / percent | Preferred width. Acts as a **minimum** in auto layout, exact in fixed layout. |
| `height` | length | Content height (the row still grows to the tallest cell). |
| `padding` | 1–4 values | `"8px"`, `"18px 24px"`, `"4px 8px 12px"`, `"1px 2px 3px 4px"`. Longhands (`paddingTop`, …) win. |
| `textAlign` | `left` \| `center` \| `right` \| `justify` | Horizontal placement of the content. Also the legacy `align` attr. |
| `verticalAlign` | `top` \| `middle` \| `bottom` \| `baseline` | Vertical placement. `sub`, `super`, `text-top`, `text-bottom` behave as `baseline` (CSS does not allow them on cells). Also the legacy `valign` attr. |
| `backgroundColor`, `background`, `border`, `borderRadius`, `overflow` | — | Per-cell chrome. `overflow: hidden` clips content to the cell's rounded box. |
| `opacity`, `transform`, `filter`, `animationIn`, `animationOut` | — | Per-cell animation, on top of the row's. |
| `color`, `fontSize`, `fontFamily`, `fontWeight`, `fontStyle`, `lineHeight` | — | Per-cell typography (overrides inheritance). |

### On `<colgroup>` / `<col>`

```json
{ "tag": "colgroup", "children": [
    { "tag": "col", "style": { "width": "120px" } },
    { "tag": "col", "style": { "width": "30%" } },
    { "tag": "col", "attrs": { "span": 2 } }
]}
```

Column widths are **minimums** in auto layout and exact in fixed layout (CSS 2.1 §17.3). A `colgroup` width applies to every `col` inside it; `span` repeats an entry across columns; percentages resolve against the table width.

## 7. How widths are decided

**`tableLayout: auto` (default)** — for each column, the engine measures every cell's:

- **min-content width** — the widest single word (the narrowest the column may get);
- **max-content width** — the whole text on one line (the width it *asks* for).

Padding and borders are added on top, `colspan` cells share their requirement across the columns they span, and `<col>` widths raise the minimum. Then:

- Table wider than the sum of the max-content widths ⇒ the **surplus goes to the columns that can grow**, in proportion to `max − min`.
- Table narrower ⇒ columns shrink proportionally, never below min-content.
- `width: auto` ⇒ the table is as wide as its content needs, clamped to the parent.

> **"Why is my other column so narrow?"** Because its content cannot wrap. A column of single words has `min-content == max-content`, so it gets **no** surplus — the same rule browsers follow. Fix it by adding a `<colgroup>` width, a wider table, or by giving the cell text a space so it can wrap.

**`tableLayout: fixed`** — content is ignored for sizing: `<col>`/`<colgroup>` widths first, then the first row's cell widths (a `colspan` shares its width over the spanned columns), and whatever is left is split evenly. Long text wraps instead of widening the column.

## 8. Borders: the two models

- **`separate` (HTML default)** — every cell draws its own border with `border-spacing` gutters between them. Good for spreadsheets with visible grid lines.
- **`collapse`** — no gaps, adjacent cell borders touch. Combine with `borderRadius` + `overflow: hidden` for a modern card.

In `collapse` mode each cell still paints its own edges, so keep cell borders consistent (the classic "which border wins" conflict resolution is not implemented).

## 9. Animation and timing

`animationIn`, `animationOut`, `start` and `end` work on rows **and** on cells, exactly like any other node:

```json
{ "tag": "tr", "start": "1.4s", "animationIn": { "preset": "fadeInLeft", "duration": "0.4s" },
  "style": { "backgroundColor": "rgba(56,189,248,0.12)" }, "children": [ … ] }
```

- A row's opacity/transform wraps the cells inside it (that is what animating a `<tr>` does in the DOM); cells can animate on top.
- A row whose `start` has not been reached **does not exist yet**: it takes no grid slot, no row height and no column width, and the table's box shrinks to the rows that are present. A staggered table therefore grows row by row instead of showing an empty frame.

## 10. Recipes

**Zebra stripes** — alternate a background on every other row:

```json
{ "tag": "tr", "style": { "backgroundColor": "rgba(255,255,255,0.04)" }, "children": [ … ] }
```

**Highlight one row** — same mechanism, stronger color; combine with `animationIn` to draw attention.

**Right-aligned numbers** — `{ "tag": "td", "style": { "textAlign": "right" } }`; add `"fontVariantNumeric": "tabular-nums"` so digits line up.

**Status chips** — a cell with its own background and radius:

```json
{ "tag": "td", "style": { "padding": "6px 12px", "backgroundColor": "#14532d", "color": "#4ade80", "borderRadius": "999px", "textAlign": "center" } }
```

**Table title** — `<caption>`; it never overlaps the grid and centers itself unless you set `textAlign`.

**Fixed dashboard grid** — `tableLayout: fixed` + `<colgroup>` keeps columns identical frame to frame, which matters when values animate.

## 11. Using it from the CLI

```bash
# One frame at a given time
./target/debug/j2v frame project.json --time 29s -o table.png

# Contact sheet across the whole project
./target/debug/j2v strip project.json -n 8 --columns 4 -o strip.png

# Scene boundaries and durations (to pick a timestamp)
./target/debug/j2v duration project.json

# Resolved timeline: resolved start/end per node — handy for row timing
./target/debug/j2v inspect project.json

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: layout is pure geometry plus shaped-text measurement (memoized), so the same timestamp renders byte-identical pixels on every run. Scene layout is computed once and reused for every frame.

## 12. Parity with the JS renderer

Matches the browser/JS behavior for: the ten tags, nested tables, `colspan`/`rowspan` occupancy, auto and fixed column algorithms, surplus distribution, row-height and rowspan growth, `thead`/`tfoot` ordering, the UA defaults in §3, the twelve safe inline tags, legacy `align`/`valign`/`width`/`height`/`border` attributes, captions, and per-row/per-cell animation and timing.

Deliberate differences:

| Area | Difference |
|---|---|
| Border conflicts | No "wider border wins" resolution in `collapse` mode; each cell paints its own edges. |
| Anonymous boxes | A stray node inside a table (e.g. a `div` between two rows) is skipped instead of being wrapped in an implicit row/cell. |
| Cell block children | Vertical stack only — flex/grid inside a cell is not run. |
| Empty slots | A row with fewer cells than the header leaves the extra grid slots unpainted (nothing to draw there), same as a browser. |
| `visibility: collapse` | Not implemented on rows/columns. |
| Font sizes | Cells inherit the engine's 20px default instead of the browser's 16px, so projects should set `fontSize` explicitly. |

## 13. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Project won't load: "data did not match any variant of untagged enum" | A style value the engine cannot parse. Modern messages name the path and the offending unit (see §6 Units); older builds pointed nowhere — check `ch`/`ex`/`pt`/`cm` values. |
| Table invisible / zero height | No `width` **and** nothing measurable to size it. Give it a `width`, or text/sized children in the cells. |
| Everything crammed against the borders | Cells have the 1px UA padding — set `padding` per cell. |
| 2px gaps you did not want | That is `border-collapse: separate`, the HTML default. Set `"borderCollapse": "collapse"`. |
| Header text not above the data | It is centered by default while data is left-aligned. Set `textAlign` on the `th`. |
| A column is much narrower than its siblings | Its content cannot wrap, so it gets no surplus width. Add a `<colgroup>` width, a wider table, or wrappable text (§7). |
| An extra empty column appeared | A row under a `rowspan` carried the full cell count. A spanned column is already occupied, so those rows hold one cell fewer. |
| A row with fewer cells than the header has empty gaps at the right | Correct — missing cells are not cells. Add a `td` (even with empty content) to paint that slot. |
| `colspan` / `rowspan` ignored | Values must be numeric (`2` or `"2"`); names are matched case-insensitively. Spans larger than the grid are clamped. |
| Rounded corners not clipping the header | `borderCollapse: collapse` + `borderRadius` + `overflow: hidden` on the **table**. |
| Empty gap where rows should appear | Those rows have a `start` in the future — the table only draws the rows that are active. |
| Cell text overlapping the next row | Fixed by the second measurement pass; if you hit it, file the cell text and the table width. |
| `<span style="font-weight:bold">` had no effect | Inline `style` on a span only honors `color`; use `<strong>`. |
| Cell text or `<div>` disappeared | Tags outside the twelve-tag allowlist are stripped from `content`; use child nodes for block content. |

## 14. Glossary

| Term | Meaning |
|---|---|
| **UA default** | The value a browser applies when you do not set it (here: 1px cell padding, 2px `border-spacing`, bold centered `th`, centered `vertical-align`). |
| **min-content width** | Width of the widest single word — how narrow a column may become. |
| **max-content width** | Width of the text on one line with no wrapping — how wide a column wants to be. |
| **colspan / rowspan** | Number of grid columns / rows a cell occupies. |
| **cell padding** | Space inside a cell between its text and its border. |
| **border-spacing** | Gap between neighbouring cells (`separate` model only). |
| **surplus width** | Table width minus the sum of the columns' max-content widths; distributed to the columns that can grow. |