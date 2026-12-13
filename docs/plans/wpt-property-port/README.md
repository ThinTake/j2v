# J2V WPT Per-Property CSS Conformance Port — Master Plan

**Goal:** Port upstream Web Platform Tests (WPT) per-property CSS suites (`parsing/*-valid.html`, `parsing/*-invalid.html`, `parsing/*-computed.html`, `inheritance.html`, and `animation/*-interpolation.html`) for **all 416 video-relevant CSS properties** in `docs/plans/css-checklist.md` (Sections 0–16: both the **223** currently implemented `KNOWN_CSS_PROPERTIES` and the **~195 `❌` roadmap properties**) into fast, offline, native Rust integration tests (`crates/j2v-css/tests/wpt_properties.rs` and `crates/j2v-animation/tests/wpt_interpolation.rs`) with **machine-verifiable WPT equivalence** and **zero new external crates in `Cargo.lock`**.

---

## 1. Two-Tier Conformance Model (`implemented` + `roadmap`)

Importing all 416 properties from `docs/plans/css-checklist.md` upfront turns the committed WPT vector suite into both a live conformance test suite AND a ready-to-activate TDD spec for every future CSS property.

To avoid false passes (where `test_invalid_value("flex-flow", "garbage")` would falsely pass because J2V rejects *every* value for an unimplemented property) and avoid thousands of noisy per-case xfail lines, both Rust harnesses enforce a **two-tier model**:

| Tier | Property Source | Runtime Behavior | Promotion Ratchet |
| :--- | :--- | :--- | :--- |
| **Tier 1 (`implemented`)** | Present in `j2v_types::validator::fuzzy::KNOWN_CSS_PROPERTIES` (plus accepted aliases `-webkit-text-stroke*`, `grid-*-gap`) | Every vector executes (`valid`, `invalid`, `computed`, `inherited`, `not_inherited`, `interpolation`); known gaps tracked per-case in `wpt_xfail.json` (`entries`) | Fixing a bug triggers **`XPASS`** panic until removed from `entries` |
| **Tier 2 (`roadmap`)** | Listed as `❌` in `docs/plans/css-checklist.md` §0–§16 (not yet in `KNOWN_CSS_PROPERTIES`) | Vectors are still extracted into `wpt_vectors/*.json`, and tracked **once per property** in `wpt_xfail.json` (`unimplemented_properties`). Skipped as `roadmap` (never counted as passing!) | The moment a property is added to `KNOWN_CSS_PROPERTIES`, the Rust test **panics (`PROMOTE_ROADMAP_PROPERTY`)** until removed from `unimplemented_properties`, immediately activating all its pre-imported WPT tests |

---

## 2. Core Verification Design (Preventing Agent Drift)

Never allow coding agents to hand-transcribe WPT test cases into Rust. Parity with upstream WPT is enforced by **5 mechanical gates**:

1. **Deterministic Extractor (`scripts/import-wpt-properties.py`):** Extracts upstream WPT calls directly from a pinned WPT commit into locked JSON vector files (`wpt_vectors/*.json`) with `wpt_commit`, `wpt_path`, and `source_sha256`, filtered against the union of `KNOWN_CSS_PROPERTIES` and `docs/plans/css-checklist.md` §0–§16. Agents **never** hand-edit `wpt_vectors/*.json`.
2. **Optional Chromium Oracle (`scripts/verify-wpt-vectors-chromium.mjs`):** Validates extracted JSON vectors (both implemented and roadmap!) against headless Chromium when available, catching extractor bugs before committing vectors.
3. **Single `xfail` Manifest with Triple Ratchet (`XPASS`, `STALE_XFAIL`, `PROMOTE_ROADMAP_PROPERTY`):** Every file in `wpt_vectors/` MUST be registered in `manifest.json`. Every Tier-1 case MUST pass or be explicitly justified in `entries`. Every Tier-2 roadmap property MUST be listed in `unimplemented_properties` (and MUST NOT already exist in `KNOWN_CSS_PROPERTIES`).
4. **Canary `#[should_panic]` Self-Tests:** Both Rust harnesses contain mandatory negative tests proving `check_valid`, `check_invalid`, `check_computed`, `check_inherited`, `check_not_inherited`, `interpolation`, `XPASS`, `STALE_XFAIL`, and `PROMOTE_ROADMAP_PROPERTY` all genuinely panic on broken inputs.
5. **Dual Cross-Check:** Per-property vectors run in `cargo test --workspace` in < 2s; end-to-end visual/layout reftests remain in `tools/j2v-wpt` (`REF`, `ATT`, `CRA`).

---

## 3. Phase Schedule (Execute Strictly in Order)

| Phase | Document | Scope | Primary Targets | Status |
| :--- | :--- | :--- | :--- | :---: |
| **Phase 1** | [`phase-1.md`](./phase-1.md) | Expanded sparse WPT fetch helper (42 CSS dirs), deterministic Python extractor covering all 416 checklist properties (`--check`, `--audit-coverage`, `--self-test`), and optional Chromium oracle | `scripts/fetch-wpt-sparse.sh`, `scripts/import-wpt-properties.py`, `scripts/verify-wpt-vectors-chromium.mjs` | [x] |
| **Phase 2** | [`phase-2.md`](./phase-2.md) | Native Rust property test harness (`wpt_properties`), CSSOM serializer, two-tier `wpt_xfail.json` (`entries` + `unimplemented_properties`) ratchet, and 8 canary `#[should_panic]` tests | `crates/j2v-css/Cargo.toml`, `crates/j2v-css/tests/wpt_properties/` | [ ] |
| **Phase 3** | [`phase-3.md`](./phase-3.md) | Native Rust animation interpolation harness (`wpt_interpolation`), two-tier `wpt_interpolation_xfail.json` ratchet, and 5 canary `#[should_panic]` tests | `crates/j2v-animation/Cargo.toml`, `crates/j2v-animation/tests/wpt_interpolation.rs` | [ ] |
| **Phase 4** | [`phase-4.md`](./phase-4.md) | Run sparse WPT import (all 416 properties), optional Chromium oracle, honest Tier-1 `entries` + Tier-2 `unimplemented_properties` baseline triage, and `COVERAGE_REPORT.md` | `crates/j2v-css/tests/wpt_vectors/`, `crates/j2v-animation/tests/wpt_vectors/`, `docs/plans/wpt-property-port/COVERAGE_REPORT.md` | [ ] |
| **Phase 5** | [`phase-5.md`](./phase-5.md) | Targeted high-ROI CSS bug-fix wave across `j2v-types`, `j2v-css`, and `j2v-animation`, ratcheting Tier-1 `entries` strictly downward (vectors read-only) | `crates/j2v-types/`, `crates/j2v-css/`, `crates/j2v-animation/`, `wpt_xfail.json` | [ ] |
| **Phase 6** | [`phase-6.md`](./phase-6.md) | Final two-tier coverage report refresh (Implemented Conformance + Roadmap Readiness), `css-checklist.md` / docs sync, `scripts/check-docs.py`, full workspace tests & `scripts/selfcheck.sh` | `docs/plans/`, `scripts/` | [ ] |

---

## 4. Global Non-Negotiable Invariants (Read Before Every Phase)

1. **Zero New External Crates in `Cargo.lock`:**
   - Use only `serde.workspace = true`, `serde_json.workspace = true`, and `j2v-css.workspace = true` (as `[dev-dependencies]` where needed). Verify with `cargo check --workspace --locked` after every phase.
2. **Never Hand-Edit Extracted Vectors:**
   - `crates/j2v-css/tests/wpt_vectors/*.json` and `crates/j2v-animation/tests/wpt_vectors/*.json` MUST only be written by `scripts/import-wpt-properties.py`.
   - Never delete failing vectors or weaken expected values to hide a J2V bug. Record unimplemented Tier-1 gaps in `entries` and unimplemented Tier-2 properties in `unimplemented_properties`.
3. **Zero Panics / `unsafe` in Non-Test Library Code:**
   - Any CSS engine fix in Phase 5 MUST obey `AGENTS.md` §3: no `unwrap()`, `expect()`, `panic!()`, or `unsafe` in non-test library code, and zero allocations/parsing in `crates/j2v-render/src/painter.rs` hot loops.
4. **Preserve Workspace Crate Dependency Graph:**
   - `j2v-types` → `j2v-css` → `j2v-timeline` → `j2v-animation` / `j2v-layout` / `j2v-render`.
   - `j2v-css` may appear in `j2v-animation`'s **`[dev-dependencies]` ONLY** (never `[dependencies]`).
5. **No External WPT Checkout Inside `/workspace/j2v`:**
   - Clone WPT strictly into `/tmp/wpt` (outside the git repo). Never commit WPT `.html` files into `/workspace/j2v`!
   - Put any temporary logs or oracle outputs strictly in `.j2v/` (git-ignored).
6. **Pre-Build Doc Integrity Gate:**
   - Run `python3 scripts/check-docs.py` before every commit that touches Markdown files.

---

## 5. Orchestrator + Worker Overnight Execution Rules

- **Orchestrator (smart model):** Owns sequencing, git commits, invariant auditing, `wpt_vectors/` immutability checks, Tier-1 `entries` and Tier-2 `unimplemented_properties` tracking, and deciding whether to retry (max 3 attempts per phase) or halt safely.
- **Worker (code-writing model):** Implements strictly one phase at a time, runs that phase's verification commands, and stops **without** running `git commit` or `git push`.
- **Unattended Safety:**
  - Never run `git push --force` or destructive `git reset --hard`.
  - If a phase still fails after 3 targeted repair attempts, commit nothing for the failed phase, write the exact failure log to `.j2v/wpt-port-blocker.log`, write a morning status summary to `.j2v/wpt-port-morning-report.md`, and stop cleanly so all earlier green commits remain intact on `main`.
  - Do NOT auto-push unless explicitly enabled by the user.
