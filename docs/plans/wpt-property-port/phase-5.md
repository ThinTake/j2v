# Phase 5: Targeted CSS Bug-Fix Wave & Tier-1 `xfail` Ratchet-Down

**Prerequisites:** Phase 4 complete and green, with `COVERAGE_REPORT.md` listing the top Tier-1 `"engine_bug"` clusters from `wpt_xfail.json` and `wpt_interpolation_xfail.json`.

**Goal:** Fix the highest-impact real CSS bugs discovered by the WPT property suites in `crates/j2v-types`, `crates/j2v-css`, and `crates/j2v-animation`, ratcheting the Tier-1 `entries` xfail count strictly **downward** while keeping all existing workspace tests and `wpt_vectors/*.json` completely untouched!

---

## 1. Strict Phase 5 Guardrails

1. **`wpt_vectors/*.json` is READ-ONLY:** Do NOT touch any file under `crates/j2v-css/tests/wpt_vectors/` or `crates/j2v-animation/tests/wpt_vectors/`. (Orchestrator verifies `git diff -- '**/wpt_vectors/*'` is empty!)
2. **Strict `xfail` Monotonic Decrease:**
   - You may ONLY **remove** entries from `wpt_xfail.json` / `wpt_interpolation_xfail.json` `entries` (when the `XPASS` ratchet tells you they now pass).
   - You may **NEVER** add new `entries` or add new `unimplemented_properties` or weaken `serializer.rs` / canary tolerances!
   - *(Optional bonus: if you implement a trivial roadmap alias/shorthand like `flex-flow` or `place-items` and add it to `KNOWN_CSS_PROPERTIES`, remove it from `unimplemented_properties` as required by the `PROMOTE_ROADMAP_PROPERTY` ratchet — otherwise keep Phase 5 focused cleanly on Tier-1 `"engine_bug"` clusters!)*
3. **Preserve Engine Invariants (`AGENTS.md` §3):**
   - No `unwrap()`, `expect()`, `panic!()`, or `unsafe` in non-test library code.
   - No new crates in `Cargo.lock` (`cargo check --workspace --locked`).
   - Preserve `#[serde(rename_all = "camelCase")]` and `skip_serializing_if` on all `Style` fields.
   - Keep `examples/*.json` validation 100% green (do not break J2V-specific authoring conveniences like unitless pixel numbers in JSON objects, `${var}`, or `={{ }}` reactive expressions!).

---

## 2. Prioritized Fix Order (Highest Impact First)

Work through the Tier-1 `"engine_bug"` entries in `wpt_xfail.json` and `wpt_interpolation_xfail.json` by cluster size (biggest cluster first, targeting at least **3–6 concrete bug clusters** or eliminating all trivial/medium `"engine_bug"` entries):

1. **Invalid-Value Strictness Bugs (`test_invalid_value` failures):**
   - Negative values rejected where CSS forbids them (`padding`, `border-width`, `border-radius`, `width`, `height`, `min-width`, `font-size`, `gap`, `flex-grow`, `flex-shrink`, `outline-width`).
   - Trailing garbage tokens rejected (`10px 20px 30px 40px 50px`, `10px foo`, mismatched units like `opacity: 10px` or `z-index: 1.5`).
   - *Compatibility Check:* Only tighten CSS stylesheet/declaration-string parsing where it does not break existing J2V unit tests or `examples/*.json`. Run `cargo test -p j2v-types -p j2v-css -p j2v-timeline -p j2v-layout` after every fix cluster.
2. **Missing Valid Keywords / Shorthand Forms (`test_valid_value` / `test_computed_value` failures):**
   - Standard CSS keywords missing from `Style` enums or `apply_declaration_checked` (e.g., `justify-content: normal | stretch | left | right`, `align-items: normal | start | end | self-start | self-end`, `border-radius` 2/3/4-value shorthands, `margin` / `padding` 2/3/4-value shorthands, `font-weight: lighter | bolder`, `line-height: normal`, `letter-spacing: normal`, `word-spacing: normal`, `opacity` percentage `50%` → `0.5`).
3. **Computed-Value & Inheritance Fixes (`test_computed_value` / `assert_inherited` / `assert_not_inherited` failures):**
   - Clamping out-of-range `opacity` (`-0.5` → `0`, `1.5` → `1`) at computed-style time.
   - Ensuring non-inherited properties never leak across children and inherited properties propagate cleanly.
4. **Interpolation Fixes (`wpt_interpolation` failures):**
   - Any numeric, length, shadow, or filter interpolation bug flagged as `"engine_bug"` in `wpt_interpolation_xfail.json`.

---

## 3. Workflow Loop Per Fix Cluster

1. Pick one `"engine_bug"` cluster from `wpt_xfail.json`.
2. Fix the root cause cleanly in `j2v-types`, `j2v-css`, or `j2v-animation` + add a focused unit test in the crate itself.
3. Run `cargo test -p j2v-css --test wpt_properties` (or `wpt_interpolation`) — the `XPASS` ratchet will list the exact IDs that now pass!
4. Delete those exact IDs from `wpt_xfail.json` / `wpt_interpolation_xfail.json`.
5. Re-run the full suite to confirm green with strictly fewer `entries` xfails.
6. Repeat for the next high-impact cluster.

---

## 4. Verification Gate (Must Pass Before Phase 6)

```bash
# 1. Confirm wpt_vectors/*.json untouched
git diff --exit-code -- crates/j2v-css/tests/wpt_vectors/ crates/j2v-animation/tests/wpt_vectors/
# 2. Confirm lockfile clean & all crate tests pass
cargo check --workspace --locked
cargo test -p j2v-types
cargo test -p j2v-css
cargo test -p j2v-timeline
cargo test -p j2v-layout
cargo test -p j2v-animation
cargo test -p j2v-cli
# 3. Print updated two-tier coverage metrics
python3 scripts/import-wpt-properties.py --audit-coverage
python3 scripts/check-docs.py
```
Record before/after Tier-1 `passing` and `xfail` counts (plus any promoted Tier-2 properties) in the phase handoff summary!
