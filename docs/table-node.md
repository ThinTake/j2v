# Table Node

Real HTML table layout in the Rust (`j2v`) engine: `table`, `thead`, `tbody`, `tfoot`, `tr`, `th`, `td`, `caption`, `colgroup`, `col`, with `colspan`/`rowspan`, auto and fixed column sizing, both border models, captions and per-row animation. Behavioral port of the TypeScript `<table>` node family (`packages/core/src/nodes/table.ts`) — the TS node creates actual `HTMLTableElement`s and lets the browser run the table algorithm; this port reimplements that algorithm (CSS 2.1 §17.5) for the offline Skia renderer.

- Example project: `examples/table-node-demo.json` (scenes `benchmark`, `spans`, `separate-spacing`, `fixed-layout`, `auto-width`, `cell-content`, `staggered-rows`)
- Implementation: `crates/j2v-render/src/table_node.rs` (`layout_table`, `measure_table`, `render_table_node`, `sanitize_content`, `measure_text`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"table"` arm + shared `eval_node_anim`), `crates/j2v-render/src/layout_bridge.rs` (table measure callback), `crates/j2v-types` (`padding` shorthand + table style props)

## 1. Minimal usage

```json
{
    "tag": "table",
    "style": { "width": "900px", "borderCollapse": "collapse", "fontSize": "20px" },
    "children": [
        {
            "tag": "tr",
            "children": [
                { "tag": "th", "content": "Name" },
                { "tag": "th", "content": "Score" }
            ]
        },
        {
            "tag": "tr",
            "children": [
                { "tag": "td", "content": "J2V" },
                { "tag": "td", "content": "60.0", "style": { "textAlign": "right" } }
            ]
        }
    ]
}
```

Cell content comes from `content`; child nodes of a cell become block content stacked under the text. Sections (`thead`/`tbody`/`tfoot`), `colgroup`/`col` and `caption` are optional — rows may also sit directly under `<table>`.

## 2. HTML user-agent defaults

Reproduced exactly, so a project looks the same here as it does in the JS (browser) renderer:

| Property | UA value | Notes |
|---|---|---|
| `th, td` padding | `1px` | Set `padding` per cell for anything readable. |
| `border-collapse` | `separate` | ⇒ `border-spacing: 2px` (half a gap outside the grid, one gap between cells). |
| `th` font-weight | `700` (bold) | Overridden by an explicit `fontWeight` on the cell. |
| `th` text-align | `center` | `td` inherits `text-align` from the table. |
| `vertical-align` | `middle` | Inherited from the table (`td, th { vertical-align: inherit }`). |
| font size / color | engine defaults (20px, white) | Inherited down `table → section → row → cell`. |

## 3. Style reference

### Table

| Style | Values | Effect |
|---|---|---|
| `width` | length / percent / `auto` | Definite width drives the column distribution; `auto` shrink-wraps to max-content (clamped to the parent). |
| `height` | length / percent | Minimum height — extra space is distributed over rows. Omitted ⇒ the grid hugs its rows. |
| `borderCollapse` | `collapse` \| `separate` | `collapse` removes all cell spacing (see §6). |
| `borderSpacing` | length | Gutter between cells (and half outside the grid) in `separate` mode. Default `2px`. |
| `tableLayout` | `auto` \| `fixed` | `fixed` sizes columns from `<col>` widths and the first row only (§5). |
| `captionSide` | `top` \| `bottom` | Where `<caption>` sits. Default `top`. |
| `padding`, `border`, `borderRadius`, `backgroundColor`, `background` (gradient), `boxShadow`, `overflow` | — | The table box, drawn around the grid. |
| `color`, `fontFamily`, `fontSize`, `fontWeight`, `textAlign`, `verticalAlign`, `lineHeight`, … | — | Inherited by every cell unless the cell sets its own. |

### Row (`tr`) / section (`thead`, `tbody`, `tfoot`)

| Style / attr | Effect |
|---|---|
| `height` (style or `height` attr) | Row height floor. |
| `backgroundColor`, `background`, `border` (e.g. `borderBottom`) | Painted behind the cells, across the full grid width — the classic zebra/rule pattern. |
| `animationIn` / `animationOut` / `start` / `end` | Row-level animation and timing (§7). |

### Cell (`td`, `th`)

| Style | Effect |
|---|---|
| `width` (or `width` attr) | Preferred width; acts as a **minimum** for the column in auto layout, an exact width in fixed layout. |
| `height` | Content height (the row still grows to the tallest cell). |
| `padding` | Shorthand, 1–4 values: `"8px"`, `"18px 24px"`, `"4px 8px 12px"`, `"1px 2px 3px 4px"`. Longhands (`paddingTop`, …) override it. |
| `textAlign` / `verticalAlign` | Horizontal / vertical placement of the content box. Also settable with the legacy `align` / `valign` attrs. |
| `backgroundColor`, `border`, `borderRadius`, `overflow`, `opacity`, `transform`, `filter`, `animationIn` | Standard cell styling; `overflow: hidden` clips content to the cell's rounded box. |
| `color`, `fontSize`, `fontWeight`, `fontFamily` | Per-cell typography (overrides inheritance). |

### Attributes

| Attr | Applies to | Effect |
|---|---|---|
| `colspan`, `rowspan` | `td`, `th` | Grid spans. Attribute names are matched case-insensitively, so `colSpan` works too. |
| `width`, `height` | `td`, `th`, `tr`, `table` | Legacy presentational sizing — pixels, or `%` when written as `"50%"`. |
| `align`, `valign` | `td`, `th` | Legacy `text-align` / `vertical-align`. |
| `span`, `width` | `col`, `colgroup` | How many columns the entry covers and their width. |
| `scope`, `headers`, `abbr` | `th`, `td` | Accessibility metadata — accepted and ignored (no visual effect, same as a browser without AT). |

### `<colgroup>` / `<col>`

```json
{ "tag": "colgroup", "children": [
    { "tag": "col", "style": { "width": "120px" } },
    { "tag": "col", "style": { "width": "30%" } },
    { "tag": "col", "attrs": { "span": 2 } }
]}
```

Column widths are **minimums** in auto layout and exact in fixed layout, matching CSS 2.1 §17.3. `<colgroup>` widths apply to every `col` inside it; `span` repeats an entry across columns.

## 4. Cell content

`content` is sanitized HTML: only `strong`, `em`, `b`, `i`, `u`, `br`, `code`, `sub`, `sup`, `mark`, `small`, `span` survive (the TS allowlist). Anything else — `<div>`, `<a>`, `<marquee>`, `<script>` — is stripped, text kept.

```json
{ "tag": "td", "content": "<strong>Bold</strong> <span style=\"color:#4ade80;\">green</span><br>second line" }
```

A cell may also contain child nodes (`div`, `img`, …). They are measured and stacked as blocks under the cell's text, in document order.

## 5. Column sizing

**`auto` (default)** — per column, the widest min-content and max-content of its cells (shaped text + padding + borders); spanning cells spread their requirement over the spanned columns. Then:

- definite table `width` wider than the sum of max-content ⇒ the surplus goes to columns proportionally to `max − min` (a column that cannot wrap gets nothing — exactly what browsers do);
- narrower ⇒ proportional shrink, never below min-content;
- `width: auto` ⇒ the grid is max-content wide, clamped to the parent.

**`fixed`** — content is ignored for sizing: `<col>`/`<colgroup>` widths first, then the first row's cell widths (`colspan` divided across the spanned columns), and whatever is left is split evenly.

Row heights come from the tallest cell; a row-spanning cell that needs more room grows the rows it covers (extra height lands on the last spanned row).

## 6. Border models

- `separate` (default) — each cell draws its own border, with `border-spacing` gutters; half a gap sits outside the grid.
- `collapse` — no spacing, adjacent cell borders meet, and the table's own border/radius still draws around the grid. Border-conflict resolution (wider-wins) is *not* implemented: each cell paints its own edges, so set consistent borders on all cells.

## 7. Animation and timing

`animationIn`/`animationOut`/`start`/`end` work on rows **and** cells, exactly as on any other node — a row's opacity/transform wraps the cells it contains (the browser's behavior), and cells may animate independently on top.

A `tr` whose `start` has not been reached does not exist yet: it takes no grid slot, no row height, no column width, and the table's own box shrinks to the rows that are present — so a staggered table grows row by row instead of drawing an empty frame.

## 8. Using the table node from the CLI

```bash
# One frame of the staggered scene, mid-animation
./target/debug/j2v frame project.json --time 29.2s -o table.png

# Contact sheet across every table scene
./target/debug/j2v strip project.json -n 7 --columns 4 -o strip.png

# Scene layout + timing
./target/debug/j2v duration project.json
```

Determinism: layout is pure geometry and shaped-text measurement — the same timestamp renders byte-identical pixels.

## 9. Authoring tips

1. **Set cell padding.** The UA default is 1px; without it a table looks cramped exactly as it does in a browser.
2. **Pin the table width** (`width: "1000px"` or `"100%"`) when you want predictable columns; auto width shrink-wraps to content.
3. **Give columns room** with `<colgroup>` when the surplus-width rule squeezes a narrow column — a column whose text cannot wrap never grows.
4. **Rows under a `rowspan` hold one cell fewer**, because the spanned column is occupied. Writing the full cell count silently creates an extra grid column (same as HTML).
5. **`borderCollapse: collapse` + `borderRadius` + `overflow: hidden`** is the standard "card" look for a table.
6. **Long text wants `tableLayout: fixed`** — with fixed columns the cell wraps instead of stretching the column.

## 10. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Text squashed / one word per line | Column narrower than its content: set `<colgroup>` widths or a table `width`. |
| Extra empty column appears | Rows under a `rowspan` carried the full cell count — a spanned column is already occupied (§9.4). |
| Spurious wrap of a single character | Fixed by the +1px measurement slack; if it recurs, file the cell text and font size. |
| Empty box where rows should appear | Rows have a `start` in the future — the table is drawn around the rows that are active. |
| Table collapses to zero height | No explicit `width` **and** no measurable content (text-bearing cells or sized children). Give it a `width` or content. |
| `colspan`/`rowspan` ignored | Attribute names are matched case-insensitively; values must be numeric (`"2"` or `2`). Out-of-range spans are clamped to the grid. |
| `<script>` in cell content | Stripped by the sanitizer; only the 12 safe inline tags render. |
| Cell content spills past its border | `overflow: hidden` on the cell clips to the cell's rounded box. |