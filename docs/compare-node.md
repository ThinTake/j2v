# Compare Node

Before/after wipe in the Rust (`j2v`) engine: two children composited as full-bleed layers with the *before* layer clipped to its side of an animatable divider, plus divider line, handle, and corner labels. Behavioral port of the TypeScript `<compare>` node — same attrs, same layer semantics, drawn with Skia clip + primitives.

- Example project: `examples/callout-cursor-compare-demo.json` (scene `compares`: red→blue dashboard wipe, `0.08 → 0.92` over 3.5s with labels)
- Implementation: `crates/j2v-render/src/compare_node.rs` (`compare_position`, `compare_vertical`, `render_compare_chrome`; layer compositing lives in the `painter.rs` `"compare"` arm, like `"camera"`)
- Wiring: `crates/j2v-render/src/painter.rs` (`"compare"` arm), `crates/j2v-render/src/lib.rs` (re-exports)

## 1. Minimal usage

```json
{
    "tag": "compare",
    "attrs": { "position": 0.5, "beforeLabel": "BEFORE", "afterLabel": "AFTER" },
    "children": [
        { "tag": "div", "style": { "width": "100%", "height": "100%", "backgroundColor": "#7f1d1d" } },
        { "tag": "div", "style": { "width": "100%", "height": "100%", "backgroundColor": "#1d4ed8" } }
    ]
}
```

No `style` is needed: when `width`/`height` are omitted the node defaults to 100% of the parent. An explicit `style.width`/`height` still wins when set.

Exactly two children: `[before, after]`. Anything else (0, 1, 3+) paints only what exists — the TS schema *requires* exactly 2, so treat other counts as authoring errors. `content` is not supported.

## 2. Attr reference

| Attr | Type | Default | Meaning |
|---|---|---|---|
| `position` | number 0–1 | `0.5` | Divider location as a fraction of width (or height when `vertical`). Clamped. **Animatable** via `animations` on `attrs.position` for auto-wipes (§3). |
| `direction` | `"horizontal"` \| `"vertical"` | `"horizontal"` | Wipe axis. `horizontal`: before = left, after = right. `vertical`: before = top, after = bottom. |
| `beforeLabel` / `afterLabel` | string | — (hidden) | Corner pills (top-left / top-right). Empty or unset hides that pill. |
| `dividerColor` | color string | `"#ffffff"` | Divider line + handle fill. Any `#rgb` / `#rrggbb` / `rgb()` / `rgba()` the engine parses. |
| `dividerWidth` | number (px) | `3` | Divider line thickness. `0` hides the line (handle still draws). Clamped to ≥ 0. |

## 3. Layer model and auto-wipes

Per frame: the **after** child paints full-bleed into the compare box, then the **before** child paints the same box clipped to its side (`[0, w·pos]×h` horizontal, `w×[0, h·pos]` vertical). The box itself is clipped (overflow hidden, like the TS `overflow: hidden` root).

Both children render **full-bleed regardless of flex layout** (the TS layers are `position: absolute; inset: 0`): size inner content explicitly with `100%`/px dimensions and don't rely on sibling flow inside a compare. Grandchildren lay out normally within each child.

`position` flows through the standard property-animation pipeline, so wipes are declarative:

```json
"animations": [{
    "trigger": "0.5s", "duration": "3.5s", "easing": "linear",
    "properties": { "attrs.position": { "from": 0.08, "to": 0.92 } }
}]
```

At `position: 0` only *after* shows; at `1` only *before* — the extremes are valid resting states (settled reveals), not just transition midpoints.

## 4. Chrome

Drawn over the composited stack, in local (node-box) space:

- **Divider**: full-height (`width: dividerWidth`, centered on `w·pos`) or full-width (`height: dividerWidth`, centered on `h·pos`) rect in `dividerColor`.
- **Handle**: 34px disc in `dividerColor` at the divider midpoint, with dark chevrons — `◂ ▸` (drawn as paths, no font dependency) horizontal, `▴ ▾` rotated for vertical.
- **Labels**: pills at top-left (`beforeLabel`) / top-right (`afterLabel`), 15px/700 white centered text, `rgba(0,0,0,0.55)` fill, 999px radius, 12px horizontal / 4px vertical padding. Label width derives from shaped-text measurement, so pills hug any string.

## 5. Using the compare node from the CLI

```bash
# Mid-wipe (divider + handle + both layers)
./target/debug/j2v frame project.json --time 11s -o compare-mid.png

# Contact sheet across the wipe
./target/debug/j2v strip project.json -n 6 --columns 3 -o strip.png

# Full render
./target/debug/j2v render project.json -o out.mp4
```

Determinism: compositing is pure arithmetic on `position` — the same timestamp renders byte-identical pixels every run.

## 6. Authoring tips

1. **Size the compare box, fill the children.** Layout sees only the compare node's `style.width`/`height`; children with `100%` dimensions fill it exactly. Fixed-px children smaller than the box leave unpainted gutters showing the scene behind.
2. **Animate `position`, not the children.** Sliding children to fake a wipe fights the clip — one `attrs.position` tween does the whole effect, easing included.
3. **Rest at the extremes for reveals.** `position: 0` / `1` with a hold reads as before/after states; sweeping between them is the transition. Structure scenes as hold → sweep → hold.
4. **Labels are chrome, not content.** They always sit top-left/top-right of the box regardless of `direction` — for vertical wipes that still reads fine (BEFORE on top).
5. **Mind text scale inside children.** A `56px` headline sized for fullscreen looks cropped inside an `1120×560` box (it overflows its layer, which is clipped). Size child content for the box, not the scene.
6. **Dividers want contrast.** `dividerColor` defaults to white — on light *after* layers pick a dark color or the line vanishes.

## 7. Troubleshooting

| Symptom | Cause / fix |
|---|---|
| Only one layer visible | `position` at exactly `0` (all after) or `1` (all before) — intended extremes (§3). Or a missing second child (paints what exists). |
| Children side-by-side instead of overlaid | Working as designed — children always composite full-bleed; if you see them tiled, you are looking at their *layout* boxes elsewhere (e.g. a second copy outside the compare). Check the node tree. |
| Wipe doesn't move | `animations` trigger past the node's end, or the property path misspelled — it must be exactly `attrs.position` with numeric `from`/`to`. |
| Labels missing | Empty/unset label attrs hide that pill (§2). Set both `beforeLabel` and `afterLabel`. |
| Handle floats without a line | `dividerWidth: 0` hides the line but keeps the handle — set a width or accept the floating pill look. |
| Child content clipped unexpectedly | The compare box clips everything (overflow hidden) *and* the before layer clips at the divider. Content wider than the box is cut twice — size inner content to the box (§6.1/6.5). |
| Same timestamp, different pixels across runs | Should never happen — no RNG anywhere. File it with the project JSON and timestamp. |
