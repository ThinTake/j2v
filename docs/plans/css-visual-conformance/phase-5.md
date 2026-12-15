# Phase 5: Pending Visual Properties Batch 2 — Individual Transforms & CSS Motion Path (10 Properties)

**Prerequisites:** Phase 4 complete and green.  
**Goal:** Implement the 10 high-impact motion-graphics transform and path-following properties from CSS Transforms 2 and CSS Motion Path 1 (`translate`, `scale`, `rotate`, `transform-box`, `offset`, `offset-path`, `offset-distance`, `offset-rotate`, `offset-anchor`, `offset-position`) end-to-end across AST, CSS parser, `@keyframes` interpolation, and Skia painting, activating **547 CSS + 174 interpolation = 721 pre-imported WPT vectors**.

---

## 1. Properties Implemented in Phase 5 (10 Total)

| Property | Spec | Pre-Imported WPT Vectors | Visual / Video-Creation Value |
| :--- | :--- | ---: | :--- |
| `translate` | CSS Transforms 2 | 46 CSS + 16 interp | Independent X/Y/Z translation channel (`none` \| `<lp> [<lp> [<length>]]`); animates without clobbering `scale`/`rotate`! |
| `scale` | CSS Transforms 2 | 83 CSS + 16 interp | Independent X/Y/Z scale channel (`none` \| `<num\|%> [1..3]`); ideal for pop-in / pulse choreography alongside slide transforms. |
| `rotate` | CSS Transforms 2 | 64 CSS + 16 interp | Independent 2D/3D rotation channel (`none` \| `<angle>` \| `[x\|y\|z \| <num>{3}] <angle>`). |
| `transform-box` | CSS Transforms 1 | 14 CSS | Reference box for `transform-origin` & `translate`/`offset` % resolution (`content-box` \| `border-box` \| `fill-box` \| `stroke-box` \| `view-box`). |
| `offset-path` | CSS Motion Path 1 | 208 CSS + 70 interp | Glide any HTML/card/badge/icon along `path("M ...")`, `ray(<angle>)`, `circle()`, `ellipse()`, `inset()`, `polygon()`, or `none`. |
| `offset-distance` | CSS Motion Path 1 | 13 CSS + 7 interp | Progress along `offset-path` (`<length-percentage>`, animatable `0% -> 100%`!). |
| `offset-rotate` | CSS Motion Path 1 | 17 CSS + 13 interp | Auto-orient along path tangent (`auto`, `reverse`, `auto 90deg`, or fixed `<angle>`). |
| `offset-anchor` | CSS Motion Path 1 | 29 CSS + 5 interp | Anchor point of the element pinned to the path (`auto` \| `<position>`). |
| `offset-position` | CSS Motion Path 1 | 31 CSS + 5 interp | Starting position for `ray()` / box paths (`normal` \| `auto` \| `<position>`). |
| `offset` | CSS Motion Path 1 | 42 CSS + 6 interp | Shorthand: `[ <offset-position>? [ <offset-path> [ <offset-distance> \|\| <offset-rotate> ]? ]? ] [ / <offset-anchor> ]?`. |

---

## 2. Exact Architecture & Render Composition Order

### 2.1 CSS Transforms 2 Composition Order (Strict Spec Order)
In `crates/j2v-render/src/painter.rs` (zero per-frame heap allocation; evaluate into a single 4×4 `M44` matrix):
1. Translate to reference origin (`transform-origin` resolved against `transform-box`: `content-box` shrinks by border+padding, `border-box` uses `local_rect`).
2. Apply **`translate`** (`Style.translate`).
3. Apply **`rotate`** (`Style.rotate`).
4. Apply **`scale`** (`Style.scale`).
5. Apply **CSS Motion Path (`offset-*`)** transform (translate to sampled point on `offset-path` at `offset-distance` minus `offset-anchor`, rotated by tangent + `offset-rotate`).
6. Apply **`transform`** (`Style.transform` matrix list).
7. Translate back by `-transform-origin`.

### 2.2 Motion Path Geometry Reuse (Zero New Crates)
- Reuse/extract a clean arc-length LUT evaluator in `j2v-types` or `j2v-render` (mirroring `crates/j2v-render/src/svg_smil/motion.rs` and `clip_path.rs`!):
  - `path("...")`: parse SVG path commands (`M`, `L`, `H`, `V`, `C`, `S`, `Q`, `T`, `A`, `Z`) using the validated SVG 2 parser, sample cubic/arc segments into a cached arc-length LUT (keyed by path string + box size in a thread-local or render cache — never re-parsed per frame!), evaluate `(x, y, tangent_angle_rad)` at `offset-distance` (`%` of total path length or `px`, wrapping for closed paths or clamping for open paths per spec).
  - `ray(<angle> [<size>] [contain])`: line segment from `offset-position` at CSS bearing angle (`0deg` = up, clockwise).
  - Basic shapes (`circle()`, `ellipse()`, `inset()`, `polygon()`): convert to perimeter contour and sample arc-length.

### 2.3 Independent `@keyframes` Animation Channels (`crates/j2v-animation`)
- Extend `crates/j2v-animation/src/css_keyframes.rs` (and `CSS_SPEC_CACHE` in `painter.rs`) so `translate`, `scale`, `rotate`, `offset-distance`, `offset-rotate`, `offset-anchor`, `offset-position`, and `offset-path` (matching SVG path / shape endpoints) interpolate smoothly as first-class `@keyframes` tracks!
- Update `style_has_animatable_paint_props` and `evaluate_css_transform_opacity_with_base` (or parallel track evaluator) so animating `translate`/`scale`/`rotate`/`offset-distance` works cleanly alongside `transform` and `opacity` with zero extra allocations on non-animated nodes.

### 2.4 AST, Validation & WPT Promotion
- Add typed fields on `Style` (`crates/j2v-types/src/style.rs`), register in `for_each_style_field!` and `_assert_all_style_fields_listed`.
- Add all 10 camelCase names to `KNOWN_CSS_PROPERTIES` in `crates/j2v-types/src/validator/fuzzy.rs`.
- Add CSSOM serializers in `crates/j2v-css/tests/wpt_properties/serializer.rs` and `crates/j2v-animation/tests/wpt_interpolation.rs`.
- Promote all 10 properties out of `unimplemented_properties` in **both** `crates/j2v-css/tests/wpt_xfail.json` and `crates/j2v-animation/tests/wpt_interpolation_xfail.json` (enforced by `PROMOTE_ROADMAP_PROPERTY`!).

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Add unit tests verifying:
  - Composition order (`translate` + `rotate` + `scale` + `transform` match CSS Transforms 2 matrix math).
  - `@keyframes` animating `translate`, `scale`, `rotate`, and `offset-distance: 0% -> 100%` along `offset-path: path("M 0 0 L 200 0")`.
  - All 10 properties promoted out of `unimplemented_properties` in both WPT harnesses.
