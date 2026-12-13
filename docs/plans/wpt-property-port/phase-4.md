# Phase 4: Upstream WPT Vector Import (All 416 Properties), Oracle Check & Two-Tier Baseline Triage

**Prerequisites:** Phases 1–3 complete and green.  
**Goal:** Fetch the expanded 42-directory sparse upstream WPT checkout into `/tmp/wpt`, generate the locked `wpt_vectors/*.json` files covering **all 416 properties** from `docs/plans/css-checklist.md` §0–§16 (both Tier-1 `implemented` and Tier-2 `roadmap`), run the optional Chromium oracle, refine test serializer gaps without weakening assertions, populate honest `unimplemented_properties` (Tier 2) and `entries` (Tier 1) baselines, and generate `docs/plans/wpt-property-port/COVERAGE_REPORT.md`.

---

## 1. Step-by-Step Execution

### Step 4.1 — Fetch Sparse WPT & Extract Locked Vectors
```bash
bash scripts/fetch-wpt-sparse.sh /tmp/wpt
python3 scripts/import-wpt-properties.py --wpt-dir /tmp/wpt
python3 scripts/import-wpt-properties.py --wpt-dir /tmp/wpt --check
```
- Confirm `crates/j2v-css/tests/wpt_vectors/manifest.json` and `crates/j2v-animation/tests/wpt_vectors/manifest.json` contain non-zero extracted modules and cases across **both** `implemented` and `roadmap` tiers!
- Confirm `--check` exits `0` (determinism proven!).

### Step 4.2 — Optional Chromium Oracle Validation
```bash
node scripts/verify-wpt-vectors-chromium.mjs --allow-skip
```
- If Chromium runs and flags any **extractor mismatches** (on either implemented or roadmap vectors), fix `scripts/import-wpt-properties.py` and re-run `--wpt-dir /tmp/wpt` + `--check` until Chromium mismatches are `0`.
- If Chromium is not installed, record `ORACLE_SKIPPED` cleanly in `COVERAGE_REPORT.md` and proceed.

### Step 4.3 — Populate Tier-2 `unimplemented_properties` & Triage Tier-1 `entries`

1. **Populate Tier-2 `unimplemented_properties`:**
   - Every property present in `wpt_vectors/` that is NOT in `KNOWN_CSS_PROPERTIES` (i.e. `❌` in `docs/plans/css-checklist.md`) gets **one** entry in `unimplemented_properties` inside `crates/j2v-css/tests/wpt_xfail.json` (and `crates/j2v-animation/tests/wpt_interpolation_xfail.json` if it has interpolation vectors):
     ```json
     "flex-flow": "Roadmap property (docs/plans/css-checklist.md §4): not yet in KNOWN_CSS_PROPERTIES"
     ```
   - Verify **zero** `KNOWN_CSS_PROPERTIES` appear in `unimplemented_properties` (the `PROMOTE_ROADMAP_PROPERTY` ratchet enforces this automatically).
2. **Run Tier-1 suites and capture raw failure logs in `.j2v/`:**
   ```bash
   cargo test -p j2v-css --test wpt_properties -- --nocapture 2>&1 | tee .j2v/wpt-props-raw.log
   cargo test -p j2v-animation --test wpt_interpolation -- --nocapture 2>&1 | tee .j2v/wpt-interp-raw.log
   ```
3. **Classify every Tier-1 failure into 3 strict buckets:**
   - **Bucket A — Test Serializer / Equivalence Formatting Gaps (Fix in Phase 4):** Fix formatting mismatches in `serializer.rs` / `wpt_interpolation.rs` while keeping all `#[should_panic]` canaries green!
   - **Bucket B — Genuine J2V Engine Bugs (Record in `entries` with `"category": "engine_bug"` for Phase 5):** NEVER modify `wpt_vectors/*.json` to mask these.
   - **Bucket C — Intentional Scope / Unsupported Sub-Syntax (Record in `entries` with `"category": "intentional_scope"` or `"unsupported_syntax"`):** e.g., Oklab vs legacy sRGB interpolation midpoints, browser-only keywords (`-webkit-fill-available`, `CanvasText`, `anchor()`, `subgrid`, `@scroll-timeline`, overshoot `at < 0 || at > 1`).

### Step 4.4 — Generate `docs/plans/wpt-property-port/COVERAGE_REPORT.md`
Run `python3 scripts/import-wpt-properties.py --audit-coverage` and save a clean Markdown summary in `docs/plans/wpt-property-port/COVERAGE_REPORT.md` with **two progress sections**:
1. **Tier 1 — Implemented Property Conformance:** `wpt_commit`, oracle status, implemented properties covered vs uncovered, `extracted`, `passing`, `xfail` (by category), `skipped_dynamic_calls`, per-module table, and top `"engine_bug"` clusters queued for Phase 5.
2. **Tier 2 — Roadmap Readiness (`css-checklist.md` `❌` properties):** how many of the ~195 `❌` properties already have locked WPT vectors ready to auto-activate upon implementation, total roadmap cases extracted, and per-module breakdown.

---

## 2. Verification Gate (Must Pass Before Phase 5)

```bash
python3 scripts/import-wpt-properties.py --wpt-dir /tmp/wpt --check
python3 scripts/import-wpt-properties.py --audit-coverage
cargo check --workspace --locked
cargo test -p j2v-css --test wpt_properties
cargo test -p j2v-animation --test wpt_interpolation
python3 scripts/check-docs.py
```
Confirm `git status -sb` shows zero files from `/tmp/wpt` or `.j2v/` tracked in git.
