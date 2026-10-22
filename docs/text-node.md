# Text Node

Headlines, body copy and inline formatting in the Rust (`j2v`) engine. You write `h1`–`h6`, `p`, `span` and friends with `content` plus `style`, mix inline HTML (`<b>`, `<sup>`, `<code>`, …) into the text, and the engine shapes it with HarfBuzz and paints it with Skia — including BiDi, emoji, CJK fallbacks, decorations, shadows, outlines, gradient fills and typewriter/typing reveals.

The TypeScript version of this node creates real DOM elements and lets the browser do the layout; this port reimplements the text pipeline (`crates/j2v-render/src/text.rs`) so it renders offline, frame by frame, byte-identically for the same timestamp.

- Example project: `examples/text-showcase-test.json` (12 scenes × 10s: `scene_alignments`, `scene_rtl`, `scene_text_styles`, `scene_mono_inline`, `scene_pre_block`, `scene_sub_sup`, `scene_headings`, `scene_decorations`, `scene_effects`, `scene_spacing_transform`, `scene_wrap_clamp`, `scene_animations`)
- Implementation: `crates/j2v-render/src/text.rs` (`create_rich_paragraph`, `parse_segments`, `build_rich_content`, `render_cached_paragraph_or_create`, `draw_mono_pills`, `draw_manual_overline`)
- Wiring: `crates/j2v-render/src/painter.rs` (text arm + `typing`/`typewriter` handling + stroke dual-pass), `crates/j2v-render/src/layout_bridge.rs` (text measurement for layout)

---

## 1. Quick start

Copy this whole file to `my-text.json` and run the last line. It renders a headline with an inline code pill, a sup tag and a colored span:

```json
{
  "version": "1.0",
  "meta": { "title": "My first text", "width": 960, "height": 540, "fps": 30, "background": "#0b0f19" },
  "scenes": [
    {
      "id": "hello",
      "duration": "4s",
      "background": "#0b0f19",
      "nodes": [
        {
          "tag": "div",
          "style": {
            "display": "flex", "flexDirection": "column",
            "alignItems": "center", "justifyContent": "center",
            "width": "100%", "height": "100%", "gap": "20px", "padding": "40px"
          },
          "children": [
            { "tag": "h1", "content": "Ship it with <code>j2v render</code>",
              "style": { "color": "#ffffff", "textAlign": "center" } },
            { "tag": "p", "content": "E = mc<sup>2</sup> and H<sub>2</sub>O, with <span color=\"#38bdf8\">color tokens</span>",
              "style": { "color": "#94a3b8", "fontSize": "28px", "textAlign": "center" } }
          ]
        }
      ]
    }
  ]
}
```

```bash
./target/debug/j2v frame my-text.json --time 2s -o text.png   # one frame → PNG
```

Three things in that snippet are doing most of the work:

| Snippet | Why |
|---|---|
| `"tag": "h1"` vs `"tag": "p"` | The tag picks browser UA size/weight defaults (§3). Override everything with `style`. |
| `content` with `<code>`, `<sup>`, `<span color>` | Inline HTML (§4). Only allowlisted tags render; the rest shows literally. |
| `"textAlign": "center"` | Alignment is inherited; set it on a container and descendants follow (§5). The default is `left`. |

## 2. The mental model (30 seconds)

A text node is a **shaped paragraph**:

```
{ tag, content, style }  →  transform → inline spans → shape → layout → paint
```

1. **Tag** applies the browser UA declarations (h1 is `2em`/700, p inherits, root is 16px/400).
2. **`content`** is the text. Inline `<tags>` inside it change spans mid-line.
3. **`style`** controls the whole paragraph (size, color, spacing, alignment, effects).
4. The engine shapes with HarfBuzz (ligatures, BiDi, emoji/CJK fallback), lays out at the node's box width (wrapping, clamp, balance), caches the result, and paints pills, decorations, shadows and shifted runs.

Rules that explain almost everything:

1. **Text comes from `content`, never children.** Child nodes of a text tag are layout children, not text.
2. **One node = one paragraph.** Need three lines with different sizes? Use three nodes.
3. **Inline tags only restyle — they never break layout.** `<b>`, `<sup>`, `<code>` change the run under them; `<br>` is the only tag that breaks a line.
4. **Unknown tags show literally.** `<foo>` renders as the text `<foo>`, so sample code with generics (`x < y`) is safe — except a `<` that opens a *known* tag name, which parses as formatting.

## 3. Node tags and defaults

| Tag | UA `font-size` | UA `font-weight` | Notes |
|---|---|---|---|
| `h1` | `2em` (32px at root 16) | 700 | Page hero |
| `h2` | `1.5em` (24px) | 700 | Section title |
| `h3` | `1.17em` (18.72px) | 700 | Card title |
| `h4` | `1em` (16px) | 700 | |
| `h5` | `0.83em` (13.28px) | 700 | |
| `h6` | `0.67em` (10.72px) | 700 | Eyebrow-adjacent |
| `p` | inherit | inherit | Body copy |
| `text`, `span`, `div` | inherit | inherit | Generic runs (any other non-special tag with `content` also renders as text) |
| `li` | inherit | inherit | List item (no bullets drawn — add your own `• `) |
| `strong`, `b` | inherit | 700 | Standalone strong (use `<strong>` inline instead) |
| `em`, `i` | inherit | inherit | Italic slant; standalone em (use `<em>` inline instead) |
| `code` | inherit | inherit | Standalone code (use `<code>` inline instead; the `code` *node* with highlighting is a different node — see `code-node.md`) |

These are **UA stylesheet declarations**, applied by the same cascade as everything else:

```
own style  >  UA tag declaration  >  inherited value  >  root default (16px / 400 / meta.rootColor or white)
```

Heading sizes are relative to the **parent's computed size**, exactly like the browser: inside a `fontSize: "40px"` container, `h1` is 80px and `h2` is 60px. `p`, `div`, `span`, `text`, and `li` inherit the parent's size and weight. `th` defaults to weight 700 (see `table-node.md`).

`fontSize` accepts px (`"28px"` or `28`), percentages, and relative units; `%`/`em` inside `fontSize` resolve against the parent font size. When `fontSize` is omitted the computed size is inherited (headings multiply it by the ratios above), and that computed size is the `em` base for other properties — for example, `paddingTop: "1em"` on an `h1` at the root is 32px. `fontWeight` accepts 100–900 or `bold`/`normal`.

Text properties inherit: `color`, `fontFamily`, `fontSize`, `fontWeight`, `fontStyle`, `lineHeight`, `letterSpacing`, `wordSpacing`, `textAlign`, `direction`, `textTransform`, `fontVariantNumeric`, `fontFeatureSettings`, `textShadow`, `whiteSpace`, `wordBreak`, `overflowWrap`, and `visibility`. Set them on a container once instead of repeating them on every child.

## 4. Inline tags reference

Every tag below works inside any text `content`, nestable, case-insensitive, with optional `color="…"` / `style="color: …"` for a tint:

| Tag | Aliases | Effect |
|---|---|---|
| `<b>`, `<strong>` | — | Bold |
| `<i>`, `<em>` | — | Italic slant |
| `<u>` | — | Underline (solid, current color) |
| `<s>`, `<del>`, `<strike>` | — | Line-through |
| `<mark>` | — | Golden highlight + bold |
| `<small>` | — | 0.75× size, compounds per nesting level |
| `<sup>` | — | Raised 0.33em, 0.75× size (§6) |
| `<sub>` | — | Lowered 0.33em, 0.75× size (§6) |
| `<span>` | — | Color tint only: `<span color="#f43f5e">Red</span>` |
| `<code>`, `<samp>`, `<tt>` | `samp`, `tt` | Monospace 0.9× + slate pill behind the run |
| `<kbd>` | — | Monospace 0.85× + bold + stronger pill |
| `<pre>` | — | Monospace full-size, newlines preserved, no pill |
| `<br>` | `<br/>` | Line break |

```json
{ "tag": "p", "content": "<b>Bold</b> <i>italic</i> <u>under</u> <s>struck</s> <mark>marked</mark> <small>small</small> x<sup>2</sup> H<sub>2</sub>O <code>code()</code> <kbd>Ctrl</kbd>" }
```

Notes:

- **Only `color` is read from an inline `style` attribute** (`<span style="color:#4ade80;">`). `font-weight:bold` inside a span does nothing — use `<strong>`.
- **Pills** (`code`/`kbd`) are rounded post-layout highlights that scale with font size; `pre` is pill-less.
- **`<pre>` keeps literal `\n`** inside `content`; everywhere else newlines in `content` also break lines (use `<br>` to be explicit).
- **Unclosed tags extend to end of text.** `<b>bold to the end` renders bold to the end, no error.

## 5. Style reference

### Typeface

| Style | Values | Effect |
|---|---|---|
| `fontFamily` | string | First-choice family; falls back through Google Sans → sans-serif → emoji → CJK → DejaVu/Liberation. `"monospace"`/`"ui-monospace"`/`"Noto Sans Mono"` select the mono stack. |
| `fontSize` | length | Point size. Accepts px (`"28px"` or `28`), percentage, `em`, `rem`, and viewport units. `em`/`%` resolve against the parent font size; omit it to inherit. |
| `fontWeight` | 100–900, `bold`, `normal` | Mapped to Skia weights; then `bolder`→900, `lighter`→300. Inherited when omitted. |
| `fontStyle` | `italic` \| `oblique` \| `normal` | Slant. Italic and oblique render the same slant. Inherited. |
| `color` | color string | Base text color. Inherited; root defaults to white or `meta.rootColor`. |
| `opacity` | 0–1 | Whole-node fade (composited layer). |

### Spacing and case

| Style | Values | Effect |
|---|---|---|
| `letterSpacing` | px number | Tracking, applied by Skia. Negative tightens. |
| `wordSpacing` | px number | Extra space between words. |
| `lineHeight` | number (multiplier) | `1.0` cramped, `1.8` editorial. Overrides the font's metrics. |
| `textTransform` | `uppercase` \| `lowercase` \| `capitalize` | Applied before shaping (affects measurement too). |
| `fontVariantNumeric` | `tabular-nums` \| `proportional-nums` \| `oldstyle-nums` \| `lining-nums` \| `ordinal` \| `slashed-zero` … | OpenType figure variants. `tabular-nums` aligns prices and counters. |
| `fontFeatureSettings` | `"tnum 1, smcp 1"` | Raw OpenType features (`tag [value]`, comma-separated). |
| `baselineShift` | px number | Shifts the whole laid-out paragraph: positive raises, negative lowers. Paint-time (layout box unchanged). |

### Alignment and direction

| Style | Values | Effect |
|---|---|---|
| `textAlign` | `left` \| `center` \| `right` \| `justify` | Paragraph alignment. Inherited; default `left`. |
| `direction` | `rtl` \| `ltr` | Base direction for BiDi (Arabic/Hebrew + `textAlign: right`). Inherited; default `ltr`. |

### Decoration, shadow, outline

| Style | Values | Effect |
|---|---|---|
| `textDecoration` | `underline` \| `line-through` \| `overline` \| `none` | Whole-paragraph line. `none` clears even `<u>` spans. |
| `textDecorationStyle` | `solid` \| `double` \| `dotted` \| `dashed` \| `wavy` | Line pattern (default `solid`). |
| `textDecorationColor` | color string | Line color (default: text color). |
| `textDecorationThickness` | multiplier number | Line weight multiplier (≈ fontSize/14 × value). `3.0` is poster-thick. |
| `textShadow` | `"0 4px 12px rgba(0,0,0,0.9)"` | Comma-separated `x y blur color` shadows, stacked. |
| `textStroke` | `"2px #38bdf8"` | Outline pass drawn under the fill (dual-pass). Also `textStrokeWidth` + `textStrokeColor` separately. |

### Fill

| Style | Values | Effect |
|---|---|---|
| `background` + `backgroundClip: "text"` | gradient string | Gradient-filled glyphs, e.g. `"linear-gradient(to right, #38bdf8, #c084fc)"`. |

### Wrapping and truncation

| Style | Values | Effect |
|---|---|---|
| `whiteSpace` | `nowrap` | One line, no wrapping (overflows the box — pair with `textOverflow: ellipsis` or an `overflow: hidden` parent). |
| `textWrap` | `nowrap` \| `balance` \| `pretty` | `nowrap` = same as above; `balance`/`pretty` re-break headlines to avoid orphans. |
| `textOverflow` | `ellipsis` | Appends `…` when clamped. Needs `lineClamp` (multi-line) or `whiteSpace: nowrap` (single-line). |
| `lineClamp` (alias `maxLines`) | int | Max laid-out lines, e.g. `2` for teaser cards. |

### Units

Lengths accept **px** (`"28px"` or `28`), **percentages**, and **relative units** (`em`, `rem`, `vh`, `vw`, `vmin`, `vmax`). Relative units resolve once in the computed-style pass:

- `fontSize` resolves `em` and `%` against the **parent** font size.
- Other `em` lengths use the node's own computed `fontSize`. When `fontSize` is omitted, the computed size is inherited (headings multiply the parent size by the UA ratios in §3); at the root that is 16px.
- `rem` uses `meta.rootFontSize` (default **16px**).
- Viewport units use `meta.width` / `meta.height`, with `vmin`/`vmax` choosing the smaller/larger.

`ch`, `ex`, `pt`, `pc`, `cm`, `mm`, and `in` are rejected at load with the exact property path — see `table-node.md` §6.

## 6. Subscript and superscript

`<sup>` raises its run 0.33em and shrinks it to 0.75×; `<sub>` lowers it the same amount. Shifts **accumulate** when nested (`a<sup>b<sup>c</sup></sup>` climbs twice) and sizes **compound** (0.75²). A `<sup>` directly inside `<sub>` (or vice versa) nets to ~zero shift and stays on the baseline, still shrunk.

Implementation note: Skia's paragraph engine ignores `TextStyle` baseline shift entirely (verified: ±200 lays out identically), so shifted runs are shaped as their own single-line paragraphs and slotted into the base paragraph through baseline-aligned placeholders. Consequences, all verified:

- Line breaking, alignment and BiDi come from the base paragraph — wrapping and RTL behave.
- A very long shifted run does not wrap mid-run (it breaks *between* runs like normal).
- `<code>` pills inside a shifted run travel with it (pill ranges are recorded per paragraph).
- The shrink eats most of the raise at the *top* edge — like browsers, the tell is the run's size and clearance, not a big top offset.

```json
{ "tag": "p", "content": "E = mc<sup>2</sup> · H<sub>2</sub>O · 1<sup>st</sup> · a<sup>b<sup>c</sup></sup>" }
```

## 7. Wrapping, balance and truncation

```json
{ "tag": "p", "content": "Very long headline that must stay on one line",
  "style": { "whiteSpace": "nowrap", "textOverflow": "ellipsis" } }
```

```json
{ "tag": "p", "content": "Long teaser copy…",
  "style": { "lineClamp": 2, "textOverflow": "ellipsis" } }
```

```json
{ "tag": "h2", "content": "Balanced headline avoids orphan words",
  "style": { "textAlign": "center", "textWrap": "balance" } }
```

Grid caveat (browser-consistent): a `nowrap` node reports its full single-line width to layout, so a CSS-grid `1fr` column stretches past the viewport — same as a browser. In the demo the wrap scene is a single flex column with `overflow: hidden` so the nowrap line clips at the card edge.

## 8. Animations

Entrance/exit presets work on text exactly like any other node (`fadeIn`, `fadeInUp/Down`, `slideInLeft/Right/Up/Down`, `zoomIn`, `popIn`, `rotateIn`, `blurIn`, `bounceIn` + `fadeOut…` exits), driven by `animationIn`/`animationOut` with `duration`, `delay`, `distance`, `easing`, plus node `start`/`end` timing:

```json
{ "tag": "h1", "content": "Rise into place", "start": "0.9s",
  "animationIn": { "preset": "fadeInUp", "duration": "0.9s" } }
```

Two text-specific reveals:

```json
{ "tag": "p", "content": "Wipe reveal across the line", "start": "6.3s",
  "animationIn": { "preset": "typewriter", "duration": "2.0s" } }
```

`typewriter` wipes the node with a clip rect (any tag). `typing` reveals character-by-character with a `|` caret — as a preset or as `attrs.typing`:

```json
{ "tag": "p", "content": "Human keystrokes with a caret", "start": "8.0s",
  "animationIn": { "preset": "typing", "duration": "1.6s" } }
```

```json
{ "tag": "p", "content": "Same reveal, attr form", "start": "5s", "duration": "4s",
  "attrs": { "typing": true } }
```

With `attrs.typing`, progress follows the *node lifespan* (`start` + `duration`), so size the window to pace it. (The `code`-node `typing` with human rhythm/seed is a different, richer system — see `code-node.md` §9.)

## 9. Recipes

**Hero + subhead** — `h1` (defaults do the work) over a muted `p`:

```json
[
  { "tag": "h1", "content": "Launch day", "style": { "textAlign": "center" } },
  { "tag": "p", "content": "Everything below <b>folds</b> into place", "style": { "color": "#94a3b8", "fontSize": "28px", "textAlign": "center" } }
]
```

**Price row** — tabular figures so digits align across rows:

```json
{ "tag": "p", "content": "$12,450",
  "style": { "fontSize": "26px", "fontWeight": 700, "textAlign": "right", "fontVariantNumeric": "tabular-nums" } }
```

**Gradient headline** — `backgroundClip: "text"` with a linear gradient (§5).

**Outlined poster type** — dark fill + colored `textStroke` (§5); keep the fill dark so the outline reads.

**Status line with pill** — `<code>` inline for the command, `<kbd>` for keys:

```json
{ "tag": "p", "content": "Run <code>bun install</code>, then press <kbd>Enter</kbd>" }
```

**Staggered entrance parade** — identical lines, `start` staggered 0.6s apart, one preset each (§8; see `scene_animations`).

## 10. Using text from the CLI

```bash
# One frame at a given time
./target/debug/j2v frame project.json --time 55s -o text.png

# Contact sheet across the whole project
./target/debug/j2v strip project.json -n 12 --columns 4 -o strip.png

# Scene boundaries and durations (to pick a timestamp)
./target/debug/j2v duration project.json

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: shaping + layout are memoized per scene and paragraph cache is content-keyed — the same timestamp renders byte-identical pixels every run.

## 11. Parity with the JS renderer

Matches browser CSS behavior for: the tag set and defaults, the inline allowlist semantics (unknown tags literal, unclosed extend), nesting, BiDi/RTL, emoji/CJK fallback, wrapping, balance/pretty, clamp/ellipsis, transforms, shadows, strokes, gradient fills, tabular figures, entrance presets, `typewriter` wipe and `typing` reveal.

Deliberate differences and engine gaps found while building the showcase:

| Area | Difference |
|---|---|
| Sub/sup mechanism | Placeholders, not baseline-shift (Skia ignores it). Visual result matches; very long shifted runs don't wrap mid-run. |
| Overline | Drawn manually per line (Skia misplaces `OVERLINE` at the underline position). Visual result matches. |
| `double` underline | Renders as a single rule at all thicknesses (Skia never separates the pair). Accepted gracefully — no error. |
| `li` bullets | No marker drawn — author the `• ` yourself. |
| Italic vs oblique | Same synthesized slant (no true-italic cut in the bundled face). |
| Extreme font weights | 100 vs 900 may look identical if the face lacks those cuts — prefer 400 vs 700 for visible contrast. |
| `textDecoration: none` | Clears even `<u>` spans (spans inherit-OR from base). |
| CSS cascade | Inherited properties are computed once (static): animating an inherited property on a container does not re-cascade to children. Animate the text node itself. |

## 12. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Text shows raw `<b>` instead of bold | Unknown-tag path: check the tag name is in §4 (e.g. `<bold>` is not a tag). |
| `<span style="font-weight:bold">` has no effect | Inline `style` only honors `color`; use `<strong>`. |
| sup/sub not visibly shifted | They are shrunk 0.75× — the clearance, not the top edge, is the tell (§6). At small sizes compare against a plain digit. |
| Style `textDecoration` does nothing | Fixed: spans used to wipe the base decoration — now they OR into it. If you hit this on an older build, upgrade. |
| Overline under the text | Same fix family: overline is manual now (§11). Older builds show Skia's misplaced line. |
| Grid blows out past the viewport | A `nowrap` child reports full single-line width (§7) — constrain with single-column flex + `overflow: hidden`, like the demo. |
| Ellipsis never appears | Needs `lineClamp` (multi-line) or `whiteSpace: nowrap` (single-line) *plus* `textOverflow: ellipsis`. |
| `typing` reveals too slowly/quickly | Attr-form `typing` follows node lifespan — set node `duration` to pace it (§8). |
| Same timestamp, different pixels across runs | Should never happen — shaping is seeded/cached. File it with the project JSON and timestamp. |

## 13. Glossary

| Term | Meaning |
|---|---|
| **UA default** | Browser stylesheet declaration when unset (here: tag sizes/weights in §3). |
| **Inline tag** | Markup inside `content` restyling part of a line (§4). |
| **Run** | Maximal same-style slice of a line; sub/sup runs get their own shaped paragraph. |
| **Pill** | Rounded highlight behind `code`/`kbd` runs, drawn post-layout. |
| **Placeholder** | Layout slot reserving run width/height in the base paragraph; the run paints into it. |
| **Clamp** | Max-lines cap with `…` (`lineClamp` + `textOverflow: ellipsis`). |
| **Balance** | Re-breaking a headline to avoid orphan words (`textWrap`). |
| **Tabular figures** | Equal-width digits (`tabular-nums`) so numbers align vertically. |
