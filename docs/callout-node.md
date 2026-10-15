# Callout Node

Target annotation in the Rust (`j2v`) engine: a dot + halo on a scene point, a leader line, and a label bubble anchored above (or, near the top edge, below) the target. Behavioral port of the TypeScript `<callout>` node — same attrs, same auto-anchor math, drawn with Skia primitives.

- Example project: `examples/callout-cursor-compare-demo.json` (scene `callouts`: standard above-anchor cyan callout, near-top auto-flipped amber callout)
- Implementation: `crates/j2v-render/src/callout_node.rs` (`callout_geometry`, `render_callout_node`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"callout"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "callout",
    "attrs": { "text": "Revenue peak", "x": 900, "y": 420 },
    "style": { "width": "100px", "height": "100px" }
}
```

`x`/`y` are **scene px**, not local to the node's box: like the TS node (which subtracts its own `offsetLeft`/`offsetTop`), the renderer subtracts the node's scene-absolute origin, so the dot lands at scene `(x, y)` no matter where the node sits in layout. For exact scene-px authoring, the box itself barely matters — any non-zero `style.width`/`height` works (a zero-size node is skipped). A full-scene box makes the mapping 1:1 by construction.

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `text` | string (non-empty) | — (required) | Label. Plain text; HTML is not rendered. Missing/empty `text`, or missing numeric `x`/`y`, renders nothing. |
| `x` / `y` | number | — (required) | Target point in scene px. Tweenable via `animations` on `attrs.x` / `attrs.y` for tracking moving subjects. |
| `labelX` / `labelY` | number | auto (§3) | Label anchor in scene px. Set either or both to pin the bubble; otherwise it is derived from the target. |
| `color` | color string | `"#38bdf8"` | Leader line, dots, ring, and bubble border. Any `#rgb` / `#rrggbb` / `rgb()` / `rgba()` the engine parses. |
| `lineWidth` | number (px) | `2` | Leader-line and halo-ring width. `0` disables both (dots still draw). Clamped to ≥ 0. |
| `dotRadius` | number (px) | `6` | Target dot radius; the halo ring sits at `dotRadius + 5`. `0` disables the dot (ring still draws if `lineWidth > 0`). |
| `fontSize` | number (px) | `20` | Label size. Overridden by `style.fontSize` when set (§4). Clamped to ≥ 1. |

Label typography otherwise comes from `style`: `fontFamily` (default `"Google Sans"`), `color` (default `#ffffff`), while weight is fixed at 500 and alignment is always centered. All other `style` (background, borders, transforms, opacity, filters) applies to the node normally; geometry always comes from attrs.

## 3. Anchor model

`callout_geometry` resolves `(target, label_anchor, below)` in local px:

- Target: `(x − ox, y − oy)` where `(ox, oy)` is the node's scene-absolute origin (no layout available, e.g. unit tests → treated as local coords directly).
- Label anchor: explicit `labelX`/`labelY` minus origin, else `(tx, ty − 110)` — 110px above the target.
- Flip: when **both** anchors are auto and the target sits within 170px of its box top (`ty < 170`), the label goes 110px **below** instead. `below` is simply `ly > ty`, so an explicit `labelY` below the target flips the bubble the same way.

```json
{ "tag": "callout", "attrs": {
    "text": "Near the top — flips below",
    "x": 380, "y": 90, "color": "#f59e0b"
} }
```

## 4. Rendering

- **Leader line** from anchor to target, `color`, `lineWidth`.
- **Target**: filled dot (`dotRadius`) plus halo ring (`dotRadius + 5`, same width, 55% opacity).
- **Bubble**: text measured with the real shaper; width is the unwrapped intrinsic width + padding capped at 320px (`content + 28`, i.e. 14px each side), height is the shaped height + 16px (8px each side). Fill `rgba(0,0,0,0.68)`, 1px `color` border, 10px radius, text centered. Long labels wrap at 292px and the bubble grows vertically — it never overflows horizontally.
- **No-gap pin**: the bubble edge runs exactly through the anchor point (bubble bottom = anchor when above, top = anchor when below), and the 3px anchor dot is drawn *last* so it sits visibly **on** the border. (Deliberate divergence from the TS `translate(-50%,-130%)` positioning, which leaves a 30%-of-height gap.)

## 5. Using the callout node from the CLI

```bash
# Annotated frame (bubble + flip states visible)
./target/debug/j2v frame project.json --time 2s -o callout.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: geometry is pure arithmetic on attrs — the same project renders byte-identical pixels every run.

## 6. Authoring tips

1. **Think in scene px.** Put the callout node anywhere (a `100×100` box is fine); only `x`/`y`/`labelX`/`labelY` position anything. If dots land offset from their subject, the subject moved — tween `attrs.x`/`attrs.y` with `animations` to track it.
2. **Explicit anchors beat auto near edges.** Auto mode centers the bubble on the target's x — near frame edges half the bubble can leave the frame. Pin `labelX` inward for edge targets.
3. **`style.fontSize` wins over `fontSize`.** Set one of them; setting both is harmless but the style always takes precedence.
4. **Bubbles don't avoid each other.** Two callouts with nearby anchors overlap — stagger `labelX` or accept the stack.
5. **Zero is a valid radius.** `dotRadius: 0, lineWidth: 2` gives a ring-only marker; `lineWidth: 0` gives dots + bubble with no line or ring.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Nothing renders | Missing/empty `text`, non-numeric `x`/`y`, or a zero-size style box. The node fails silent by design (TS validation reports these instead). |
| Dot lands away from the subject | `x`/`y` are scene px — double-check against the project size, and remember the node's own origin is subtracted, not added. |
| Bubble text spills / wraps oddly | Bubble caps at 320px wide; a single 300px word still fits, longer prose wraps. Shorten the label or accept two lines. |
| Label above when you wanted below (or vice versa) | `below` is purely `labelY > targetY`. Nudge the explicit `labelY` across the target, or let auto mode decide. |
| Leader line crosses other content | Expected — callouts paint as overlays in sibling order. Move the callout node earlier (under) or later (over) in the scene's node list. |
