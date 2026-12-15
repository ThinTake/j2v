# Phase 9: Final Conformance Verification, Visual Regression Suite, Docs/Checklist/Skill Sync & `selfcheck.sh`

**Prerequisites:** Phases 1–8 complete and green (all existing visual bugs fixed and all 69 pending Baseline visual properties implemented and promoted out of `unimplemented_properties`).

**Goal:** Prove end-to-end visual fidelity (not just CSS parsing!), bring all documentation, checklists, and generated agent skills into 100% parity with the upgraded engine, and run the complete repository self-check.

---

## 1. Visual Regression & Reftest Verification

1. **Skia Render Tests (`crates/j2v-render/tests/css_visual_conformance.rs`):**
   Add deterministic pixel-verified Skia integration tests covering the newly implemented visual capabilities:
   - `image-rendering: pixelated` vs `auto` (nearest-neighbor crisp blocks on upscaled pixel sprite).
   - Individual transforms (`translate`, `scale`, `rotate`) composed with `transform` and `transform-box`.
   - CSS Motion Path (`offset-path: path("M 0 0 L 200 0"); offset-distance: 50%; offset-rotate: auto`) moving and orienting a node across frames.
   - Variable fonts (`font-variation-settings`), `text-underline-offset`, `text-indent`, and hollow `-webkit-text-fill-color: transparent` + `-webkit-text-stroke`.
   - `border-image` gradient/9-patch border frame and `mask-composite: subtract` / `intersect` multi-layer mask wipe.
   - Editorial `ol`/`ul` list markers, `content: counter(...)` step badges, and 2-column layout with `column-rule`.
   - `object-fit: scale-down` and `empty-cells: hide`.
2. **Standalone `tools/j2v-wpt` Reftests:**
   - Add offline fixtures under `tools/j2v-wpt/fixtures/ref/` for individual transforms, `place-items`, `border-image`, `list-style-type`, and `column-count`, and update `tools/j2v-wpt/baseline.json` (verifying zero regressions on existing fixtures!).

---

## 2. Documentation, Checklist & Skill Synchronization

1. **Refresh `docs/plans/wpt-property-port/COVERAGE_REPORT.md`:**
   - Run `python3 scripts/import-wpt-properties.py --audit-coverage` and record exact final numbers:
     - Implemented properties in catalog: `223 → 292` (`+69` promoted visual properties!).
     - Tier-1 extracted cases, passing rate, and remaining `engine_bug` count (confirming dramatic reduction from `1,467` after Phase 1 draft cleanup + Phases 1–8 fixes).
     - Tier-2 `unimplemented_properties`: only the explicitly excluded bleeding-edge/draft/legacy/non-video properties remain.
2. **Update `docs/plans/css-checklist.md`:**
   - Flip all **69** newly implemented properties from `❌` to `✅` (updating the "At a glance" summary table counts and section counts accurately!).
   - Flip upgraded `⚠️` rows (`object-fit`, `content` counters, etc.) where partial gaps were closed.
   - Clearly annotate excluded bleeding-edge/draft rows so future planning stays clean.
3. **Update Authoring Docs & Generated Agent Skills:**
   - Update `docs/reference/css-styles.md` and `docs/agent/css-styles.md` to document the new visual properties (`translate`/`scale`/`rotate`, `offset-path`/`offset-distance`, `place-*`, `flex-flow`, `grid-template`, `border-image`, `mask-composite`, `font-variation-settings`, `text-underline-offset`, `list-style`, `counter-*`, `columns`/`column-rule`, `image-rendering`, `-webkit-text-fill-color`).
   - Re-sync generated skills:
     ```bash
     cargo build -p j2v-cli
     ./target/debug/j2v skill install --skill all --force
     ```
4. **Update Master Plan Checkboxes:**
   - Mark Phases 1–9 `[x]` in `docs/plans/css-visual-conformance/README.md`.

---

## 3. Final Verification Gate

```bash
# 1. Confirm WPT vectors & Cargo.lock untouched
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/ Cargo.lock

# 2. Pre-build doc & skill integrity gate
python3 scripts/check-docs.py
python3 scripts/import-wpt-properties.py --self-test
python3 scripts/import-wpt-properties.py --audit-coverage

# 3. Full workspace verification
cargo check --workspace --locked
cargo test --workspace --locked
bash scripts/selfcheck.sh
```
*(If executing in a headless Linux container without Skia/ALSA system libs, run `cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template -p j2v-docs --locked` plus `cargo check -p j2v-render --tests --locked` and `cargo check -p j2v-cli --tests --locked`, and note host-only Skia/ALSA link tests clearly.)*
