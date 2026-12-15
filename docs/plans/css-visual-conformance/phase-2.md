# Phase 2: Existing Bug Fixes — Backgrounds, Colors, Masks, Clip-Path & Origins

**Prerequisites:** Phase 1 complete and green.  
**Goal:** Eliminate the remaining standard visual-CSS `engine_bug` clusters across `background-*`, `color`, `mask-*`, `clip-path`, `object-position`, `transform-origin`, and `perspective-origin`, and ensure newly accepted standard syntax renders accurately in Skia (`j2v-render`).

---

## 1. Bug Clusters & Implementation Plan

### 1.1 `background-color: currentcolor` & Color Parsing / Validation
- **Files:** `crates/j2v-types/src/values.rs`, `crates/j2v-types/src/style.rs`, `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-css/src/declarations.rs`
- **Fix:**
  - Support `currentcolor` (case-insensitive) on `background-color`, `border-*-color`, `outline-color`, `text-decoration-color`, `text-stroke-color`, and `box-shadow` / `text-shadow` — resolve against the node's own computed `style.color` (or inherited parent `color`, defaulting to `#000000`) during `computed.rs`!
  - Tighten standard `color` invalid-value rejection (reject malformed `rgb()`/`hsl()`/`oklch()`/`color()`/`color-mix()` channel counts, mixed comma+space syntax, invalid percentages/units, and invalid `clamp()` color args).
  - Fix `color-mix()` with `currentcolor` and percentage normalization (`p1 + p2 < 100%` alpha multiplier per CSS Color 5).

### 1.2 Multi-Layer `background-clip`, `background-blend-mode`, `background-repeat` & `mask-repeat`
- **Files:** `crates/j2v-types/src/style.rs`, `crates/j2v-types/src/style_string.rs`, `crates/j2v-render/src/background.rs`, `crates/j2v-render/src/shapes.rs`, `crates/j2v-render/src/mask.rs`, `crates/j2v-css/tests/wpt_properties/serializer.rs`
- **Fix:**
  - Support CSS Backgrounds 3 two-value `<repeat-style>` syntax (`repeat no-repeat`, `space round`, `repeat space`, `no-repeat round`, single keywords `repeat-x`, `repeat-y`, `repeat`, `space`, `round`, `no-repeat`) AND comma-separated multi-layer lists on both `background-repeat` and `mask-repeat`!
  - Preserve existing single-enum JSON serde compatibility (`"backgroundRepeat": "no-repeat"`) while supporting multi-value/multi-layer CSS strings cleanly.
  - Render `space` and `round` tiling properly in `j2v-render/src/shapes.rs` (`round` scales tile count to integer fit; `space` distributes even gaps between unclipped tiles).
  - Support comma-separated multi-layer lists on `background-clip` (`border-box, padding-box, content-box`) and `background-blend-mode` (`normal, multiply, screen`).

### 1.3 `background-size`, `mask-size`, `mask` Shorthand & Gradient Position Strictness
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-render/src/background.rs`, `crates/j2v-render/src/gradient.rs`
- **Fix:**
  - Validate `background-size` and `mask-size`: accept `cover`, `contain`, `auto`, non-negative `<length-percentage>`, or 2-value pairs (`<w> <h>`) per comma-separated layer; reject negative values (`-1px`, `-10%`), >2 tokens per layer, or `cover 10px`.
  - Canonicalize computed `background-size` / `mask-size` (`1px` → `1px auto` per CSSOM).
  - Fix `mask` shorthand decomposition (`mask: repeat-y`, `mask: url(...) center / cover no-repeat`) into `mask_image`, `mask_position`, `mask_size`, `mask_repeat`.
  - Fix `gradient-position-invalid.html` cases (8+ cases): validate the `at <position>` grammar inside `radial-gradient()` / `conic-gradient()` using the strict CSS `<position>` parser (rejecting invalid 3-token combinations like `at center left 1px`, `at right 3% center`, `at left 4px top`, `at bottom right 8%`).

### 1.4 Position & Origin Strictness (`object-position`, `mask-position`, `background-position`, `transform-origin`, `perspective-origin`)
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-css/src/declarations.rs`
- **Fix:**
  - Share one spec-compliant CSS `<position>` parser (`parse_css_position_strict`) across `background-position`, `object-position`, `mask-position`, `perspective-origin`, `transform-origin` (2D + optional Z `<length>`), and gradient `at <position>`.
  - Reject invalid values currently accepted: `object-position: auto`, `mask-position: left 4px top`, `perspective-origin: bottom 7% left`, `transform-origin: center left 5px`, 3-value non-offset keywords, and percentage Z offsets on `transform-origin`.
  - Accept valid 3-value `transform-origin` with negative/positive lengths (`-1px bottom 5px` → resolved X/Y + `5px` Z).

### 1.5 Standard `clip-path` Basic Shapes & `calc()` Resolution
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-render/src/clip_path.rs`
- **Fix:**
  - Resolve relative units & `calc()` inside `circle(...)`, `ellipse(...)`, `inset(...)`, `polygon(...)`, `xywh(...)`, and `rect(...)` during `computed.rs` (e.g., `circle(calc(10px + 0.5em) at -50% 50%)` → `circle(18px at -50% 50%)`).
  - Validate standard `clip-path` basic shapes and reject invalid arguments (negative radii on `circle`/`ellipse`, invalid `<position>`, malformed `polygon()` coordinates, invalid `<geometry-box>` keywords).
  - Wire `xywh(...)` and `rect(...)` (already canonicalized to `inset(...)` in `computed.rs`) + `<geometry-box>` (`border-box`/`padding-box`/`content-box`) cleanly into `j2v-render/src/clip_path.rs` so Skia paints every valid CSS Shapes 1 `clip-path`.

---

## 2. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Add focused unit tests in `j2v-types` and `j2v-css` for `currentcolor`, 2-value `background-repeat`/`mask-repeat`, strict `<position>`, and `clip-path` `calc()` resolution.
- Confirm `wpt_xfail.json` count strictly decreased and zero non-test `unwrap()`/`expect()`/`panic!()`/`unsafe`.
