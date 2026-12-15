# Phase 1: Bleeding-Edge Draft Triage + Box, Sizing, Positioning, Flex/Grid, Alignment & Display Bug Fixes

**Prerequisites:** Read [`README.md`](./README.md) §1–§4 and `/workspace/j2v/AGENTS.md`.  
**Goal:**
1. Reclassify bleeding-edge / browser-draft WPT xfail cases currently labeled `"engine_bug"` into `"unsupported_syntax"` / `"intentional_scope"` so the remaining `engine_bug` metric reflects **only real standard visual-CSS bugs**.
2. Fix the core box-model, sizing, positioning, flex/grid, alignment, and display bugs on J2V's **existing** properties, ratcheting `wpt_xfail.json` and `wpt_interpolation_xfail.json` strictly downward.

---

## 1. Part A — Reclassify Bleeding-Edge / Browser-Draft `engine_bug` Entries (Clean Signal)

Audit `crates/j2v-css/tests/wpt_xfail.json` and `crates/j2v-animation/tests/wpt_interpolation_xfail.json` entries currently categorized as `"engine_bug"` and reclassify **strictly** bleeding-edge / browser-draft cases to `"unsupported_syntax"` (or `"intentional_scope"` for non-video browser features) — **do NOT add or delete any case IDs** in this step:

| Draft / Non-Video Feature | Approx. Cases | Target Category |
| :--- | ---: | :--- |
| CSS Values 5 `random()`, `random-item()`, `sibling-index()`, `sibling-count()`, `if()`, `env()`, `inherit()` function | ~138 | `unsupported_syntax` |
| CSS Shapes 2 `shape()` (`shape-function-*.html`, `clip-path-shape-parsing.html`) | ~111 | `unsupported_syntax` |
| CSS Display 3/4 non-video values (`run-in`, `ruby`, `ruby-base`, `ruby-text`, `ruby-base-container`, `ruby-text-container`, `grid-lanes`, `math`) | ~64 | `intentional_scope` |
| CSS Color 5 relative color / experimental functions (`alpha(from ...)`, `color(from ...)`, `contrast-color()`, `device-cmyk()`, `light-dark()` color/image) | ~41 | `unsupported_syntax` |
| CSS Anchor Positioning (`anchor()`, `anchor-size()`) | ~20 | `unsupported_syntax` |
| CSS Images 4 `cross-fade()`, `image-set()`, `url()` request modifiers (`url-request-modifiers-*.html`) | ~60 | `unsupported_syntax` |
| CSS Containment / Flexbox drafts (`container-type: scroll-state` / `anchored`, `flex-wrap: balance`, `calc-size()`, `stretch(...)`, `clamp(none, ...)`) | ~30 | `unsupported_syntax` |

*(Verify total `entries` count before & after Part A is identical; only `category` and `reason` clarify draft vs. real bug.)*

---

## 2. Part B — Fix Existing Box, Sizing, Positioning, Flex/Grid, Alignment & Display Bugs

### 2.1 `border-radius` 2/3/4-Value & Elliptical `/` Shorthand
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-types/src/computed.rs`, `crates/j2v-css/tests/wpt_properties/serializer.rs`
- **Fix:**
  - Parse 1–4 corner values (`border-radius: 1px 2% 3px 4%`) into `border_top_left_radius`, `border_top_right_radius`, `border_bottom_right_radius`, `border_bottom_left_radius` cleanly (and reject >4 tokens or negative radii).
  - Support horizontal `/` vertical elliptical radii parsing or preserve canonical 4-corner serialization in `serializer.rs` (collapsing symmetric 4→3→2→1 corners per CSSOM).
  - Ensure `j2v-render/src/borders.rs` resolves all 4 corners consistently.

### 2.2 `aspect-ratio` (`auto`, `auto <ratio>`, strict validation)
- **Files:** `crates/j2v-types/src/style.rs`, `crates/j2v-types/src/style_string.rs`, `crates/j2v-css/src/declarations.rs`, `crates/j2v-layout/src/converter.rs`
- **Fix:**
  - Support `aspect-ratio: auto` (clearing / representing `Auto` distinct from `None` so CSS-wide `auto` computes to `"auto"` and overrides an inherited/cascaded ratio!), single positive number (`aspect-ratio: 2`), `w / h` ratios (`16 / 9`), and `auto 16 / 9`.
  - Reject negative numbers (`-1`), `0 / 0`, or invalid trailing tokens.
  - Keep `#[serde(untagged)]` backward compatibility so JSON `"aspectRatio": 1.777` and `"aspectRatio": "16 / 9"` both deserialize cleanly.

### 2.3 `flex` Shorthand & Strict Validation
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-css/src/declarations.rs`, `crates/j2v-types/src/computed.rs`
- **Fix:**
  - Enforce CSS Flexbox 1 grammar for `flex`: `none` (`0 0 auto`), `auto` (`1 1 auto`), `<grow>` (`<grow> 1 0%`), `<grow> <shrink>` (`<grow> <shrink> 0%`), `<grow> <basis>`, `<grow> <shrink> <basis>`, `<basis>` (`1 1 <basis>`).
  - Reject invalid forms (negative grow/shrink, two bases like `flex: 10px 20px`, 4+ tokens, unitless non-zero basis after 2 numbers, unknown keywords).
  - Resolve `calc()` inside `flex` basis (`flex: calc(10px - 0.5em)` → `1 1 2px` at `16px` font).

### 2.4 Positioning (`left`/`right`/`top`/`bottom`) & `z-index` Strictness
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-css/src/declarations.rs`
- **Fix:**
  - In CSS stylesheets (`j2v-css`), reject unitless non-zero lengths on `top`/`right`/`bottom`/`left` (e.g., `left: 60` is invalid in CSS; keep unitless JSON numbers supported on `Style` serde!).
  - Tighten `z-index`: accept only `auto` or `<integer>` (and integer `calc()`/`clamp()`/`round()` results); reject floats (`1.5`), lengths (`10px`), or `clamp(none, ...)`.

### 2.5 `grid-auto-columns` / `grid-auto-rows` & `grid-template-*` Serializer
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-css/src/declarations.rs`, `crates/j2v-css/tests/wpt_properties/serializer.rs`
- **Fix:**
  - Apply the existing track-size validator (`is_valid_grid_track_size` — rejecting negative breadths like `-1px`, `-1fr`, invalid `minmax()`) to `grid-auto-columns` and `grid-auto-rows` (multi-track space-separated lists allowed).
  - Fix the `234` `serializer_gap` entries on `grid-template-columns` / `grid-template-rows` (canonicalize `px`/`fr`/line-name spacing and `repeat()` expansion in `serializer.rs` where J2V already parsed the tracks accurately).

### 2.6 Alignment (`align-items`, `align-self`, `align-content`, `justify-content`, `justify-items`, `justify-self`)
- **Files:** `crates/j2v-types/src/style_string.rs`, `crates/j2v-css/src/declarations.rs`, `crates/j2v-css/tests/wpt_properties/serializer.rs`
- **Fix:**
  - Reject invalid `safe`/`unsafe` combinations with `normal`/`stretch`/`baseline` (e.g., `unsafe normal`, `safe stretch` are invalid per CSS Box Alignment 3!).
  - Support valid `safe`/`unsafe` overflow-position modifiers paired with self/content position keywords (`safe center`, `unsafe flex-end`, `safe start`).
  - Support `first baseline` / `last baseline` cleanly without corrupting typed Taffy alignment.

### 2.7 `display`, `outline-style: auto`, `object-fit: scale-down`, `transform-style`
- **Files:** `crates/j2v-types/src/style.rs`, `crates/j2v-types/src/style_string.rs`, `crates/j2v-layout/src/converter.rs`, `crates/j2v-render/src/image_node.rs`, `crates/j2v-render/src/video.rs`, `crates/j2v-render/src/borders.rs`
- **Fix:**
  - Add standard CSS Display 3 two-keyword combinations (`block flow`, `inline flow`, `block flex`, `inline flex`, `block grid`, `inline grid`, `block flow-root`, `inline flow-root`, `list-item`, `block list-item`, `table`, `inline-table`, `table-row`, `table-cell`, etc.) mapping cleanly onto J2V's `Display` variants.
  - Add `BorderStyle::Auto` (for `outline-style: auto`, painting a clean solid focus-ring fallback in `borders.rs`).
  - Add `ObjectFit::ScaleDown` (render as `min(none, contain)` in `image_node.rs` and `video.rs` — closes the `⚠️` partial gap on `object-fit`!).

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Confirm zero new `xfail` keys added, `wpt_xfail.json` total count strictly decreased, and zero non-test `unwrap()`/`expect()`/`panic!()`/`unsafe`.
