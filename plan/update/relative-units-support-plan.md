Here's the implementation plan I'd recommend, incorporating your choices.

> **Update (CSS text cascade):** the computed pass now also performs the CSS text cascade (inheritance, UA heading sizes/weights, `meta.rootColor`). See `.opencode/plan/css-text-inheritance.md`. `ch`/`ex` remain unsupported.

## 1. Length representation (`crates/j2v-types/src/values.rs`)

Add a unit-preserving representation so parsing doesn't lose information before the computed pass:

- `RelativeUnit` enum: `Em`, `Rem`, `Vh`, `Vw`, `Vmin`, `Vmax`.
- `RelativeLength { value: f32, unit: RelativeUnit }`.
- New variants:
  - `LengthPercentage::Relative(RelativeLength)`
  - `LengthPercentageAuto::Relative(RelativeLength)`
- Keep `%` as the existing `Percent(f32)` variant.
- Extract a shared parser used by both enums and by `BoxEdges`:
  - accepts bare numbers, `px`, `%`, `em`, `rem`, `vh`, `vw`, `vmin`, `vmax`
  - rejects `ch`, `ex`, `pt`, `pc`, `cm`, `mm`, `in` with a clear message
- Update `Serialize`, `Display`, and the animation-side `parse_length_percentage*` / format helpers for the new variant.

`ch` stays unsupported, as you chose.

## 2. Computed-style pass (`crates/j2v-types/src/computed.rs`, new)

Add `StyleContext`:

```rust
pub const DEFAULT_ROOT_FONT_SIZE: f32 = 16.0;

pub struct StyleContext {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub root_font_size: f32,
}
```

Add `compute_node_styles(nodes: &mut [Node], ctx: &StyleContext)` which recursively walks the node tree and rewrites relative lengths to `Points`.

Resolution rules:

| Unit | Base |
|---|---|
| `em` | Element's computed font size; for `fontSize` itself, the parent's computed font size |
| `rem` | `meta.rootFontSize`, default `16px` |
| `vh` / `vw` | Project canvas height / width ÷ 100 |
| `vmin` / `vmax` | min/max of project canvas dimensions ÷ 100 |
| `%` | `fontSize` → parent font size; `lineHeight` → multiplier; layout fields stay percentages for Taffy |

The pass should cover:

- Every typed `LengthPercentage`, `LengthPercentageAuto`, and `BoxEdges` field.
- `fontSize` first, so `em` values on the same node use the newly computed size.
- `lineHeight` specially: because the renderer passes it to Skia as a multiplier, `1.5em` becomes `1.5` (and `rem`/viewport units become `px / own_font_size`).
- `Perspective::Length` → `Perspective::Number(px)`.
- Length tokens inside free-form strings:
  - grid tracks and auto tracks
  - `flex`
  - border/outline shorthands
  - `boxShadow`, `textShadow`, `textStroke`
  - `transform`, `transformOrigin`, `perspectiveOrigin`
  - `clipPath`, `filter`, `backdropFilter`
  - background/mask image, position, and size
  - `objectPosition`
  - Skip strings containing `url(...)` so data URIs are never touched.
- Property-animation keyframes: normalize `from`/`to` length values using the same context. `fontSize` uses the parent base; `lineHeight` uses the multiplier rule; other length properties use the element's own font size.

The pass is idempotent — already-resolved `Points` are left alone.

## 3. Add `meta.rootFontSize`

In `crates/j2v-types/src/project.rs`:

```rust
pub root_font_size: Option<f32>,
```

- camelCase serialized as `rootFontSize`
- accepts a number or `"16px"`
- rejects relative units / percentages for the root itself
- defaults to `None`, interpreted as `16.0`

This also requires adding the field to `ProjectMeta::default()` and to the one exhaustive `ProjectMeta` literal in `crates/j2v-timeline/src/lib.rs`.

## 4. Run the pass at the resolution boundary

Run `compute_node_styles` in `resolve_project` before building `ResolvedNode`s:

```rust
let mut nodes = scene.nodes.clone();
compute_node_styles(&mut nodes, &StyleContext {
    viewport_width: project.meta.width as f32,
    viewport_height: project.meta.height as f32,
    root_font_size: project.meta.root_font_size.unwrap_or(DEFAULT_ROOT_FONT_SIZE),
});
```

Then use `nodes` for `index_nodes` and `build_resolved_nodes`.

This guarantees `ResolvedProject` — the input every layout/render site consumes — contains only `Points`/`Percent`, including animations, without changing `j2v-layout`, `layout_bridge`, or painter logic for units.

## 5. Update validation

- `crates/j2v-types/src/lib.rs`: change `UNSUPPORTED_UNITS` to `["ch", "ex", "pt", "pc", "cm", "mm", "in"]`; update the error message to list the newly supported units.
- `crates/j2v-types/src/validator/style.rs`: same list and suggestion.
- Update `test_unsupported_css_unit` to use an actually unsupported unit (`ch` or `pt`), and add positive tests for `em`, `rem`, `vh`, `vw`, `vmin`, `vmax`, `%`.

## 6. Fix exhaustive matches

Adding `Relative` will make several matches fail to compile. Each should treat `Relative` as unreachable after the pass:

- a `debug_assert!` plus a conservative fallback (`0.0`) in `to_px`-style helpers
- explicit `Relative(_) => ...` arms in painter, table, borders, callout, counter, ticker, captions, layout converter, and animation formatting

No render site needs to understand the unit itself.

## 7. Docs and tests

Docs:
- Add a units section to `docs/css-styles-reference.md` and link it from `docs/table-node.md` §6 and `docs/text-node.md`.
- Document `meta.rootFontSize` (default `16px`).
- Explicitly list `ch`, `ex`, `pt`, `pc`, `cm`, `mm`, `in` as unsupported.
- Update the README validation bullet that currently advertises `em`/`rem`/`vh`/`vw` as rejected.

Tests:
- `values.rs`: parse/serialize round-trip for every unit; `%` unchanged; `ch` rejected.
- `computed.rs`: `rem` vs `em` inheritance, nested font-size, viewport units, `vmin`/`vmax`, line-height multiplier, string normalization, animation keyframes, idempotency.
- `j2v-timeline`: resolve a project with `meta.rootFontSize` and nested relative styles; assert resolved nodes contain `Points`.
- `j2v-render`: parse → resolve → compute layout for a project using `50vw`, `50vh`, `1em` padding/font sizes; assert bounds and render a smoke frame.
- Update the validator test and any tests asserting the old `"Use px, %, or a plain number"` message.

## Notes / existing behavior

- `lineHeight: "24px"` is currently passed to Skia as a multiplier; that pre-existing px ambiguity is not changed here. Only relative units are converted to the equivalent multiplier.
- `%` remains a real percentage for Taffy layout fields rather than being prematurely resolved to px, which is required for correct flex/grid behavior.

Once you switch back to a build agent I can implement this end to end.
