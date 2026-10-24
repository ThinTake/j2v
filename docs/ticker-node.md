# Ticker Node

Seamless scrolling text belt in the Rust (`j2v`) engine: news crawls, announcement loops, reverse-th direction rails. Behavioral port of the TypeScript `<ticker>` node — same attrs, same `(time · speed) mod copy` motion, drawn with Skia text runs clipped to the node rect.

- Example project: `examples/progress-counter-ticker-demo.json` (scene `tickers`: left belt at 160px/s, right belt with `///` separators at 100px/s)
- Implementation: `crates/j2v-render/src/ticker_node.rs` (`ticker_items`, `ticker_period`, `ticker_offset`, `render_ticker_node`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"ticker"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "ticker",
    "attrs": { "items": ["BREAKING", "MARKETS RALLY", "LIVE"], "speed": 160 },
    "style": { "color": "#ffffff", "fontSize": "40px", "fontWeight": 800, "width": "1280px", "height": "80px" }
}
```

The belt content comes from `attrs.items` — never `content` or `children` (the TS node rejects those, and the Rust port ignores them for layout and paint alike). Typography comes from `style` (`fontFamily`, `fontSize`, `fontWeight`, `color`, `letterSpacing`). When `style.width`/`height` are omitted the belt fills the offered parent width (800px fallback) with height `fontSize × 1.5`. Explicit `width`/`height` always win. Full-bleed crawls use the project width (`"width": "1280px"` on a 1280-wide project).

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `items` | string[1+] | — (required) | Belt entries in order. Empty strings are dropped; an empty/missing array draws nothing (no crash). |
| `speed` | number (px/s) | `80` | Belt velocity. `0` freezes the belt (still renders the first copy — a static headline strip). Clamped to ≥ 0. |
| `direction` | `"left"` \| `"right"` | `"left"` | Travel direction. |
| `gap` | number (px) | `48` | Breathing room after every item *and* every separator, including the trailing one (the trailing gap is what makes the loop seamless). Clamped to ≥ 0. |
| `separator` | string | `"•"` | Glyph between items, drawn at 55% text alpha. `""` disables separators (items still gap-separated). |

## 3. Belt model

One loop copy = `Σ item + gap [+ separator + gap]` per entry. Widths are measured with the same HarfBuzz shaping the text pipeline uses (`max_intrinsic_width` at the node's font), so the period matches the painted pixels — no drift, no jump at the wrap. The offset at node-local time `t`:

- `left`: `−(t · speed mod period)` — starts at 0, slides left, wraps every `period / speed` seconds.
- `right`: `(t · speed mod period) − period` — the mirror image (at `t = 0` both sit on a copy boundary, so direction flips are seamless).

Enough copies are painted to cover the node width left-to-right from the offset (capped at 64 copies as a degenerate-input guard), each clipped to the node rect. Text rides vertically centered (`y = (h − fontSize × 1.2) / 2`, matching the TS `align-items: center`).

```json
{ "tag": "ticker", "attrs": {
    "items": ["REVERSE BELT", "SKIA POWERED", "SEAMLESS LOOP"],
    "speed": 100, "direction": "right", "gap": 64, "separator": "///"
}, "style": { "color": "#38bdf8", "fontSize": "32px", "fontWeight": 700, "width": "1280px", "height": "64px" } }
```

## 4. Sizing and layout

- **Width = viewport.** The belt clips to the node rect, so the rect *is* the viewport: full-bleed crawls span the project width; a `600px` box is a window onto the same infinite belt.
- **Height fits one line.** Size it ~1.2–1.6× `fontSize` (`40px` type in `64–80px`); shorter clips descenders, taller just adds air (text stays centered).
- **Position like any block.** Inside flex column layouts it flows as a row; full-bleed rails typically pair with `alignItems: "stretch"` and explicit `paddingTop`/`paddingBottom` on the parent.

## 5. Using the ticker node from the CLI

```bash
# Mid-scroll (belt offset differs every frame while speed > 0)
./target/debug/j2v frame project.json --time 9.5s -o ticker-mid.png

# Seamlessness check: frames exactly one period apart must match
# period = one-copy width / speed (measure from ticker_period or eyeball the wrap)

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: the offset is pure arithmetic on `local_time` — the same timestamp renders byte-identical pixels every run.

## 6. Authoring tips

1. **Repeat short lists yourself.** `["SALE", "SALE"]` doubles the copy and halves the visible repetition rate — the loop stays seamless either way, but two identical halves on screen read as a stutter. Three or more distinct items is the sweet spot.
2. **Speeds are physical.** `80–120px/s` reads calm at 720p, `160–220px/s` urgent; beyond ~300px/s words stop being readable and become texture (valid aesthetic, deliberate choice).
3. **Separators are seasoning at 55% alpha.** They inherit the text color dimmed — `"•"`, `"///"`, `"—"`, `"◆"` all work; emoji separators shape correctly but cost width (measure, don't guess).
4. **`gap` does double duty.** It pads items *and* separators, so doubling `gap` roughly doubles the period (slower visual rhythm at the same `speed`).
5. **Freeze-frame headlines are free.** `speed: 0` renders the belt statically — one node serves both the crawl and its poster frame.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | No `style.width`/`height` (node collapses to 0 — §1), or `items` empty/missing (intentional no-op). Give a rect and a non-empty array. |
| Belt doesn't move | `speed: 0` (frozen by design), or scrubbing a single timestamp — offset is a function of time, one frame is one position. |
| Visible jump at the loop point | Should never happen — period is measured from the same shaping that paints. If seen, file it with the project JSON, timestamp pair, and font (likely a shaping/measurement mismatch for an exotic glyph). |
| Text clipped top/bottom | Node `height` under ~1.2× `fontSize`. Grow the box; the text centers itself. |
| Belt overflows into neighbors | The node clips to its own rect, but sibling overlap comes from layout — check parent `justifyContent`/padding, not the ticker. |
| `content`/`children` on a ticker do nothing | By design (same as the TS validator): the belt renders `attrs.items` only. Move the strings into `items`. |
| Unknown `direction` string | Renders as `"left"` (any non-`"right"` value takes the left branch) — check spelling. |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
