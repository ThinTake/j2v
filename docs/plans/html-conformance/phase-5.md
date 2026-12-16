# Phase 5: HTML Visual Regression Suite, Checklist/Docs/Skills Sync & Full Self-Check

**Prerequisites:** Phases 1–4 complete and green (all 59 in-scope visual HTML tags implemented and registered in `KNOWN_TAGS`).  
**Goal:** Verify end-to-end visual rendering across every promoted HTML tag group, synchronize `docs/plans/html-checklist.md`, `docs/reference/nodes/`, `docs/agent/`, and generated skills, and run the complete repository self-check.

---

## 1. Visual Regression & Reftest Verification

1. **Skia Render Tests (`crates/j2v-render/tests/html_visual_conformance.rs`):**
   Add deterministic pixel-verified Skia tests covering:
   - Sectioning & block text: `<pre>` preserving whitespace, `<blockquote>`/`<dd>` indentation, `<hr>` default horizontal rule, `<ol reversed start="5" type="A">` + `<li value="10">` markers.
   - Inline semantics & IFC: `<p>` containing `<b>`, `<i>`, `<u>`, `<s>`, `<code>`, `<mark>`, `<sub>`, `<sup>`, `<q>`, `<bdo dir="rtl">`, `<br>`, `<wbr>`, `<del>`, `<ins>` in a single shared `SkParagraph` run.
   - UI chrome & disclosure: `<button>`, `<fieldset>` + `<legend>` top-border cutout, `<meter>` green/amber/red bands, `<details>` closed vs. `open` with `<summary>`, `<dialog>` closed vs. `open`.
   - Static form controls: `<input type="text|password|checkbox|radio|range|color">`, `<textarea>`, `<select>` with nested `<optgroup>`/`<option selected>`, and `<output>`.
   - CSS audit regression test: `@keyframes` animating ONLY `column-rule-color` / `column-rule-width` visibly updates pixels across frames, and `column-span: all` breaks vertical `column-rule` lines cleanly.
2. **Standalone `tools/j2v-wpt` HTML Reftests:**
   - Add offline fixtures under `tools/j2v-wpt/fixtures/ref/` for `<hr>`, `<ol reversed>`, `<br>` in IFC, `<mark>`/`<u>`/`<s>`, and `<details open>`, and update `tools/j2v-wpt/baseline.json` (zero regressions on existing 11 fixtures!).

---

## 2. Documentation, Checklist & Skill Synchronization

1. **Update `docs/plans/html-checklist.md`:**
   - Flip all **59** promoted tags from `⚠️`/`❌` to `✅` and update notes for `<hr>`, `<ol>`, `<ul>`, `<li>`.
   - Update the "At a glance" summary and per-section counts accurately:
     - **104 page-building tag rows** — **90 `✅` supported · 0 `⚠️` generic fallback · 14 `❌` excluded (plan §2B)**.
     - Update `KNOWN_TAGS` total (`59 → 118`: `90` HTML + `28` J2V-only).
   - Annotate the 14 excluded `❌` rows with `excluded (html-conformance §2B)`.
2. **Update Reference & Agent Docs + Skills:**
   - Document the new semantic HTML tags, UA defaults, and static UI mockup controls (`<meter>`, `<details>`/`<summary>`, `<dialog>`, `<input>`, `<textarea>`, `<select>`) in `docs/reference/nodes/` and `docs/agent/`.
   - Rebuild & sync skills when host Skia/ALSA libs allow (`cargo build -p j2v-cli && ./target/debug/j2v skill install --skill all --force`), or verify `python3 scripts/check-docs.py` passes cleanly.
3. **Mark Phases 1–5 `[x]`** in `docs/plans/html-conformance/README.md`.

---

## 3. Final Verification Gate

```bash
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock
python3 scripts/check-docs.py
python3 scripts/import-wpt-properties.py --self-test
python3 scripts/import-wpt-properties.py --audit-coverage
cargo check --workspace --locked
cargo test --workspace --locked
bash scripts/selfcheck.sh
```
*(In headless Linux containers lacking Skia/ALSA system libs for binary linking, run `cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template -p j2v-docs --locked` plus `cargo check -p j2v-render --tests --locked`, `cargo check -p j2v-cli --tests --locked`, and `cargo check --manifest-path tools/j2v-wpt/Cargo.toml --tests`, noting host-only link tests clearly.)*
