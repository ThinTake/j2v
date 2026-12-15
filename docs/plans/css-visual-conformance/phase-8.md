# Phase 8: Pending Visual Properties Batch 5 — Editorial Lists, CSS Counters & Multi-Column Layouts (15 Properties)

**Prerequisites:** Phase 7 complete and green.  
**Goal:** Implement the final 15 Baseline editorial & structured-content visual properties — list markers (`list-style*`), CSS counters (`counter-*` + `content: counter()`), and multi-column magazine layouts (`columns`, `column-count`, `column-width`, `column-rule*`, `column-span`) — activating **380+ pre-imported WPT vectors**.

---

## 1. Properties Implemented in Phase 8 (15 Total)

| Group | Properties (Count) | Pre-Imported WPT Vectors | Visual & Engine Architecture |
| :--- | :--- | ---: | :--- |
| **Editorial List Markers** | `list-style`, `list-style-type`, `list-style-position`, `list-style-image` (4) | 134 CSS + 7 interp | Inherited `list-style-type` (`disc`, `circle`, `square`, `decimal`, `decimal-leading-zero`, `lower-alpha`, `upper-alpha`, `lower-roman`, `upper-roman`, `none`, or custom string `"→ "`), `list-style-position` (`outside` \| `inside`), `list-style-image` (`none` \| `url(...)`), and `list-style` shorthand. At load/cascade time (in `j2v-css/src/cascade.rs` or `computed.rs`, alongside `::before`/`::after` synthesis!): for `<li>` (or `display: list-item`), synthesize a deterministic `__j2v_marker` virtual child or marker glyph/image positioned outside (hanging left/RTL-right in padding gutter) or inside the first line! Default UA markers: `ul > li` → `disc`, `ol > li` → `decimal`. |
| **CSS Counters & `content: counter()`** | `counter-reset`, `counter-increment`, `counter-set` (3) | 109 CSS | Load-time tree-order counter evaluator pass in `crates/j2v-css/src/cascade.rs` (runs once before timeline evaluation, zero per-frame cost!): maintains scoped counter stacks following CSS Lists 3 (`counter-reset` creates scope, `counter-increment` adds delta, `counter-set` assigns value, implicit `list-item` counter for `<ol>`/`<li>`). Resolves `counter(name [, style])` and `counters(name, sep [, style])` inside `content` on `::before`/`::after` pseudo-nodes — closing the `⚠️` partial gap on `content` for numbered step badges and syllabus callouts! |
| **Multi-Column Magazine Layouts** | `columns`, `column-count`, `column-width`, `column-rule`, `column-rule-width`, `column-rule-style`, `column-rule-color`, `column-span` (8) | 139 CSS + 18 interp | Parse `column-count` (`auto` \| `<integer >= 1>`), `column-width` (`auto` \| `<length >= 0>`), `columns` shorthand, `column-rule` (`<width> \|\| <style> \|\| <color>`), and `column-span` (`none` \| `all`). In `crates/j2v-layout/src/engine.rs` / `converter.rs`: when a block container has `column-count` or `column-width` active, compute effective column count `N` and column width `W = (available - (N-1)*column_gap) / N`, partition non-spanning children across `N` balanced vertical tracks (breaking around `column-span: all` full-width headers!). In `crates/j2v-render/src/painter.rs` / `borders.rs`: paint crisp vertical `column-rule` lines (`solid`/`dashed`/`dotted`/`double`) centered inside each column gap! |

---

## 2. Key Technical Details & Guardrails

1. **Load-Time Determinism (Zero Render-Loop Overhead):**
   - Counter evaluation (`counter-reset`/`increment`/`set` → `content: counter()`) and list marker synthesis happen strictly once during `apply_project_stylesheets` / `compute_node_styles`.
   - `j2v-render` receives plain resolved text/image marker nodes and standard column coordinates + `column-rule` metadata.
2. **Backward Compatibility for Existing `examples/*.json`:**
   - Check existing examples using `<ul>`/`<ol>`/`<li>` to verify default UA `list-style-type` doesn't unexpectedly break existing custom-styled cards (if an `<li>` explicitly sets `list-style: none` or `display: flex`, omit the default bullet marker — matching browser behavior where `display: flex` overrides `display: list-item`!).
3. **Animatable Tracks (`j2v-animation`):**
   - Wire interpolation for `column-count`, `column-width`, `column-rule-width`, and `column-rule-color` (activating 18 pre-imported interpolation WPT vectors!).
4. **WPT Promotion:**
   - Add all 15 camelCase names to `KNOWN_CSS_PROPERTIES`, add serializers in `serializer.rs`, and remove all 15 from `unimplemented_properties` in `wpt_xfail.json` and `wpt_interpolation_xfail.json`.

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation --locked
cargo check -p j2v-render --tests --locked
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
- Add unit tests covering:
  - Nested `counter-reset` / `counter-increment` / `counter-set` with `content: counter(step, upper-roman)` on `::before`.
  - `ol`/`ul` automatic markers + `display: flex` suppressing default markers.
  - Multi-column layout balancing (`column-count: 3; column-gap: 24px; column-span: all` header) in `j2v-layout`.
