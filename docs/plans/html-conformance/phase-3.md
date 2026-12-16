# Phase 3: Static UI Chrome, Gauges, Disclosure & Modal Tags (9 Promoted Tags)

**Prerequisites:** Phase 2 complete and green.  
**Goal:** Promote **9** non-widget UI chrome, gauge, disclosure, and dialog HTML tags (`<label>`, `<button>`, `<fieldset>`, `<legend>`, `<form>`, `<meter>`, `<details>`, `<summary>`, `<dialog>`) from `⚠️`/`❌` to `✅` with authentic visual layout and Skia rendering driven purely by node `attrs` and `style` (zero browser interactivity).

---

## 1. Tags Promoted in Phase 3 (9 Total)

| Tag | Section | Visual Layout & Skia Rendering Behavior |
| :--- | :---: | :--- |
| `<label>` | §8 | Promote to `KNOWN_TAGS` (already inline in `INLINE_TAGS` and painted as text in `painter.rs`). |
| `<form>` | §8 | Semantic block container (accepts children and styles cleanly). |
| `<button>` | §8 | Visual button box: UA defaults (only when author leaves field `None`) — `display: inline-flex`, `align-items: center`, `justify-content: center`, `padding: 6px 14px`, `border: 1px solid #767676`, `border-radius: 4px`, `background-color: #efefef`, `color: #000000`. If `attrs.disabled` is present/truthy, apply `0.5` opacity dim. Renders `content` or child nodes. |
| `<fieldset>` & `<legend>` | §8 | `<fieldset>` gets UA `border: 1px solid #c0c0c0`, `padding: 10px 12px 12px`, `border-radius: 2px`. If the first child is `<legend>`, lay out `<legend>` straddling the top border edge and **gap/cut out** the top border stroke behind the `<legend>`'s bounding rect in `painter.rs` / `borders.rs` (classic HTML fieldset look!). |
| `<meter>` | §8 (`❌` → `✅`) | Dedicated Skia visual gauge bar (new helper `crates/j2v-render/src/form_controls.rs`): reads `attrs.value` (default `0.0`), `min` (`0.0`), `max` (`1.0`), `low`, `high`, `optimum` (`(min+max)/2`). Default intrinsic size `120×16px` (`border-radius: 8px`). Computes normalized fill ratio `(value - min)/(max - min)` and HTML standard sub-optimal color band: **green** (`#22c55e`) when value is in the optimum region, **amber** (`#f59e0b`) when one band away, **red** (`#ef4444`) when two bands away (or author `color` override). Animatable via `animations` on `attrs.value`! |
| `<details>` & `<summary>` | §9 | Visual disclosure container: check `attrs.open` (truthy if present and not `"false"`/`false`). When **closed**, layout/paint ONLY the `<summary>` child (or synthesize a default `"Details"` label if omitted) with a crisp `▸` disclosure triangle. When **open**, paint `▾` on `<summary>` and layout/paint all remaining children below it! |
| `<dialog>` | §9 | Visual modal box: check `attrs.open` (truthy if present and not `"false"`/`false`). When **closed**, behaves like `display: none` (skipped in layout & paint!). When **open**, applies UA defaults (when unset): `background-color: #ffffff`, `color: #000000`, `border: 1px solid #000000`, `padding: 16px`, `border-radius: 6px`, subtle drop shadow. |

---

## 2. Files to Touch

1. **`crates/j2v-types/src/validator/fuzzy.rs` & `schema_spec.rs`:** Add all 9 tags to `KNOWN_TAGS` and schema categories.
2. **`crates/j2v-types/src/computed.rs` / `style.rs`:** Add UA defaults for `<button>`, `<fieldset>`, `<dialog>` (strictly filling `None` slots only).
3. **`crates/j2v-render/src/form_controls.rs` (Create):** Pure-Rust Skia rendering module for `<meter>` (and Phase 4 form controls), keeping `painter.rs` clean and allocation-free when unused.
4. **`crates/j2v-render/src/layout_bridge.rs` & `crates/j2v-render/src/painter.rs`:**
   - Filter closed `<details>` non-`<summary>` children and closed `<dialog>` nodes cleanly in layout & paint (respecting `attrs.open`).
   - Paint `<summary>` disclosure triangle (`▸`/`▾`) and `<fieldset>` top-border cutout for `<legend>`.
   - Dispatch `"meter"` in `painter.rs` and give `"meter"` intrinsic `120×16` default sizing in `layout_bridge.rs`.

---

## 3. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template --locked
cargo check -p j2v-render --tests --locked
python3 scripts/check-docs.py
```
- Add unit tests verifying:
  - `<meter>` region color math (optimum green vs. warning amber vs. critical red, plus clamping out-of-range values).
  - Closed vs. open `<details>` child visibility and `<dialog>` open/closed visibility.
  - Validator acceptance of all 9 tags.
