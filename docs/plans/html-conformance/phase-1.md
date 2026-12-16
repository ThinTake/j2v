# Phase 1: CSS Audit Polish + Sectioning Landmarks, Block Text Tags & `<hr>`/`<ol>`/`<ul>`/`<li>` Upgrades (19 Promoted Tags)

**Prerequisites:** Read [`README.md`](./README.md) and `/workspace/j2v/AGENTS.md`.  
**Goal:**
1. Fix the 3 concrete polish bugs surfaced during the CSS Visual Conformance post-implementation review.
2. Promote all **19** sectioning landmark (§0) and block text content (§1) HTML tags from `⚠️` to `✅` with spec-aligned UA defaults.
3. Upgrade existing `✅` tags `<hr>`, `<ol>`, `<ul>`, and `<li>` so HTML attributes (`start`, `reversed`, `type`, `value`) and default UA visuals work out of the box without breaking any existing `examples/*.json`.

---

## 1. Part A — Carryover CSS Audit Fixes

1. **`style_has_animatable_paint_props` missing multi-column fields (`crates/j2v-animation/src/css_animation.rs:99–162`):**
   - Add `|| st.column_count.is_some() || st.column_width.is_some() || st.column_rule_width.is_some() || st.column_rule_color.is_some()` so `@keyframes` animating only multi-column properties are not silently skipped by `painter.rs`'s zero-clone fast path!
   - Add a unit test verifying `style_has_animatable_paint_props` returns `true` for each of those 4 fields.
2. **IFC `InlineRunItem::TextSpan` text-property parity (`crates/j2v-render/src/layout_bridge.rs`, `crates/j2v-render/src/text.rs`):**
   - Forward `text_decoration_line` (in addition to `text_decoration`), `webkit_text_fill_color`, `font_stretch`, and `font_variation_settings` into `InlineRunItem::TextSpan` and `create_inline_paragraph` (and hash them in `hash_inline_run_key`!) so Phase 2's inline tags (`<u>`, `<s>`, `<del>`, `<ins>`, hollow stroked spans) render identically inside IFC paragraphs and standalone.
3. **`column-rule` clipping around `column-span: all` (`crates/j2v-render/src/painter.rs:1389`, `crates/j2v-render/src/borders.rs`):**
   - When a multi-column container has any direct child with `style.column_span == Some(ColumnSpan::All)`, split vertical `column-rule` segments above/below the spanner's layout rect (from `layout.node_bounds`) instead of drawing the rule behind/through the spanning header.

---

## 2. Part B — Promote 19 Sectioning & Block Text Tags

### 2.1 Sectioning Landmarks (§0 — 11 Tags)
Add to `KNOWN_TAGS` (`crates/j2v-types/src/validator/fuzzy.rs`) and `schema_spec.rs`:
- `body`, `header`, `footer`, `main`, `section`, `article`, `aside`, `nav`, `hgroup`, `search`, `address`.
- **UA Defaults (`crates/j2v-types/src/style.rs` & `computed.rs`):**
  - `<address>`: UA `font_style: Some(FontStyle::Italic)`.
  - All 11 tags act as standard block/flex layout containers (inheriting J2V's container layout rules when `display` is unset so existing author expectations stay consistent; in HTML-style CSS documents via `tools/j2v-wpt`, they match block element selectors cleanly).

### 2.2 Block Text Content (§1 — 8 Tags)
Add to `KNOWN_TAGS` and `schema_spec.rs`:
- `blockquote`, `figure`, `figcaption`, `dl`, `dt`, `dd`, `pre`, `menu`.
- **UA Defaults (applied ONLY when the author left the corresponding `Style` field `None`!):**
  - `<blockquote>`: `margin_inline_start: 40px`, `margin_inline_end: 40px` (or physical left/right respecting `direction`).
  - `<figure>`: `margin_inline_start: 40px`, `margin_inline_end: 40px`.
  - `<dd>`: `margin_inline_start: 40px`.
  - `<pre>`: `white_space: WhiteSpace::Pre`, `font_family: "monospace"` (resolved via `FontRegistry` monospace fallback).
  - `<menu>`: behaves identically to `<ul>` (already recognized in `cascade.rs:1443` for implicit `list-item` counter reset; default `list-style-type: disc`).

---

## 3. Part C — Upgrade Existing `<hr>`, `<ol>`, `<ul>`, `<li>` Semantics

1. **`<hr>` Default Visual Rule (`crates/j2v-render/src/painter.rs`, `crates/j2v-layout/src/converter.rs`):**
   - When `node.tag.eq_ignore_ascii_case("hr")` has NO explicit `height`, `border*`, or `background*`:
     - Layout defaults to `width: 100%` (if `width` is `None`), `height: 1px`, `margin_top: 8px`, `margin_bottom: 8px`.
     - Painter draws a crisp 1px horizontal line using `style.color` (or fallback `#888888` at 50% opacity) when no explicit border/background box was already painted!
     - If the author *did* set `height`/`border`/`backgroundColor`, the author's styles win 100% (preserves all existing `examples/*.json`!).
2. **`<ol>` & `<li>` HTML Attributes (`crates/j2v-css/src/cascade.rs:1428–1480`):**
   - **`<ol start="N">`:** Seed `list-item` counter to `N - 1` (or `N + 1` if `reversed`) so the first `<li>` renders `N`.
   - **`<ol reversed>` (without explicit `start`):** Count direct `<li>` children `K` and seed `list-item` counter to `K + 1`, so 3 items render `3. 2. 1.` instead of `-1. -2. -3.`!
   - **`<ol type="1|a|A|i|I">`:** Map to default `list-style-type`: `"1"` → `decimal`, `"a"` → `lower-alpha`, `"A"` → `upper-alpha`, `"i"` → `lower-roman`, `"I"` → `upper-roman` (author CSS `list-style-type` still overrides!).
   - **`<li value="N">`:** Set `list-item` counter directly to `N` before rendering the marker so subsequent siblings increment/decrement from `N`.
   - **Default list indentation:** On `<ol>`, `<ul>`, `<menu>` when `padding` / `padding_left` / `padding_inline_start` are unset AND markers are outside, provide subtle default start padding (`24px`) so synthesized `outside` markers don't clip off the left edge (verify zero regressions in existing `tools/j2v-wpt/fixtures/ref/list-style-type-test.html`!).

---

## 4. Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template --locked
cargo check -p j2v-render --tests --locked
python3 scripts/check-docs.py
```
- Add unit tests for:
  - `style_has_animatable_paint_props` with `column_count`/`column_width`/`column_rule_width`/`column_rule_color`.
  - `<ol reversed>` (3 items → `3., 2., 1.`), `<ol start="5">` (`5., 6.`), `<ol type="A">` (`A., B.`), and `<li value="10">` (`10., 11.`).
  - Validator acceptance of all 19 promoted tags and UA defaults on `<address>`, `<pre>`, `<blockquote>`, `<dd>`.
