# Phase 6: Final Two-Tier Coverage Report, Checklist Sync & Full Self-Check

**Prerequisites:** Phases 1–5 complete and green.  
**Goal:** Refresh `docs/plans/wpt-property-port/COVERAGE_REPORT.md` with post-Phase-5 pass rates for **both** Tier-1 (`implemented`) conformance and Tier-2 (`roadmap`) readiness, update any CSS docs/checklists if Phase 5 closed known gaps, verify WPT determinism, and run the complete repository self-check.

---

## 1. Step-by-Step Instructions

1. **Refresh Two-Tier Coverage Report:**
   - Run `python3 scripts/import-wpt-properties.py --audit-coverage`.
   - Update `docs/plans/wpt-property-port/COVERAGE_REPORT.md` with:
     - **Tier 1 (Implemented Property Conformance):** Phase 4 baseline vs. Phase 5 final pass/xfail counts (exact delta `+N passing / -N xfail`), per-module breakdown for `j2v-css` (`wpt_properties`) and `j2v-animation` (`wpt_interpolation`), and list of any implemented properties lacking static WPT files.
     - **Tier 2 (Roadmap Readiness):** Total `❌` properties from `docs/plans/css-checklist.md` §0–§16 that already have locked WPT vectors in `wpt_vectors/`, total pre-imported roadmap cases ready to auto-activate via `PROMOTE_ROADMAP_PROPERTY`, and any roadmap properties without static WPT files.
2. **Sync Docs & Checklists (Only If Phase 5 Added New Values/Keywords or Promoted Properties):**
   - If Phase 5 added newly supported CSS keywords/shorthands (e.g., `opacity: 50%`, 4-value `border-radius`, etc.), update `docs/reference/css-styles.md`, `docs/agent/css-styles.md`, and any matching rows/notes in `docs/plans/css-checklist.md`.
   - If `docs/agent/` was touched, sync generated skills:
     ```bash
     cargo build -p j2v-cli
     ./target/debug/j2v skill install --skill all --force
     ```
3. **Verify Full Suite & Determinism:**
   ```bash
   python3 scripts/check-docs.py
   python3 scripts/import-wpt-properties.py --self-test
   if [ -d /tmp/wpt/.git ]; then
     python3 scripts/import-wpt-properties.py --wpt-dir /tmp/wpt --check
   fi
   cargo check --workspace --locked
   cargo test --workspace
   bash scripts/selfcheck.sh
   ```
   *(Note: If running on a headless container without Skia system libs `-lfreetype`/`-lfontconfig`/`-lEGL`/`-lGL` or `pkg-config`/`alsa`, run `cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout -p j2v-animation -p j2v-template -p j2v-docs` plus `cargo check -p j2v-render --tests`, and report clearly which binary link tests require host system libs.)*
4. **Cleanliness Check:**
   - Confirm `git status -sb` has zero untracked scratch files outside `.j2v/` and zero WPT `.html` files inside `/workspace/j2v`.
   - Confirm `Cargo.lock` has zero newly added external crates.
   - Mark Phase 6 `[x]` in `docs/plans/wpt-property-port/README.md`.
