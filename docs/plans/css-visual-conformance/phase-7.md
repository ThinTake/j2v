# Phase 7: Pending Visual Properties Batch 4 — Rich Backgrounds, Nine-Patch `border-image` & Composited Masks (13 Properties)

**Prerequisites:** Phase 6 complete and green.  
**Goal:** Implement the 13 Baseline background, border-image, and mask-compositing properties end-to-end across `j2v-types`, `j2v-css`, `j2v-animation`, and `j2v-render` (`background.rs`, `borders.rs`, `shapes.rs`, `mask.rs`), activating **290+ pre-imported WPT vectors**.

---

## 1. Properties Implemented in Phase 7 (13 Total)

| Group | Properties (Count) | Pre-Imported WPT Vectors | Skia Painter Implementation (`j2v-render`) |
| :--- | :--- | ---: | :--- |
| **Background Positioning & Origin** | `background-origin`, `background-position-x`, `background-position-y` (3) | 116 CSS + 6 interp | `background-origin` (`border-box` \| `padding-box` \| `content-box`, comma-separated per layer): sets the positioning/sizing reference rect in `shapes.rs` (default `padding-box`), cleanly separate from `background-clip`! `background-position-x` & `background-position-y` (per-layer X/Y longhands, animatable in `@keyframes`!): compose into layer position coordinates so authors can animate horizontal/vertical background scrolling or parallax grids independently! |
| **Nine-Patch & Gradient Border Images** | `border-image`, `border-image-source`, `border-image-slice`, `border-image-width`, `border-image-outset`, `border-image-repeat` (6) | 128 CSS + 26 interp | Parse full CSS Backgrounds 3 `border-image` shorthand (`source \|\| slice [/ width [/ outset]] \|\| repeat`) and all 5 longhands. In `crates/j2v-render/src/borders.rs`: when `border-image-source` is `url(...)` or a CSS gradient (`linear-gradient`/`radial-gradient`/`conic-gradient`), compute the border-image area (`border_rect` expanded by `border-image-outset`), slice the source image/gradient raster into 9 regions (`top-left`, `top`, `top-right`, `left`, `center` if `fill`, `right`, `bottom-left`, `bottom`, `bottom-right`), and paint edges with `stretch` / `repeat` / `round` / `space` tiling! (Unlocks gradient-bordered cards & decorative 9-patch video frames natively in Skia.) |
| **Multi-Layer Composited Masks** | `mask-clip`, `mask-origin`, `mask-mode`, `mask-composite` (4) | 44 CSS | In `crates/j2v-render/src/mask.rs`: support comma-separated multi-layer mask painting! `mask-origin` & `mask-clip` (`border-box` \| `padding-box` \| `content-box` \| `no-clip`) set mask reference & clip boxes. `mask-mode` (`alpha` \| `luminance` \| `match-source`) selects alpha vs Skia luminance `ColorFilter` (`luma_color_filter`). `mask-composite` (`add` \| `subtract` \| `intersect` \| `exclude`) composites stacked mask layers into an offscreen mask buffer using Skia `BlendMode` (`SrcOver` for `add`, `SrcOut` for `subtract`, `SrcIn` for `intersect`, `Xor` for `exclude`) before applying `DstIn` to the masked node! |

---

## 2. Key Technical Details

1. **`background` & `mask` Shorthand Synchronization:**
   - Setting `background-position` updates both `background_position_x` and `background_position_y`; setting `background-position-x` alone preserves the Y axis (default `50%`).
   - Setting `mask` shorthand resets/updates `mask-origin`, `mask-clip`, `mask-mode`, `mask-composite` per CSS Masking 1.
2. **Animatable Tracks (`j2v-animation`):**
   - Wire interpolation for `background-position-x`, `background-position-y`, `border-image-slice`, `border-image-width`, and `border-image-outset` (activating 32 pre-imported interpolation WPT vectors!).
3. **Zero Hot-Path Allocations (`AGENTS.md` §3):**
   - Skip all `border-image` / multi-layer `mask` branches cleanly when `style.border_image_source.is_none()` / `style.mask_image.is_none()` (zero cost for ordinary nodes).
4. **WPT Promotion:**
   - Add all 13 camelCase names to `KNOWN_CSS_PROPERTIES`, add serializers in `serializer.rs`, and remove all 13 from `unimplemented_properties` in `wpt_xfail.json` and `wpt_interpolation_xfail.json`.

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Add unit tests covering `border-image` shorthand slicing/validation, `background-position-x`/`y` composition, and `mask-composite` layer blending modes (`add`/`subtract`/`intersect`/`exclude`).
