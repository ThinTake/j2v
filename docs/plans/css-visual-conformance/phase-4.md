# Phase 4: Pending Visual Properties Batch 1 — Layout Shorthands, Logical Overflow, Image Sampling & Tables (12 Properties)

**Prerequisites:** Phases 1–3 complete and green.  
**Goal:** Implement the first 12 Baseline pending visual properties end-to-end (AST, parser, cascade, layout/renderer, validator `KNOWN_CSS_PROPERTIES`, and WPT promotion out of `unimplemented_properties`), activating **480+ pre-imported WPT vectors**.

---

## 1. Properties Implemented in Phase 4 (12 Total)

| Property | Category | Pre-Imported WPT Vectors | Implementation Strategy |
| :--- | :--- | ---: | :--- |
| `flex-flow` | Flexbox shorthand | 26 | Expand `<flex-direction> \|\| <flex-wrap>` into `flex_direction` + `flex_wrap` (resetting omitted sub-property to initial `row` / `nowrap` per CSS shorthand rules). |
| `place-content` | Alignment shorthand | 61 | Expand `<align-content> <justify-content>?` (single value applies to both) into `align_content` + `justify_content`. |
| `place-items` | Alignment shorthand | 65 | Expand `<align-items> <justify-items>?` into `align_items` + `justify_items`. |
| `place-self` | Alignment shorthand | 57 | Expand `<align-self> <justify-self>?` into `align_self` + `justify_self`. |
| `grid-template` | Grid shorthand | 108 | Expand `none`, `<rows> / <columns>`, and named area + track syntax into `grid_template_rows`, `grid_template_columns`, `grid_template_areas`. |
| `grid` | Grid shorthand | 83 | Expand `grid-template` form OR `auto-flow [dense]` + `grid-auto-rows`/`grid-auto-columns` into existing grid longhands. |
| `overflow-inline` | Logical overflow | 6 | Map to `overflow_x` (horizontal writing mode). |
| `overflow-block` | Logical overflow | 7 | Map to `overflow_y` (horizontal writing mode). |
| `container` | Container query shorthand | 62 | Expand `<container-name> [ / <container-type> ]` into `container_name` + `container_type` (defaulting `container_type` to `normal` when omitted). |
| `word-wrap` | Legacy standard alias | 10 | Alias directly to `overflow_wrap` (`normal` / `break-word` / `anywhere`). |
| `image-rendering` | Visual image sampling | 13 | New typed `Style.image_rendering: Option<ImageRendering>` (`Auto`, `Smooth`, `HighQuality`, `CrispEdges`, `Pixelated`); inherited! Wire into Skia `SamplingOptions` (`FilterMode::Nearest` for `Pixelated`/`CrispEdges`, Mitchell/Cubic for `Auto`/`Smooth`/`HighQuality`) in `image_node.rs`, `video.rs`, and `shapes.rs` (background images). |
| `empty-cells` | Table visuals | 7 | New typed `Style.empty_cells: Option<EmptyCells>` (`Show`, `Hide`); inherited! Wire into `crates/j2v-render/src/table_node.rs`: when `Hide` and `border-collapse: separate`, skip painting cell background/border for cells with no visible text/child content. |

---

## 2. Files to Touch

1. **`crates/j2v-types/src/style.rs`:**
   - Add `ImageRendering` and `EmptyCells` enums (`#[serde(rename_all = "kebab-case")]`).
   - Add `image_rendering` and `empty_cells` fields on `Style`, plus `for_each_style_field!` and `_assert_all_style_fields_listed`.
   - Add shorthand fields or serde support (`flex_flow`, `place_content`, `place_items`, `place_self`, `grid`, `grid_template`, `overflow_inline`, `overflow_block`, `container`, `word_wrap` via `#[serde(alias = ...)]` or typed expansion during load/deserialization so BOTH CSS stylesheets AND JSON `style: { placeItems: "center" }` work!).
2. **`crates/j2v-types/src/style_string.rs` & `crates/j2v-css/src/declarations.rs`:**
   - Parse and validate all 12 properties cleanly (rejecting invalid combinations and preserving shorthand reset semantics).
3. **`crates/j2v-types/src/computed.rs`:**
   - Propagate `image_rendering` and `empty_cells` as **inherited** properties (`style.image_rendering.or(parent.image_rendering)`, `style.empty_cells.or(parent.empty_cells)`).
4. **`crates/j2v-types/src/validator/fuzzy.rs`:**
   - Add all 12 camelCase names to `KNOWN_CSS_PROPERTIES` (keeping alphabetical order).
5. **`crates/j2v-render/src/image_node.rs`, `video.rs`, `shapes.rs`, `table_node.rs`:**
   - Wire `ImageRendering` → Skia `SamplingOptions` and `EmptyCells::Hide` → table cell painting.
6. **`crates/j2v-css/tests/wpt_properties/serializer.rs` & `crates/j2v-css/tests/wpt_xfail.json`:**
   - Add CSSOM serializers for all 12 properties.
   - Remove all 12 from `unimplemented_properties` (required by `PROMOTE_ROADMAP_PROPERTY` ratchet!) and verify the newly activated 480+ WPT tests pass (triage only genuinely out-of-scope sub-cases if any).

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Verify `unimplemented_properties` count dropped by **12** (`158 → 146` in `j2v-css`), and add unit tests covering `ImageRendering` sampling helper, `EmptyCells::Hide`, and all 8 shorthands.
